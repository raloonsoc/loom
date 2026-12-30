package loom.ui

import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.autofill.ContentType
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.contentType
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.unit.dp
import java.io.IOException
import kotlinx.coroutines.launch
import loom.Graph
import loom.R
import loom.core.SubsonicClient

@Composable
fun Login(graph: Graph, first: Boolean, onDone: () -> Unit) {
    var address by rememberSaveable { mutableStateOf("") }
    var user by rememberSaveable { mutableStateOf("") }
    var password by remember { mutableStateOf("") }
    var problem by remember { mutableStateOf<String?>(null) }
    var busy by remember { mutableStateOf(false) }
    val scope = rememberCoroutineScope()
    val context = LocalContext.current
    val url = SubsonicClient.parseAddress(address)
    val ready = !busy && address.isNotBlank() && user.isNotBlank() && password.isNotEmpty()
    val connect = {
        if (ready) {
            if (url == null) problem = "That address doesn't look right"
            else scope.launch {
                busy = true
                problem = null
                try {
                    graph.accounts.add(url, user.trim(), password)
                    onDone()
                } catch (error: IOException) {
                    problem = error.friendly(context)
                } finally {
                    busy = false
                }
            }
        }
    }
    Column(
        Modifier.fillMaxSize().then(if (first) Modifier.statusBarsPadding().navigationBarsPadding() else Modifier).imePadding(),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        val nav = LocalActions.current.nav
        if (!first) TopBar(nav::back)
        Column(
            Modifier.weight(1f).widthIn(max = 440.dp).verticalScroll(rememberScrollState()).padding(pagePadding(24.dp, 24.dp)),
            verticalArrangement = Arrangement.spacedBy(14.dp, Alignment.CenterVertically),
        ) {
            Glyph(R.drawable.ic_logo, size = 52.dp, tint = Green)
            Text(if (first) "Welcome to Loom" else "Add a server", style = Type.title)
            Text("Connect to your Subsonic or OpenSubsonic server.", Modifier.padding(bottom = 10.dp), style = Type.body, color = palette.muted)
            Field("Server address", address, { address = it }, KeyboardType.Uri, hint = "music.example.com")
            if (url?.isHttps == false && address.isNotBlank()) Text(
                "This connection isn't encrypted. Use it only at home or over a VPN.", style = Type.small, color = palette.muted,
            )
            Field("Username", user, { user = it }, content = ContentType.Username)
            Field("Password", password, { password = it }, KeyboardType.Password, ContentType.Password, last = true, onDone = connect)
            problem?.let { Text(it, style = Type.item, color = palette.danger) }
            BigButton(if (busy) "Connecting…" else "Connect", Modifier.fillMaxWidth().padding(top = 6.dp), enabled = ready, onClick = connect)
        }
    }
}

@Composable
private fun Field(
    label: String, value: String, onChange: (String) -> Unit, type: KeyboardType = KeyboardType.Text, content: ContentType? = null,
    hint: String = "", last: Boolean = false, onDone: () -> Unit = {},
) = Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
    Text(label, style = Type.label, color = palette.muted)
    BasicTextField(
        value, onChange,
        Modifier.fillMaxWidth().border(1.dp, palette.muted.copy(alpha = 0.6f), RoundedCornerShape(12.dp)).padding(14.dp).semantics {
            contentDescription = label
            if (content != null) contentType = content
        },
        singleLine = true, textStyle = Type.body.copy(color = palette.text), cursorBrush = SolidColor(palette.accent),
        visualTransformation = if (type == KeyboardType.Password) PasswordVisualTransformation() else VisualTransformation.None,
        keyboardOptions = KeyboardOptions(autoCorrectEnabled = false, keyboardType = type, imeAction = if (last) ImeAction.Go else ImeAction.Next),
        keyboardActions = KeyboardActions(onGo = { onDone() }),
        decorationBox = { field ->
            if (value.isEmpty()) Line(hint, Type.body, palette.muted.copy(alpha = 0.6f))
            field()
        },
    )
}
