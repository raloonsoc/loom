package bloom.watch

import bloom.Wire
import bloom.graph
import com.google.android.gms.tasks.Task
import com.google.android.gms.tasks.Tasks
import com.google.android.gms.wearable.ChannelClient
import com.google.android.gms.wearable.MessageEvent
import com.google.android.gms.wearable.Wearable
import com.google.android.gms.wearable.WearableListenerService
import java.io.IOException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.async
import kotlinx.coroutines.launch
import kotlinx.coroutines.tasks.asTask

/** Where the watch's messages arrive, also when Bloom is closed on the phone. */
class WatchService : WearableListenerService() {
    override fun onRequest(node: String, path: String, body: ByteArray): Task<ByteArray>? {
        connect()
        return graph.scope.async { graph.watches.answer(node, path, body) }.asTask()
    }

    override fun onMessageReceived(event: MessageEvent) {
        if (event.path == Wire.BYE) graph.scope.launch { graph.watches.bye(event.sourceNodeId) }
    }

    override fun onChannelOpened(channel: ChannelClient.Channel) {
        if (!channel.path.startsWith(Wire.AUDIO)) return
        val graph = graph
        val client = Wearable.getChannelClient(applicationContext)
        graph.scope.launch(Dispatchers.IO) {
            try {
                Tasks.await(client.getOutputStream(channel)).buffered(32 * 1024).use { graph.watches.audio(channel.path, it) }
            } catch (_: IOException) {
                // The watch went away or no longer wants it.
            } catch (_: java.util.concurrent.ExecutionException) {
                // The same, before starting.
            }
        }
    }

    private fun connect() {
        val client = Wearable.getMessageClient(applicationContext)
        graph.watches.post = { node, path, body -> client.sendMessage(node, path, body) }
    }
}
