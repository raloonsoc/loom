package bloom.data

import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Base64
import androidx.core.content.edit
import bloom.core.BloomJson
import bloom.core.SubsonicClient
import java.security.KeyStore
import java.util.UUID
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.serialization.Serializable
import okhttp3.HttpUrl
import okhttp3.HttpUrl.Companion.toHttpUrl
import okhttp3.OkHttpClient

@Serializable
data class Account(val key: String, val address: String, val user: String, val secret: String) {
    val host get() = address.substringAfter("://").trimEnd('/')
}

class Accounts(context: Context, private val http: () -> OkHttpClient) {
    private val prefs = context.getSharedPreferences("accounts", Context.MODE_PRIVATE)
    private val clients = HashMap<String, SubsonicClient>()
    private val list = MutableStateFlow(
        prefs.getString("list", null)?.let { BloomJson.decodeFromString<List<Account>>(it) }.orEmpty(),
    )
    private val active = MutableStateFlow(list.value.find { it.key == prefs.getString("current", null) } ?: list.value.firstOrNull())

    val all: StateFlow<List<Account>> get() = list
    val current: StateFlow<Account?> get() = active

    @Synchronized
    fun client(account: Account) = clients.getOrPut(account.key) {
        SubsonicClient(http(), account.address.toHttpUrl(), account.user) { Vault.open(account.secret) }
    }

    fun password(account: Account): String = Vault.open(account.secret)

    /** Checks the login with the server before saving it. */
    suspend fun add(address: HttpUrl, user: String, password: String) {
        SubsonicClient(http(), address, user, { password }).ping()
        put(address, user, password)
    }

    /** A login another device has already checked. */
    fun put(address: HttpUrl, user: String, password: String) {
        val old = list.value.find { it.address == address.toString() && it.user == user }
        val account = Account(old?.key ?: UUID.randomUUID().toString(), address.toString(), user, Vault.seal(password))
        synchronized(this) { clients.remove(account.key) }
        list.value = list.value.filterNot { it.key == account.key } + account
        select(account)
    }

    fun select(account: Account?) {
        active.value = account
        save()
    }

    fun remove(account: Account) {
        list.value -= account
        synchronized(this) { clients.remove(account.key) }
        if (active.value?.key == account.key) active.value = list.value.firstOrNull()
        save()
    }

    private fun save() = prefs.edit {
        putString("list", BloomJson.encodeToString(list.value))
        putString("current", active.value?.key)
    }
}

/** Passwords are encrypted with a key that never leaves the phone's key store. */
private object Vault {
    private const val ALIAS = "bloom"
    private const val MODE = "AES/GCM/NoPadding"

    private fun key(): SecretKey {
        val store = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
        (store.getKey(ALIAS, null) as? SecretKey)?.let { return it }
        return KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore").apply {
            init(
                KeyGenParameterSpec.Builder(ALIAS, KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT)
                    .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                    .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                    .build(),
            )
        }.generateKey()
    }

    fun seal(text: String): String {
        val cipher = Cipher.getInstance(MODE).apply { init(Cipher.ENCRYPT_MODE, key()) }
        return Base64.encodeToString(cipher.iv + cipher.doFinal(text.toByteArray()), Base64.NO_WRAP)
    }

    fun open(sealed: String): String {
        val bytes = Base64.decode(sealed, Base64.NO_WRAP)
        val cipher = Cipher.getInstance(MODE).apply { init(Cipher.DECRYPT_MODE, key(), GCMParameterSpec(128, bytes, 0, 12)) }
        return String(cipher.doFinal(bytes, 12, bytes.size - 12))
    }
}
