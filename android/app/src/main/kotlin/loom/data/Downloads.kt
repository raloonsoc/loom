package loom.data

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.job.JobInfo
import android.app.job.JobParameters
import android.app.job.JobScheduler
import android.app.job.JobService
import android.content.ComponentName
import android.content.Intent
import android.net.NetworkCapabilities
import android.net.NetworkRequest
import android.os.Build
import android.os.SystemClock
import coil3.SingletonImageLoader
import java.io.File
import java.io.FileOutputStream
import java.io.IOException
import java.util.concurrent.atomic.AtomicInteger
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.runInterruptible
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import loom.Graph
import loom.Kept
import loom.MainActivity
import loom.R
import loom.core.Album
import loom.core.DownloadHead
import loom.core.DownloadKey
import loom.core.ListProgress
import loom.core.Playlist
import loom.core.Song
import loom.core.inTurn
import loom.core.playlistIds
import loom.graph
import okhttp3.Request
import okio.buffer
import okio.sink

/** What is on the phone for the current account. */
data class DownloadState(
    val songs: Map<String, String> = emptyMap(),
    val lists: Map<DownloadKey, ListProgress> = emptyMap(),
    /** Without the playlists downloaded before these were written down. */
    val heads: Map<DownloadKey, DownloadHead> = emptyMap(),
    val bytes: Long = 0,
)

/**
 * Downloads whole playlists and albums. The database says which songs each of them wants; a song's file
 * is deleted once none wants it.
 */
class Downloads(private val graph: Graph) : Kept {
    private val root = graph.app.filesDir.resolve("music")
    private val db get() = graph.database.writableDatabase
    private val state = MutableStateFlow(DownloadState())
    private val editing = Mutex()
    private val working = Mutex()
    private var askedFor: String? = null
    private var askedAt = 0L
    private val account get() = graph.accounts.current.value
    val current: StateFlow<DownloadState> get() = state

    override fun fileOf(song: String): File? = state.value.songs[song]?.let { File(root, it) }

    suspend fun load() = withContext(Dispatchers.IO) {
        val key = account?.key ?: return@withContext
        val songs = db.rows("SELECT song, file FROM download WHERE account=? AND file IS NOT NULL", key) { it.getString(0) to it.getString(1) }.toMap()
        val lists = db.rows(
            """SELECT l.list, SUM(d.file IS NOT NULL), COUNT(*), COALESCE(SUM(d.bytes),0) FROM download_list l
               JOIN download d ON d.account=l.account AND d.song=l.song WHERE l.account=? GROUP BY l.list""",
            key,
        ) { DownloadKey.read(it.getString(0)) to ListProgress(it.getInt(1), it.getInt(2), it.getLong(3)) }.toMap()
        val heads = db.rows("SELECT list, title, artist, cover, added FROM download_head WHERE account=?", key) {
            DownloadKey.read(it.getString(0)) to DownloadHead(it.getString(1), it.getString(2), it.getString(3), it.getLong(4))
        }.toMap()
        val bytes = db.rows("SELECT COALESCE(SUM(bytes),0) FROM download WHERE account=?", key) { it.getLong(0) }.single()
        state.value = DownloadState(songs, lists, heads, bytes)
    }

    suspend fun add(playlist: Playlist) = add(DownloadKey.playlist(playlist.id), DownloadHead(playlist.name, cover = playlist.coverArt), playlist.entry)

    suspend fun add(album: Album) = add(DownloadKey.album(album.id), DownloadHead(album.name, album.artist, album.coverArt), album.song)

    private suspend fun add(list: DownloadKey, head: DownloadHead, songs: List<Song>) {
        want(account?.key ?: return, list, songs, head.copy(added = System.currentTimeMillis()))
        load()
        start(asked = true)
    }

    override suspend fun remove(list: DownloadKey) {
        val key = account?.key ?: return
        withContext(Dispatchers.IO) {
            editing.withLock {
                db.execSQL("DELETE FROM download_list WHERE account=? AND list=?", arrayOf(key, list.stored))
                sweep(key)
            }
        }
        load()
    }

    override suspend fun playlistChanged(playlist: Playlist) {
        val list = DownloadKey.playlist(playlist.id)
        if (list !in state.value.lists || !graph.settings.keepUpdated.value) return
        want(account?.key ?: return, list, playlist.entry)
        load()
        start(asked = false)
    }

    /** Asks the server for every downloaded playlist and schedules what is missing. */
    suspend fun catchUp() {
        val account = account ?: return
        load()
        // The app is opened many times in a row; asking for every playlist each time would be a waste.
        val now = SystemClock.elapsedRealtime()
        if (graph.settings.keepUpdated.value && (askedFor != account.key || now - askedAt > ASK_AGAIN)) {
            askedFor = account.key
            askedAt = now
            for (id in state.value.lists.keys.playlistIds) {
                val fresh = try {
                    graph.accounts.client(account).playlist(id)
                } catch (_: IOException) {
                    askedFor = null
                    continue
                }
                graph.files.write(account.key, "playlist-$id", fresh)
                want(account.key, DownloadKey.playlist(id), fresh.entry)
            }
            load()
        }
        if (state.value.lists.values.any { !it.complete }) start(asked = false)
        schedulePeriodic()
    }

    /** The [head] comes only when someone asks for the list: bringing it up to date does not change its place. */
    private suspend fun want(key: String, list: DownloadKey, songs: List<Song>, head: DownloadHead? = null) = withContext(Dispatchers.IO) {
        editing.withLock {
            db.transaction {
                execSQL("DELETE FROM download_list WHERE account=? AND list=?", arrayOf(key, list.stored))
                songs.forEachIndexed { i, song ->
                    execSQL("INSERT OR IGNORE INTO download(account,song) VALUES(?,?)", arrayOf(key, song.id))
                    execSQL("INSERT OR IGNORE INTO download_list(account,list,song,position) VALUES(?,?,?,?)", arrayOf<Any>(key, list.stored, song.id, i))
                }
                if (head != null) execSQL(
                    "INSERT OR REPLACE INTO download_head(account,list,title,artist,cover,added) VALUES(?,?,?,?,?,?)",
                    arrayOf<Any?>(key, list.stored, head.title, head.artist, head.cover, head.added),
                )
                execSQL("UPDATE download SET failed=0 WHERE account=?", arrayOf(key))
            }
            sweep(key)
        }
    }

    private fun sweep(key: String) {
        val orphan = "account=? AND song NOT IN (SELECT song FROM download_list WHERE account=?)"
        val files = db.rows("SELECT file FROM download WHERE $orphan AND file IS NOT NULL", key, key) { it.getString(0) }
        db.execSQL("DELETE FROM download WHERE $orphan", arrayOf(key, key))
        db.execSQL("DELETE FROM download_head WHERE account=? AND list NOT IN (SELECT list FROM download_list WHERE account=?)", arrayOf(key, key))
        files.forEach { File(root, it).delete() }
    }

    suspend fun forget(account: Account) = withContext(Dispatchers.IO) {
        editing.withLock {
            for (table in listOf("download", "download_list", "download_head", "play")) db.execSQL("DELETE FROM $table WHERE account=?", arrayOf(account.key))
            File(root, account.key).deleteRecursively()
        }
    }

    fun start(asked: Boolean) {
        val network = NetworkRequest.Builder().addCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET)
            // A server at home can be reached over a VPN or a Wi-Fi without internet access.
            .removeCapability(NetworkCapabilities.NET_CAPABILITY_NOT_VPN)
            .apply { if (!graph.settings.downloadOnMobile.value) addCapability(NetworkCapabilities.NET_CAPABILITY_NOT_METERED) }
            .build()
        val component = ComponentName(graph.app, DownloadJob::class.java)
        val builder = JobInfo.Builder(DownloadJob.WORK, component).setRequiredNetwork(network)
            .setBackoffCriteria(30_000, JobInfo.BACKOFF_POLICY_EXPONENTIAL)
        if (asked && Build.VERSION.SDK_INT >= 34) builder.setUserInitiated(true).setEstimatedNetworkBytes(JobInfo.NETWORK_BYTES_UNKNOWN.toLong(), 0)
        val scheduler = graph.app.getSystemService(JobScheduler::class.java)
        try {
            scheduler.schedule(builder.build())
        } catch (_: RuntimeException) {
            // User-initiated work is only allowed with the app on screen.
            scheduler.schedule(JobInfo.Builder(DownloadJob.WORK, component).setRequiredNetwork(network).build())
        }
    }

    private fun schedulePeriodic() {
        val scheduler = graph.app.getSystemService(JobScheduler::class.java)
        if (state.value.lists.keys.playlistIds.isEmpty() || !graph.settings.keepUpdated.value) return scheduler.cancel(DownloadJob.CHECK)
        if (scheduler.getPendingJob(DownloadJob.CHECK) != null) return
        scheduler.schedule(
            JobInfo.Builder(DownloadJob.CHECK, ComponentName(graph.app, DownloadJob::class.java))
                .setRequiredNetworkType(JobInfo.NETWORK_TYPE_UNMETERED).setRequiresBatteryNotLow(true)
                .setPeriodic(8 * 3600_000L).build(),
        )
    }

    /** Fetches everything missing, three at a time. Returns false when something is left to retry. */
    suspend fun work(): Boolean = working.withLock {
        val account = account ?: return true
        load()
        val wanted = withContext(Dispatchers.IO) {
            db.rows(
                """SELECT l.list, d.song FROM download d JOIN download_list l ON l.account=d.account AND l.song=d.song
                   WHERE d.account=? AND d.file IS NULL AND d.failed<3 ORDER BY l.list, l.position""",
                account.key,
            ) { DownloadKey.read(it.getString(0)) to it.getString(1) }.groupBy({ it.first }, { it.second })
        }
        val missing = wanted.inTurn(state.value.heads.mapValues { it.value.added })
        val known = wanted.keys.flatMap { songsOf(it) }.associateBy { it.id }
        val next = AtomicInteger()
        val failures = AtomicInteger()
        coroutineScope {
            repeat(3) {
                launch {
                    while (true) {
                        val id = missing.getOrNull(next.getAndIncrement()) ?: break
                        try {
                            fetch(account, id)
                            known[id]?.let { extras(it) }
                        } catch (_: IOException) {
                            // Without a connection every song would fail; the job runs again later.
                            if (graph.network.link.value == Link.None || failures.incrementAndGet() > 10) break
                            withContext(Dispatchers.IO) {
                                db.execSQL("UPDATE download SET failed=failed+1 WHERE account=? AND song=?", arrayOf(account.key, id))
                            }
                        }
                        if (graph.accounts.current.value?.key != account.key) break
                    }
                }
            }
        }
        if (failures.get() == 0) albumCovers()
        load()
        failures.get() == 0 && next.get() >= missing.size
    }

    private suspend fun songsOf(list: DownloadKey): List<Song> = when (list.kind) {
        DownloadKey.Kind.Album -> graph.library.knownAlbum(list.id)?.song
        DownloadKey.Kind.Playlist -> graph.library.knownPlaylist(list.id)?.entry
    }.orEmpty()

    /** They can be others than those of their songs, which may have been here already. */
    private suspend fun albumCovers() {
        for ((list, head) in state.value.heads) if (list.kind == DownloadKey.Kind.Album) head.cover?.let { keepCover(it) }
    }

    private suspend fun keepCover(cover: String) {
        val loader = SingletonImageLoader.get(graph.app)
        for (size in CoverSize.entries) {
            val request = coverRequest(graph.app, cover, size) ?: continue
            val here = withContext(Dispatchers.IO) { request.diskCacheKey?.let { loader.diskCache?.openSnapshot(it) }?.use { true } ?: false }
            if (!here) loader.execute(request)
        }
    }

    /** The lyrics and cover, so the song is complete without a connection. */
    private suspend fun extras(song: Song) {
        try {
            graph.library.lyrics(song)
        } catch (_: IOException) {
            // The song itself is what matters.
        }
        song.coverArt?.let { keepCover(it) }
    }

    private suspend fun fetch(account: Account, id: String) {
        val wanted = withContext(Dispatchers.IO) {
            db.rows("SELECT 1 FROM download WHERE account=? AND song=? AND file IS NULL", account.key, id) { true }.isNotEmpty()
        }
        if (!wanted) return
        val name = "${account.key}/${id.replace(Regex("[^A-Za-z0-9_-]"), "_")}"
        val part = File(root, "$name.part")
        val bytes = runInterruptible(Dispatchers.IO) {
            part.parentFile?.mkdirs()
            graph.http.newCall(Request.Builder().url(graph.accounts.client(account).downloadUrl(id)).build()).execute().use { response ->
                val type = response.header("Content-Type").orEmpty()
                if (!response.isSuccessful || "json" in type || "xml" in type) throw IOException("No audio for $id")
                val length = response.body.contentLength()
                val copied = FileOutputStream(part).use { file ->
                    val sink = file.sink().buffer()
                    sink.writeAll(response.body.source()).also {
                        sink.flush()
                        file.fd.sync()
                    }
                }
                if (copied == 0L || (length >= 0 && copied != length)) throw IOException("Incomplete download")
                copied
            }
        }
        withContext(Dispatchers.IO) {
            editing.withLock {
                val still = db.rows("SELECT 1 FROM download WHERE account=? AND song=?", account.key, id) { true }.isNotEmpty()
                if (!still || !part.renameTo(File(root, name))) {
                    part.delete()
                    return@withLock
                }
                db.execSQL("UPDATE download SET file=?, bytes=? WHERE account=? AND song=?", arrayOf<Any>(name, bytes, account.key, id))
            }
        }
        load()
    }
}

private const val ASK_AGAIN = 15 * 60_000L

class DownloadJob : JobService() {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main.immediate)
    private val running = HashMap<Int, Job>()

    override fun onStartJob(params: JobParameters): Boolean {
        val downloads = graph.downloads
        if (Build.VERSION.SDK_INT >= 34 && params.isUserInitiatedJob) {
            setNotification(params, 2, notification(), JOB_END_NOTIFICATION_POLICY_REMOVE)
        }
        running[params.jobId] = scope.launch {
            val done = when (params.jobId) {
                CHECK -> true.also { downloads.catchUp() }
                else -> downloads.work()
            }
            jobFinished(params, !done)
        }
        return true
    }

    override fun onStopJob(params: JobParameters): Boolean {
        running.remove(params.jobId)?.cancel()
        return params.jobId == WORK
    }

    override fun onDestroy() {
        scope.cancel()
        super.onDestroy()
    }

    private fun notification(): Notification {
        getSystemService(NotificationManager::class.java)
            .createNotificationChannel(NotificationChannel("downloads", "Downloads", NotificationManager.IMPORTANCE_LOW))
        return Notification.Builder(this, "downloads").setSmallIcon(R.drawable.ic_download)
            .setContentTitle("Downloading music")
            .setContentIntent(PendingIntent.getActivity(this, 0, Intent(this, MainActivity::class.java), PendingIntent.FLAG_IMMUTABLE))
            .setOngoing(true).build()
    }

    companion object {
        const val WORK = 1
        const val CHECK = 2
    }
}
