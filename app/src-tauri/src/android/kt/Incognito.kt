package {{PKG}}.security

import android.text.InputType
import android.view.inputmethod.EditorInfo
import android.view.inputmethod.InputConnection
import androidx.compose.runtime.Composable
import androidx.compose.ui.ExperimentalComposeUiApi
import androidx.compose.ui.platform.InterceptPlatformTextInput
import androidx.compose.ui.platform.PlatformTextInputInterceptor
import androidx.compose.ui.platform.PlatformTextInputMethodRequest
import androidx.compose.ui.platform.PlatformTextInputSession

/**
 * Incognito keyboard: every text field in [content] asks the keyboard not to learn from what is typed
 * (IME_FLAG_NO_PERSONALIZED_LEARNING) and not to show suggestions or autocorrect.
 */
@OptIn(ExperimentalComposeUiApi::class)
@Composable
fun IncognitoKeyboard(content: @Composable () -> Unit) {
    InterceptPlatformTextInput(interceptor = IncognitoInterceptor, content = content)
}

@OptIn(ExperimentalComposeUiApi::class)
private object IncognitoInterceptor : PlatformTextInputInterceptor {
    override suspend fun interceptStartInputMethod(
        request: PlatformTextInputMethodRequest,
        nextHandler: PlatformTextInputSession,
    ): Nothing {
        val privateRequest = object : PlatformTextInputMethodRequest {
            override fun createInputConnection(outAttributes: EditorInfo): InputConnection {
                val connection = request.createInputConnection(outAttributes)
                outAttributes.imeOptions = outAttributes.imeOptions or EditorInfo.IME_FLAG_NO_PERSONALIZED_LEARNING
                if (outAttributes.inputType and InputType.TYPE_MASK_CLASS == InputType.TYPE_CLASS_TEXT) {
                    outAttributes.inputType = (outAttributes.inputType and InputType.TYPE_TEXT_FLAG_AUTO_CORRECT.inv()) or
                        InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS
                }
                return connection
            }
        }
        nextHandler.startInputMethod(privateRequest)
    }
}
