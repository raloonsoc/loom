package bloom.data

import bloom.core.BloomJson
import java.io.File
import java.io.FileOutputStream
import java.io.IOException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.KSerializer
import kotlinx.serialization.serializer

/** Remembers the last answer to each question so screens show something at once, also offline. */
class JsonFiles(private val root: File) {
    private fun file(account: String, name: String) = File(root, "$account/${name.replace(Regex("[^A-Za-z0-9_-]"), "_")}.json")

    fun <T> readNow(account: String, name: String, serializer: KSerializer<T>): T? = try {
        file(account, name).takeIf { it.exists() }?.readText()?.let { BloomJson.decodeFromString(serializer, it) }
    } catch (_: IOException) {
        null
    } catch (_: IllegalArgumentException) {
        null
    }

    fun <T> writeNow(account: String, name: String, serializer: KSerializer<T>, value: T) {
        val target = file(account, name)
        target.parentFile?.mkdirs()
        val part = File(target.path + ".part")
        try {
            FileOutputStream(part).use {
                it.write(BloomJson.encodeToString(serializer, value).toByteArray())
                // Without this, a phone that dies right after would be left with an empty file.
                it.fd.sync()
            }
            part.renameTo(target)
        } catch (_: IOException) {
            part.delete()
        }
    }

    suspend inline fun <reified T> read(account: String, name: String): T? =
        withContext(Dispatchers.IO) { readNow(account, name, serializer<T>()) }

    suspend inline fun <reified T> write(account: String, name: String, value: T) =
        withContext(Dispatchers.IO) { writeNow(account, name, serializer<T>(), value) }

    /** Milliseconds since it was written. */
    fun age(account: String, name: String): Long = System.currentTimeMillis() - file(account, name).lastModified()

    fun forget(account: String) {
        File(root, account).deleteRecursively()
    }

    fun drop(account: String, name: String) {
        file(account, name).delete()
    }
}
