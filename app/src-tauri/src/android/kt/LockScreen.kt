package {{PKG}}.security

import android.content.Context
import android.content.ContextWrapper
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Lock
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
{{BIOMETRIC_IMPORTS}}
/** Shows the PIN setup or the lock screen instead of [content] while the app is locked. */
@Composable
fun LockGate(content: @Composable () -> Unit) {
    when (AppLock.state) {
        AppLock.State.OPEN -> content()
        AppLock.State.SETUP -> SetupPinScreen()
        AppLock.State.LOCKED -> UnlockScreen()
    }
}

@Composable
private fun SetupPinScreen() {
    var first by remember { mutableStateOf<String?>(null) }
    var error by remember { mutableStateOf<String?>(null) }
    var busy by remember { mutableStateOf(false) }
    val scope = rememberCoroutineScope()
    PinPad(
        title = if (first == null) "Choose a PIN" else "Repeat the PIN",
        subtitle = if (AppLock.erasedNotice) "All data was erased after too many wrong PINs. Choose a new PIN."
            else "At least ${AppLock.MIN_PIN_LENGTH} digits. It protects this app every time you open it.",
        error = error,
        busy = busy,
        button = "Continue",
    ) { pin ->
        when {
            !AppLock.isValidPin(pin) -> error = "Use at least ${AppLock.MIN_PIN_LENGTH} digits"
            first == null -> { first = pin; error = null }
            first != pin -> { first = null; error = "The PINs were different. Try again." }
            else -> {
                busy = true
                scope.launch {
                    withContext(Dispatchers.Default) { AppLock.setPin(pin) }
                    busy = false
                }
            }
        }
    }
}

@Composable
private fun UnlockScreen() {
    var error by remember { mutableStateOf<String?>(null) }
    var busy by remember { mutableStateOf(false) }
    val scope = rememberCoroutineScope()
    val context = LocalContext.current
{{BIOMETRIC_AUTO}}
    PinPad(
        title = "Enter your PIN",
        subtitle = null,
        error = error,
        busy = busy,
        button = "Unlock",
        extra = {
{{BIOMETRIC_BUTTON}}
        },
    ) { pin ->
        busy = true
        scope.launch {
            val r = withContext(Dispatchers.Default) { AppLock.tryUnlock(pin) }
            busy = false
            error = when (r) {
                is AppLock.Result.Unlocked, is AppLock.Result.Erased -> null
                is AppLock.Result.Wait -> "Too many wrong PINs. Try again in ${r.seconds} s."
                is AppLock.Result.Wrong -> buildString {
                    append("Wrong PIN")
                    r.attemptsLeft?.let { append(" — $it attempt(s) left before everything is erased") }
                    if (r.waitSeconds > 0) append(". Wait ${r.waitSeconds} s before the next try.")
                }
            }
        }
    }
}

@Composable
private fun PinPad(
    title: String,
    subtitle: String?,
    error: String?,
    busy: Boolean,
    button: String,
    extra: @Composable () -> Unit = {},
    onSubmit: (String) -> Unit,
) {
    var pin by remember(title) { mutableStateOf("") }
    val submit = {
        if (!busy && pin.isNotEmpty()) {
            val p = pin
            pin = ""
            onSubmit(p)
        }
    }
    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(MaterialTheme.colorScheme.background)
            .systemBarsPadding()
            .imePadding()
            .padding(32.dp),
        verticalArrangement = Arrangement.Center,
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Icon(Icons.Filled.Lock, contentDescription = null, modifier = Modifier.size(48.dp), tint = MaterialTheme.colorScheme.primary)
        Spacer(Modifier.height(16.dp))
        Text(title, style = MaterialTheme.typography.headlineSmall, color = MaterialTheme.colorScheme.onBackground)
        if (subtitle != null) {
            Spacer(Modifier.height(8.dp))
            Text(subtitle, style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant, textAlign = TextAlign.Center)
        }
        Spacer(Modifier.height(24.dp))
        OutlinedTextField(
            value = pin,
            onValueChange = { v -> pin = v.filter { it.isDigit() }.take(32) },
            label = { Text("PIN") },
            singleLine = true,
            visualTransformation = PasswordVisualTransformation(),
            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.NumberPassword, imeAction = ImeAction.Done),
            keyboardActions = KeyboardActions(onDone = { submit() }),
            modifier = Modifier.fillMaxWidth().testTag("pin_field"),
        )
        if (error != null) {
            Spacer(Modifier.height(8.dp))
            Text(error, color = MaterialTheme.colorScheme.error, textAlign = TextAlign.Center)
        }
        Spacer(Modifier.height(16.dp))
        Button(onClick = { submit() }, enabled = !busy, modifier = Modifier.fillMaxWidth().testTag("pin_submit")) {
            if (busy) CircularProgressIndicator(modifier = Modifier.size(18.dp), strokeWidth = 2.dp) else Text(button)
        }
        extra()
    }
}

/** App-lock settings for the settings screen: change the PIN{{DURESS_DOC}}. */
@Composable
fun LockSettings() {
    var dialog by remember { mutableStateOf<String?>(null) }
    var message by remember { mutableStateOf<String?>(null) }
    var hasDuress by remember { mutableStateOf(AppLock.hasDuressPin()) }
    val scope = rememberCoroutineScope()
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        OutlinedButton(onClick = { dialog = "pin" }, modifier = Modifier.fillMaxWidth()) { Text("Change PIN") }
        if (AppLock.DURESS_ENABLED) {
            OutlinedButton(onClick = { dialog = "duress" }, modifier = Modifier.fillMaxWidth()) {
                Text(if (hasDuress) "Change duress PIN" else "Set a duress PIN")
            }
            if (hasDuress) {
                TextButton(onClick = { AppLock.setDuressPin(null); hasDuress = false; message = "Duress PIN removed" }) { Text("Remove duress PIN") }
            }
            Text(
                "Entering the duress PIN on the lock screen silently erases everything and opens the empty app.",
                style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
        message?.let { Text(it, style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.primary) }
    }
    dialog?.let { which ->
        var value by remember { mutableStateOf("") }
        AlertDialog(
            onDismissRequest = { dialog = null },
            title = { Text(if (which == "pin") "New PIN" else "Duress PIN") },
            text = {
                OutlinedTextField(
                    value = value,
                    onValueChange = { v -> value = v.filter { it.isDigit() }.take(32) },
                    label = { Text("At least ${AppLock.MIN_PIN_LENGTH} digits") },
                    singleLine = true,
                    visualTransformation = PasswordVisualTransformation(),
                    keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.NumberPassword),
                )
            },
            confirmButton = {
                TextButton(onClick = {
                    val pin = value
                    dialog = null
                    scope.launch {
                        message = withContext(Dispatchers.Default) {
                            when {
                                !AppLock.isValidPin(pin) -> "Use at least ${AppLock.MIN_PIN_LENGTH} digits"
                                which == "pin" -> { AppLock.setPin(pin); "PIN changed" }
                                AppLock.setDuressPin(pin) -> "Duress PIN set"
                                else -> "The duress PIN must differ from your PIN"
                            }
                        }
                        hasDuress = AppLock.hasDuressPin()
                    }
                }) { Text("Save") }
            },
            dismissButton = { TextButton(onClick = { dialog = null }) { Text("Cancel") } },
        )
    }
}

internal tailrec fun Context.findActivity(): android.app.Activity? = when (this) {
    is android.app.Activity -> this
    is ContextWrapper -> baseContext.findActivity()
    else -> null
}
{{BIOMETRIC_HELPER}}
