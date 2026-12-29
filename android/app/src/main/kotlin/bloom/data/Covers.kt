package bloom.data

import android.content.Context
import bloom.graph
import coil3.request.ImageRequest

/** Only two sizes, so every screen shares the same cached files. */
enum class CoverSize(val px: Int) { Small(200), Large(900) }

fun coverRequest(context: Context, cover: String, size: CoverSize): ImageRequest? {
    val graph = context.graph
    val account = graph.accounts.current.value ?: return null
    // The address carries a login token that changes, so the cache goes by the cover's own id.
    val key = "${account.key}/$cover/${size.px}"
    return ImageRequest.Builder(context).data(graph.accounts.client(account).coverUrl(cover, size.px))
        .diskCacheKey(key).memoryCacheKeyExtra("cover", key).build()
}
