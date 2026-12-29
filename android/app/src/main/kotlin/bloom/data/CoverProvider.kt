package bloom.data

import android.content.ContentProvider
import android.content.ContentValues
import android.content.Context
import android.net.Uri
import android.os.ParcelFileDescriptor
import bloom.graph
import coil3.SingletonImageLoader
import java.io.FileNotFoundException
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeoutOrNull

/** Hands covers to the car and the lock screen, which can't sign in to the server or see the app's files. */
class CoverProvider : ContentProvider() {
    override fun onCreate() = true

    override fun openFile(uri: Uri, mode: String): ParcelFileDescriptor {
        val context = context ?: throw FileNotFoundException()
        val (account, cover) = uri.pathSegments.takeIf { it.size == 2 && mode == "r" } ?: throw FileNotFoundException()
        if (context.graph.accounts.current.value?.key != account) throw FileNotFoundException()
        val loader = SingletonImageLoader.get(context)
        val request = coverRequest(context, cover, CoverSize.Large) ?: throw FileNotFoundException()
        val key = request.diskCacheKey ?: throw FileNotFoundException()
        fun saved() = loader.diskCache?.openSnapshot(key)?.use {
            ParcelFileDescriptor.open(it.data.toFile(), ParcelFileDescriptor.MODE_READ_ONLY)
        }
        return saved() ?: runBlocking { withTimeoutOrNull(15_000) { loader.execute(request) } }.let { saved() }
            ?: throw FileNotFoundException("No cover $cover")
    }

    override fun getType(uri: Uri) = "image/jpeg"
    override fun query(uri: Uri, columns: Array<String>?, where: String?, args: Array<String>?, sort: String?) = null
    override fun insert(uri: Uri, values: ContentValues?) = null
    override fun delete(uri: Uri, where: String?, args: Array<String>?) = 0
    override fun update(uri: Uri, values: ContentValues?, where: String?, args: Array<String>?) = 0

    companion object {
        fun uri(context: Context, cover: String): Uri? {
            val account = context.graph.accounts.current.value ?: return null
            return Uri.Builder().scheme("content").authority("${context.packageName}.covers").appendPath(account.key).appendPath(cover).build()
        }
    }
}
