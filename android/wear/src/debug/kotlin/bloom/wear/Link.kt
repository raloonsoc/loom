package bloom.wear

import android.content.Context
import android.os.Build
import bloom.Now
import bloom.Wire
import java.io.DataInputStream
import java.io.DataOutputStream
import java.io.IOException
import java.io.InputStream
import java.net.Socket
import kotlin.concurrent.thread
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.withContext

/** Emulators can't be paired without a Google account, so there the two apps talk through a cable of their own. */
fun phone(context: Context): Phone = if (Build.HARDWARE == "ranchu") CablePhone() else RealPhone(context)

private class CablePhone : Phone {
    override val near = MutableStateFlow<Boolean?>(null)
    override val told = MutableSharedFlow<Now>(extraBufferCapacity = 4)
    @Volatile private var ear: Socket? = null

    private fun connect(path: String, body: ByteArray) = Socket("127.0.0.1", 7333).also {
        val out = DataOutputStream(it.getOutputStream())
        out.writeUTF(path)
        out.writeInt(body.size)
        out.write(body)
        out.flush()
    }

    override suspend fun look() = withContext(Dispatchers.IO) {
        try {
            Socket("127.0.0.1", 7333).use { DataOutputStream(it.getOutputStream()).writeUTF("/hello"); it.getInputStream().read() >= 0 }
        } catch (_: IOException) {
            false
        }.also { near.value = it }
    }

    override suspend fun ask(path: String, body: ByteArray): ByteArray = withContext(Dispatchers.IO) {
        if (near.value != true && !look()) throw IOException("No phone")
        connect(path, body).use {
            val input = DataInputStream(it.getInputStream())
            val size = input.readInt()
            if (size < 0) throw IOException("The phone refused")
            ByteArray(size).also(input::readFully)
        }
    }

    override fun open(path: String): InputStream = connect(path, ByteArray(0)).getInputStream()

    override fun listen(on: Boolean) {
        ear?.let { thread { it.close() } }
        ear = null
        if (on) thread {
            try {
                val socket = connect("/listen", ByteArray(0))
                ear = socket
                val input = DataInputStream(socket.getInputStream())
                while (true) told.tryEmit(Wire.unpack(ByteArray(input.readInt()).also(input::readFully)))
            } catch (_: IOException) {
            }
        }
    }
}
