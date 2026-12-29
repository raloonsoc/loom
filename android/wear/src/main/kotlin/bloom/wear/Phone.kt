package bloom.wear

import android.content.Context
import bloom.Now
import bloom.Wire
import com.google.android.gms.tasks.Task
import com.google.android.gms.tasks.Tasks
import com.google.android.gms.wearable.CapabilityClient
import com.google.android.gms.wearable.CapabilityInfo
import com.google.android.gms.wearable.MessageClient
import com.google.android.gms.wearable.Node
import com.google.android.gms.wearable.Wearable
import java.io.IOException
import java.io.InputStream
import java.util.concurrent.ExecutionException
import java.util.concurrent.TimeUnit
import java.util.concurrent.TimeoutException
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.TimeoutCancellationException
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharedFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.tasks.await
import kotlinx.coroutines.withTimeout

/** Bloom on the phone, as seen from the watch. */
interface Phone {
    /** Null until it has been looked for. */
    val near: StateFlow<Boolean?>
    /** What the phone says without being asked, while [listen] is on. */
    val told: SharedFlow<Now>

    suspend fun look(): Boolean
    suspend fun ask(path: String, body: ByteArray = ByteArray(0)): ByteArray
    /** Blocks. The first eight bytes are the length. */
    fun open(path: String): InputStream
    fun listen(on: Boolean)
}

/** Over Bluetooth, or through Google when the phone is far away and both have internet. */
class RealPhone(context: Context) : Phone, MessageClient.OnMessageReceivedListener, CapabilityClient.OnCapabilityChangedListener {
    private val messages = Wearable.getMessageClient(context)
    private val capabilities = Wearable.getCapabilityClient(context)
    private val channels = Wearable.getChannelClient(context)
    private val nearState = MutableStateFlow<Boolean?>(null)
    private val said = MutableSharedFlow<Now>(extraBufferCapacity = 4)
    @Volatile private var node: Node? = null

    override val near: StateFlow<Boolean?> get() = nearState
    override val told: SharedFlow<Now> get() = said

    override suspend fun look(): Boolean {
        choose(wait(10_000) { capabilities.getCapability(Wire.PHONE, CapabilityClient.FILTER_REACHABLE) }.nodes)
        return node != null
    }

    private fun choose(nodes: Set<Node>) {
        node = nodes.firstOrNull { it.isNearby } ?: nodes.firstOrNull()
        nearState.value = node?.isNearby == true
    }

    private suspend fun <T> wait(ms: Long, task: () -> Task<T>): T = try {
        withTimeout(ms) { task().await() }
    } catch (_: TimeoutCancellationException) {
        throw IOException("The phone does not answer")
    } catch (error: CancellationException) {
        throw error
    } catch (error: Exception) {
        throw IOException(error)
    }

    override suspend fun ask(path: String, body: ByteArray): ByteArray {
        if (node == null) look()
        val to = node?.id ?: throw IOException("No phone")
        return try {
            wait(20_000) { messages.sendRequest(to, path, body) }
        } catch (error: IOException) {
            node = null
            throw error
        }
    }

    override fun open(path: String): InputStream {
        val to = node?.id ?: throw IOException("No phone")
        try {
            val channel = Tasks.await(channels.openChannel(to, path), 10, TimeUnit.SECONDS)
            val stream = Tasks.await(channels.getInputStream(channel), 10, TimeUnit.SECONDS)
            return object : java.io.FilterInputStream(stream) {
                override fun close() {
                    super.close()
                    channels.close(channel)
                }
            }
        } catch (error: ExecutionException) {
            throw IOException(error)
        } catch (error: TimeoutException) {
            throw IOException(error)
        }
    }

    override fun listen(on: Boolean) {
        if (on) {
            messages.addListener(this)
            capabilities.addListener(this, Wire.PHONE)
        } else {
            messages.removeListener(this)
            capabilities.removeListener(this, Wire.PHONE)
            node?.let { messages.sendMessage(it.id, Wire.BYE, null) }
        }
    }

    override fun onMessageReceived(event: com.google.android.gms.wearable.MessageEvent) {
        if (event.path == Wire.NOW) said.tryEmit(Wire.unpack(event.data))
    }

    override fun onCapabilityChanged(info: CapabilityInfo) = choose(info.nodes)
}
