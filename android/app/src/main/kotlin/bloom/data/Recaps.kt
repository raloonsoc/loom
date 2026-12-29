package bloom.data

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.job.JobInfo
import android.app.job.JobParameters
import android.app.job.JobScheduler
import android.app.job.JobService
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.os.PersistableBundle
import androidx.core.content.edit
import bloom.Graph
import bloom.MainActivity
import bloom.R
import bloom.core.Catalog
import bloom.core.Recap
import bloom.graph
import java.time.LocalDate
import java.time.LocalDateTime
import java.time.ZoneId
import java.util.concurrent.TimeUnit
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.launch
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull

/**
 * The summary of the year. Nothing is kept from one year to the next: in the first days of December it is
 * worked out from the history, and the rest of the year there is only a job waiting for that day.
 */
class Recaps(private val graph: Graph) {
    private val prefs = graph.app.getSharedPreferences("recap", Context.MODE_PRIVATE)
    private val shown = MutableStateFlow<Recap?>(null)
    private val turn = Mutex()
    private var madeFrom: List<Any?>? = null

    /** Null when it is not the time, or when there is too little to tell. */
    val current: StateFlow<Recap?> get() = shown

    suspend fun open() = turn.withLock {
        val account = graph.accounts.current.value
        val year = Recap.yearOn(LocalDate.now())
        if (account == null || year == null) {
            shown.value = null
            madeFrom = null
            return@withLock
        }
        if (madeFrom?.first() != account.key) shown.value = null
        graph.library.switchTo(account)
        // It says what things are called now, but without a connection the history is enough.
        if (graph.library.searchable.value == null) {
            graph.scope.launch { graph.library.openCatalog() }
            withTimeoutOrNull(8000) { graph.library.searchable.first { it != null } }
        }
        val catalog = graph.library.searchable.value?.catalog ?: Catalog()
        val from = listOf(account.key, year, graph.plays.changes.value, catalog.readAt)
        if (from == madeFrom) return@withLock
        val zone = ZoneId.systemDefault()
        fun LocalDate.millis() = atStartOfDay(zone).toInstant().toEpochMilli()
        val plays = graph.plays.between(account, Recap.first(year).millis(), Recap.last(year).plusDays(1).millis())
        shown.value = withContext(Dispatchers.Default) { Recap.of(year, plays, catalog, zone) }
        madeFrom = from
    }

    /** Whoever has seen it needs no notice. */
    fun seen(year: Int) = prefs.edit { putInt("told", year) }

    /** Makes sure the notice of the next summary is waiting. The system keeps it through restarts and updates. */
    suspend fun plan() = withContext(Dispatchers.IO) {
        val now = LocalDateTime.now()
        val year = if (prefs.getInt("told", 0) >= now.year || now.toLocalDate() > LocalDate.of(now.year, 12, 14)) now.year + 1 else now.year
        val scheduler = graph.app.getSystemService(JobScheduler::class.java)
        if (scheduler.getPendingJob(RecapJob.ID)?.extras?.getInt("year") == year) return@withContext
        val day = LocalDateTime.of(year, 12, 1, 11, 0).atZone(ZoneId.systemDefault()).toInstant().toEpochMilli()
        scheduler.schedule(
            JobInfo.Builder(RecapJob.ID, ComponentName(graph.app, RecapJob::class.java)).setPersisted(true)
                .setMinimumLatency((day - System.currentTimeMillis()).coerceAtLeast(TimeUnit.HOURS.toMillis(1)))
                .setExtras(PersistableBundle().apply { putInt("year", year) }).build(),
        )
    }

    internal suspend fun tell() {
        // The clock may have been changed since it was planned.
        val year = Recap.yearOn(LocalDate.now()) ?: return
        if (prefs.getInt("told", 0) >= year) return
        open()
        val recap = current.value
        seen(year)
        if (recap == null) return
        val app = graph.app
        val manager = app.getSystemService(NotificationManager::class.java)
        manager.createNotificationChannel(NotificationChannel("recap", "Your year", NotificationManager.IMPORTANCE_DEFAULT))
        val open = Intent(app, MainActivity::class.java).setAction(RecapJob.OPEN).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        manager.notify(
            RecapJob.ID,
            Notification.Builder(app, "recap").setSmallIcon(R.drawable.ic_logo).setColor(0xFFFA45AB.toInt())
                .setContentTitle("Your $year is here").setContentText("Your songs, your artists and your best days")
                .setContentIntent(PendingIntent.getActivity(app, RecapJob.ID, open, PendingIntent.FLAG_IMMUTABLE)).setAutoCancel(true).build(),
        )
    }
}

class RecapJob : JobService() {
    private var work: Job? = null

    override fun onStartJob(params: JobParameters): Boolean {
        val recaps = graph.recaps
        work = graph.scope.launch {
            try {
                recaps.tell()
            } finally {
                jobFinished(params, false)
            }
            // Only once this one is over, as planning another replaces it.
            recaps.plan()
        }
        return true
    }

    override fun onStopJob(params: JobParameters): Boolean {
        work?.cancel()
        return true
    }

    companion object {
        const val ID = 3
        const val OPEN = "bloom.RECAP"
    }
}
