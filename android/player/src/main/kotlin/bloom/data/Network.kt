package bloom.data

import android.content.Context
import android.net.ConnectivityManager
import android.net.Network as AndroidNetwork
import android.net.NetworkCapabilities
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow

enum class Link { None, Metered, Unmetered }

class Network(context: Context) {
    private val manager = context.getSystemService(ConnectivityManager::class.java)
    private val state = MutableStateFlow(manager.getNetworkCapabilities(manager.activeNetwork).link())
    val link: StateFlow<Link> get() = state

    init {
        manager.registerDefaultNetworkCallback(object : ConnectivityManager.NetworkCallback() {
            override fun onCapabilitiesChanged(network: AndroidNetwork, capabilities: NetworkCapabilities) {
                state.value = capabilities.link()
            }

            override fun onLost(network: AndroidNetwork) {
                state.value = Link.None
            }
        })
    }

    private fun NetworkCapabilities?.link() = when {
        this == null -> Link.None
        hasCapability(NetworkCapabilities.NET_CAPABILITY_NOT_METERED) -> Link.Unmetered
        else -> Link.Metered
    }
}
