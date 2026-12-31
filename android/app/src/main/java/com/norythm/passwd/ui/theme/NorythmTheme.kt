package com.norythm.passwd.ui.theme

import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color
import com.norythm.passwd.AppThemeMode

private val ObsidianDarkColors = darkColorScheme(
    primary = Color(0xFF5EA2FF),
    onPrimary = Color(0xFF090C12),
    secondary = Color(0xFF3EC66C),
    onSecondary = Color(0xFF090C12),
    background = Color(0xFF0F1218),
    onBackground = Color(0xFFECF0F7),
    surface = Color(0xFF151921),
    onSurface = Color(0xFFECF0F7),
    surfaceVariant = Color(0xFF1A1F29),
    onSurfaceVariant = Color(0xFF8491A4),
    outline = Color(0xFF222834),
    error = Color(0xFFEE5656),
)

private val SlateLightColors = lightColorScheme(
    primary = Color(0xFF2563EB),
    onPrimary = Color(0xFFFFFFFF),
    secondary = Color(0xFF16A34A),
    onSecondary = Color(0xFFFFFFFF),
    background = Color(0xFFF6F7FA),
    onBackground = Color(0xFF111318),
    surface = Color(0xFFFFFFFF),
    onSurface = Color(0xFF111318),
    surfaceVariant = Color(0xFFEDF0F5),
    onSurfaceVariant = Color(0xFF626C7E),
    outline = Color(0xFFDEE4EE),
    error = Color(0xFFDC2626),
)

private val MonochromeColors = darkColorScheme(
    primary = Color(0xFFFFFFFF),
    onPrimary = Color(0xFF000000),
    secondary = Color(0xFFD4D4D4),
    onSecondary = Color(0xFF000000),
    background = Color(0xFF000000),
    onBackground = Color(0xFFFFFFFF),
    surface = Color(0xFF0E0E0E),
    onSurface = Color(0xFFFFFFFF),
    surfaceVariant = Color(0xFF181818),
    onSurfaceVariant = Color(0xFF929292),
    outline = Color(0xFF262626),
    error = Color(0xFFEB7070),
)

@Composable
fun NorythmTheme(
    mode: AppThemeMode,
    content: @Composable () -> Unit,
) {
    val scheme = when (mode) {
        AppThemeMode.DARK -> ObsidianDarkColors
        AppThemeMode.LIGHT -> SlateLightColors
        AppThemeMode.MONOCHROME -> MonochromeColors
    }
    MaterialTheme(
        colorScheme = scheme,
        content = content,
    )
}
