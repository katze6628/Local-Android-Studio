package {{PKG}}.ui.theme

import android.os.Build
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Shapes
import androidx.compose.material3.dynamicDarkColorScheme
import androidx.compose.material3.dynamicLightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.ui.platform.LocalContext
import {{PKG}}.data.AppData

private const val DYNAMIC_COLOR = {{DYNAMIC}}

val AppShapes = Shapes(
    extraSmall = RoundedCornerShape(AppTokens.CornerRadius / 3),
    small = RoundedCornerShape(AppTokens.CornerRadius / 2),
    medium = RoundedCornerShape(AppTokens.CornerRadius),
    large = RoundedCornerShape(AppTokens.CornerRadius * 1.5f),
    extraLarge = RoundedCornerShape(AppTokens.CornerRadius * 2),
)

/** True when the app currently shows its dark theme. */
@Composable
fun isAppInDarkTheme(): Boolean {
    val mode by AppData.settings.themeMode.collectAsState()
    return when (mode) {
        "dark" -> true
        "light" -> false
        else -> isSystemInDarkTheme()
    }
}

@Composable
fun AppTheme(content: @Composable () -> Unit) {
    val dark = isAppInDarkTheme()
    val colors = when {
        DYNAMIC_COLOR && Build.VERSION.SDK_INT >= Build.VERSION_CODES.S -> {
            val context = LocalContext.current
            if (dark) dynamicDarkColorScheme(context) else dynamicLightColorScheme(context)
        }
        dark -> DarkColors
        else -> LightColors
    }
    MaterialTheme(colorScheme = colors, typography = AppTypography, shapes = AppShapes, content = content)
}
