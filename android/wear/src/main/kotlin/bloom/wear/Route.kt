package bloom.wear

import android.content.Context
import android.net.ConnectivityManager
import android.net.Network
import android.net.NetworkCapabilities
import android.net.NetworkRequest
import android.net.Uri
import android.os.SystemClock
import androidx.annotation.OptIn
import androidx.media3.common.C
import androidx.media3.common.PlaybackException
import androidx.media3.common.util.UnstableApi
import androidx.media3.datasource.DataSource
import androidx.media3.datasource.DataSourceException
import androidx.media3.datasource.DataSpec
import androidx.media3.datasource.TransferListener
import bloom.Wire
import java.io.DataInputStream
import java.io.IOException
import java.net.InetAddress
import java.net.Socket
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import javax.net.SocketFactory
import okhttp3.Dns
import okhttp3.OkHttpClient

/** A watch near its phone keeps Wi-Fi off. This turns it on for as long as it is needed. */
class Wifi(context: Context) {
    private val manager = context.getSystemService(ConnectivityManager::class.java)
    @Volatile private var held: Network? = null
    private var users = 0
    private var callback: ConnectivityManager.NetworkCallback? = null
    private var failedAt = Long.MIN_VALUE / 2

    /** A connection of its own, not borrowed from the phone. */
    val here: Boolean
        get() = held != null || manager.getNetworkCapabilities(manager.activeNetwork)?.let {
            it.hasTransport(NetworkCapabilities.TRANSPORT_WIFI) || it.hasTransport(NetworkCapabilities.TRANSPORT_CELLULAR)
        } == true

    /** Blocks until there is Wi-Fi or it is not worth waiting any longer. Every call needs its [release]. */
    fun hold() {
        val ready: CountDownLatch
        synchronized(this) {
            users++
            if (callback != null || here || SystemClock.elapsedRealtime() - failedAt < RETRY) return
            ready = CountDownLatch(1)
            val new = object : ConnectivityManager.NetworkCallback() {
                override fun onAvailable(network: Network) {
                    held = network
                    ready.countDown()
                }

                override fun onLost(network: Network) {
                    if (held == network) held = null
                }
            }
            callback = new
            val request = NetworkRequest.Builder().addTransportType(NetworkCapabilities.TRANSPORT_WIFI)
                .removeCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET).build()
            manager.requestNetwork(request, new)
        }
        if (!ready.await(12, TimeUnit.SECONDS)) failedAt = SystemClock.elapsedRealtime()
    }

    @Synchronized
    fun release() {
        if (--users > 0) return
        callback?.let(manager::unregisterNetworkCallback)
        callback = null
        held = null
    }

    /** Makes a client use the Wi-Fi that was turned on, when there is one. */
    fun route(client: OkHttpClient.Builder): OkHttpClient.Builder = client.dns(object : Dns {
        override fun lookup(hostname: String): List<InetAddress> = held?.getAllByName(hostname)?.toList() ?: Dns.SYSTEM.lookup(hostname)
    }).socketFactory(object : SocketFactory() {
        private val factory get() = held?.socketFactory ?: getDefault()
        override fun createSocket(): Socket = factory.createSocket()
        override fun createSocket(host: String, port: Int): Socket = factory.createSocket(host, port)
        override fun createSocket(host: String, port: Int, from: InetAddress, fromPort: Int): Socket = factory.createSocket(host, port, from, fromPort)
        override fun createSocket(host: InetAddress, port: Int): Socket = factory.createSocket(host, port)
        override fun createSocket(host: InetAddress, port: Int, from: InetAddress, fromPort: Int): Socket = factory.createSocket(host, port, from, fromPort)
    })

    private companion object {
        const val RETRY = 5 * 60_000L
    }
}

/** Brings songs from the server or, away from it, through the phone. */
@OptIn(UnstableApi::class)
class RouteFactory(private val http: DataSource.Factory, private val phone: Phone, private val wifi: Wifi) : DataSource.Factory {
    /** On someone else's Wi-Fi the server can't be reached, and finding out takes a while. */
    @Volatile private var directAgainAt = 0L

    override fun createDataSource(): DataSource = Route()

    private inner class Route : DataSource {
        private val listeners = ArrayList<TransferListener>()
        private var inner: DataSource? = null
        private var holding = false

        override fun addTransferListener(listener: TransferListener) {
            listeners += listener
        }

        override fun open(spec: DataSpec): Long {
            val near = phone.near.value == true
            val now = SystemClock.elapsedRealtime()
            val direct = !near || wifi.here && now >= directAgainAt
            return if (direct) try {
                fromServer(spec)
            } catch (error: IOException) {
                // The server's own refusals would be the same through the phone.
                if (!near || error is DataSourceException && error.reason == PlaybackException.ERROR_CODE_IO_FILE_NOT_FOUND) throw error
                fromPhone(spec).also { directAgainAt = now + 10 * 60_000 }
            } else try {
                fromPhone(spec)
            } catch (_: IOException) {
                fromServer(spec)
            }
        }

        private fun use(source: DataSource, spec: DataSpec): Long {
            close()
            listeners.forEach(source::addTransferListener)
            inner = source
            return source.open(spec)
        }

        private fun fromPhone(spec: DataSpec) = use(PhoneSource(phone), spec)

        private fun fromServer(spec: DataSpec): Long {
            close()
            wifi.hold()
            holding = true
            return use(http.createDataSource(), spec)
        }

        override fun read(buffer: ByteArray, offset: Int, length: Int) = inner?.read(buffer, offset, length) ?: C.RESULT_END_OF_INPUT
        override fun getUri(): Uri? = inner?.uri
        override fun getResponseHeaders(): Map<String, List<String>> = inner?.responseHeaders ?: emptyMap()

        override fun close() {
            try {
                inner?.close()
            } finally {
                inner = null
                if (holding) wifi.release()
                holding = false
            }
        }
    }
}

/** A song read from the phone, whose address is the server's. */
@OptIn(UnstableApi::class)
private class PhoneSource(private val phone: Phone) : androidx.media3.datasource.BaseDataSource(true) {
    private var stream: DataInputStream? = null
    private var address: Uri? = null
    private var left = C.LENGTH_UNSET.toLong()

    override fun open(spec: DataSpec): Long {
        transferInitializing(spec)
        address = spec.uri
        val id = spec.uri.getQueryParameter("id") ?: throw IOException("Not a song")
        val bitRate = spec.uri.getQueryParameter("maxBitRate") ?: "0"
        val input = DataInputStream(phone.open("${Wire.AUDIO}/$bitRate/${spec.position}/$id").buffered(32 * 1024))
        stream = input
        val length = input.readLong()
        if (length == -1L) throw IOException("The phone can't get this song")
        left = if (spec.length != C.LENGTH_UNSET.toLong()) spec.length else if (length < 0) C.LENGTH_UNSET.toLong() else length
        transferStarted(spec)
        return left
    }

    override fun read(buffer: ByteArray, offset: Int, length: Int): Int {
        if (length == 0) return 0
        if (left == 0L) return C.RESULT_END_OF_INPUT
        val most = if (left == C.LENGTH_UNSET.toLong()) length else minOf(length.toLong(), left).toInt()
        val read = stream?.read(buffer, offset, most) ?: -1
        if (read == -1) {
            if (left > 0) throw IOException("The phone stopped sending")
            return C.RESULT_END_OF_INPUT
        }
        if (left > 0) left -= read
        bytesTransferred(read)
        return read
    }

    override fun getUri() = address

    override fun close() {
        address = null
        val open = stream ?: return
        stream = null
        try {
            open.close()
        } finally {
            transferEnded()
        }
    }
}
