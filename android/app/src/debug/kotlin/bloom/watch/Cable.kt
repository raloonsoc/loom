package bloom.watch

import android.content.ContentProvider
import android.content.ContentValues
import android.net.Uri
import android.os.Build
import bloom.Wire
import bloom.graph
import java.io.DataInputStream
import java.io.DataOutputStream
import java.io.IOException
import java.net.InetAddress
import java.net.ServerSocket
import java.net.Socket
import kotlin.concurrent.thread
import kotlinx.coroutines.runBlocking

/** Emulators can't be paired without a Google account, so there the two apps talk through a cable of their own. */
class Cable : ContentProvider() {
    @Volatile private var ear: DataOutputStream? = null

    override fun onCreate(): Boolean {
        if (Build.HARDWARE == "ranchu") thread {
            val server = ServerSocket(7333, 20, InetAddress.getByName("127.0.0.1"))
            while (true) server.accept().let { thread { serve(it) } }
        }
        return true
    }

    private fun serve(socket: Socket) = try {
        val watches = context!!.graph.watches
        val input = DataInputStream(socket.getInputStream())
        val out = DataOutputStream(socket.getOutputStream())
        val path = input.readUTF()
        if (path == "/hello") socket.use { out.write(1) } else {
            val body = ByteArray(input.readInt()).also(input::readFully)
            when {
                path == "/listen" -> {
                    ear = out
                    watches.post = { _, _, now ->
                        thread {
                            try {
                                ear?.run { synchronized(this) { writeInt(now.size); write(now); flush() } }
                            } catch (_: IOException) {
                                ear = null
                            }
                        }
                    }
                }
                path.startsWith(Wire.AUDIO) -> socket.use { watches.audio(path, out) }
                else -> socket.use {
                    val answer = try {
                        runBlocking { watches.answer("cable", path, body) }
                    } catch (error: Exception) {
                        android.util.Log.w("Bloom", "Watch: $path", error)
                        null
                    }
                    out.writeInt(answer?.size ?: -1)
                    if (answer != null) out.write(answer)
                }
            }
        }
    } catch (_: IOException) {
    }

    override fun query(uri: Uri, columns: Array<String>?, where: String?, args: Array<String>?, sort: String?) = null
    override fun getType(uri: Uri) = null
    override fun insert(uri: Uri, values: ContentValues?) = null
    override fun delete(uri: Uri, where: String?, args: Array<String>?) = 0
    override fun update(uri: Uri, values: ContentValues?, where: String?, args: Array<String>?) = 0
}
