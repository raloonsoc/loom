package bloom.wear

import android.app.job.JobInfo
import android.app.job.JobParameters
import android.app.job.JobScheduler
import android.app.job.JobService
import android.content.ComponentName
import android.content.Context
import java.io.IOException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/** On the charger, brings what the watch will need if it goes out alone. */
class ReadyJob : JobService() {
    data class Progress(val active: Boolean = false, val done: Int = 0, val total: Int = 0)

    private var work: Job? = null

    override fun onStartJob(params: JobParameters): Boolean {
        work = graph.scope.launch {
            val complete = try {
                prepare()
            } finally {
                state.value = Progress()
            }
            jobFinished(params, false)
            plan(this@ReadyJob, if (complete) NEXT else RETRY, replace = true)
        }
        return true
    }

    override fun onStopJob(params: JobParameters): Boolean {
        work?.cancel()
        state.value = Progress()
        return true
    }

    private suspend fun prepare(): Boolean {
        val graph = graph
        state.value = Progress(active = true)
        try {
            if (!graph.phone.look()) return false
            graph.lists.sync()
            if (graph.accounts.current.value == null) return false
            val lists = graph.lists.readReady()
            val planned = buildList {
                var bytes = 0L
                for (song in lists.flatMap { it.songs }.distinctBy { it.id }) {
                    // More than fits would only push out what was brought before.
                    bytes += song.duration * graph.settings.wifiBitRate.value * 1000L / 8
                    if (bytes > MOST) break
                    add(song)
                }
            }
            var done = planned.count(graph.audio::onPhone)
            state.value = Progress(active = true, done = done, total = planned.size)
            withContext(Dispatchers.IO) {
                graph.covers.tidy()
                graph.wifi.hold()
            }
            try {
                var missed = 0
                for (song in planned) {
                    if (graph.audio.onPhone(song)) continue
                    graph.audio.preload(song)
                    if (graph.audio.onPhone(song)) {
                        missed = 0
                        done++
                        state.value = Progress(active = true, done = done, total = planned.size)
                        song.coverArt?.let { for (px in listOf(Art.ROW, Art.FULL)) cover(Art(it, px)) }
                    } else if (++missed == 4) {
                        return false
                    }
                }
            } finally {
                graph.wifi.release()
            }
            return true
        } catch (_: IOException) {
            return false
        }
    }

    private suspend fun cover(art: Art) {
        try {
            graph.covers.file(art)
        } catch (_: IOException) {
            // Shown without it.
        }
    }

    companion object {
        private const val ID = 1
        private const val MOST = 440L * 1024 * 1024
        private const val NEXT = 6 * 3_600_000L
        private const val RETRY = 15 * 60_000L
        private const val BACKOFF = 5 * 60_000L

        private val state = MutableStateFlow(Progress())
        val progress: StateFlow<Progress> get() = state

        /** One-shot while charging so it starts as soon as the watch goes on the charger. */
        fun plan(context: Context, delayMs: Long = 0L, replace: Boolean = false) {
            val scheduler = context.getSystemService(JobScheduler::class.java)
            val existing = scheduler.getPendingJob(ID)
            if (!replace && existing != null && !existing.isPeriodic) return
            val builder = JobInfo.Builder(ID, ComponentName(context, ReadyJob::class.java))
                .setRequiresCharging(true)
                .setPersisted(true)
                .setBackoffCriteria(BACKOFF, JobInfo.BACKOFF_POLICY_LINEAR)
            if (delayMs > 0L) builder.setMinimumLatency(delayMs)
            scheduler.schedule(builder.build())
        }
    }
}
