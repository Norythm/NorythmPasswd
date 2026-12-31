package com.norythm.passwd.ui.icons

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.graphics.vector.path
import androidx.compose.ui.unit.dp

/**
 * Custom stroke-matched Material-compatible vector icons (zero Unicode emojis).
 */
object NorythmIcons {
    private fun strokeIcon(name: String, block: ImageVector.Builder.() -> Unit): ImageVector =
        ImageVector.Builder(
            name = name,
            defaultWidth = 24.dp,
            defaultHeight = 24.dp,
            viewportWidth = 24f,
            viewportHeight = 24f,
        ).apply(block).build()

    private val stroke = SolidColor(Color.White)

    val Key: ImageVector by lazy {
        strokeIcon("Key") {
            path(stroke = stroke, strokeLineWidth = 2f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(12f, 15.5f)
                arcTo(4.5f, 4.5f, 0f, true, true, 3f, 15.5f)
                arcTo(4.5f, 4.5f, 0f, true, true, 12f, 15.5f)
                moveTo(21f, 2f)
                lineTo(11.4f, 11.6f)
                moveTo(15.5f, 7.5f)
                lineTo(18.5f, 10.5f)
                lineTo(22f, 7f)
                lineTo(19f, 4f)
            }
        }
    }

    val ClockOtp: ImageVector by lazy {
        strokeIcon("ClockOtp") {
            path(stroke = stroke, strokeLineWidth = 2f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(21f, 12f)
                arcTo(9f, 9f, 0f, true, true, 3f, 12f)
                arcTo(9f, 9f, 0f, true, true, 21f, 12f)
                moveTo(12f, 7f)
                lineTo(12f, 12f)
                lineTo(15.5f, 14f)
            }
        }
    }

    val CloudUpload: ImageVector by lazy {
        strokeIcon("CloudUpload") {
            path(stroke = stroke, strokeLineWidth = 2f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(6f, 17f)
                horizontalLineTo(18f)
                arcTo(4f, 4f, 0f, false, false, 18.5f, 9.1f)
                arcTo(6f, 6f, 0f, false, false, 6.8f, 8.2f)
                arcTo(4.5f, 4.5f, 0f, false, false, 6f, 17f)
                moveTo(12f, 12f)
                lineTo(12f, 21f)
                moveTo(9f, 15f)
                lineTo(12f, 12f)
                lineTo(15f, 15f)
            }
        }
    }

    val ShieldCheck: ImageVector by lazy {
        strokeIcon("ShieldCheck") {
            path(stroke = stroke, strokeLineWidth = 2f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(12f, 22f)
                lineTo(19f, 17f)
                verticalLineTo(6f)
                lineTo(12f, 2f)
                lineTo(5f, 6f)
                verticalLineTo(17f)
                close()
                moveTo(9f, 12f)
                lineTo(11f, 14f)
                lineTo(15.5f, 9.5f)
            }
        }
    }

    val Wallet: ImageVector by lazy {
        strokeIcon("Wallet") {
            path(stroke = stroke, strokeLineWidth = 2f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(3f, 6f)
                horizontalLineTo(21f)
                verticalLineTo(19f)
                horizontalLineTo(3f)
                close()
                moveTo(16f, 12f)
                horizontalLineTo(21f)
                verticalLineTo(15f)
                horizontalLineTo(16f)
                close()
            }
        }
    }

    val Sliders: ImageVector by lazy {
        strokeIcon("Sliders") {
            path(stroke = stroke, strokeLineWidth = 2f, strokeLineCap = StrokeCap.Round) {
                moveTo(4f, 21f); lineTo(4f, 14f)
                moveTo(4f, 10f); lineTo(4f, 3f)
                moveTo(12f, 21f); lineTo(12f, 12f)
                moveTo(12f, 8f); lineTo(12f, 3f)
                moveTo(20f, 21f); lineTo(20f, 16f)
                moveTo(20f, 12f); lineTo(20f, 3f)
                moveTo(1f, 14f); lineTo(7f, 14f)
                moveTo(9f, 8f); lineTo(15f, 8f)
                moveTo(17f, 16f); lineTo(23f, 16f)
            }
        }
    }

    val Lock: ImageVector by lazy {
        strokeIcon("Lock") {
            path(stroke = stroke, strokeLineWidth = 2f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(4f, 11f)
                horizontalLineTo(20f)
                verticalLineTo(21f)
                horizontalLineTo(4f)
                close()
                moveTo(7f, 11f)
                verticalLineTo(7f)
                arcTo(5f, 5f, 0f, false, true, 17f, 7f)
                verticalLineTo(11f)
            }
        }
    }

    val Plus: ImageVector by lazy {
        strokeIcon("Plus") {
            path(stroke = stroke, strokeLineWidth = 2f, strokeLineCap = StrokeCap.Round) {
                moveTo(12f, 5f); lineTo(12f, 19f)
                moveTo(5f, 12f); lineTo(19f, 12f)
            }
        }
    }

    val Copy: ImageVector by lazy {
        strokeIcon("Copy") {
            path(stroke = stroke, strokeLineWidth = 2f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(9f, 9f); horizontalLineTo(21f); verticalLineTo(21f); horizontalLineTo(9f); close()
                moveTo(5f, 15f); horizontalLineTo(3f); verticalLineTo(3f); horizontalLineTo(15f); verticalLineTo(5f)
            }
        }
    }

    val Trash: ImageVector by lazy {
        strokeIcon("Trash") {
            path(stroke = stroke, strokeLineWidth = 2f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(3f, 6f); horizontalLineTo(21f)
                moveTo(6f, 6f); verticalLineTo(20f); horizontalLineTo(18f); verticalLineTo(6f)
                moveTo(9f, 6f); verticalLineTo(3f); horizontalLineTo(15f); verticalLineTo(6f)
            }
        }
    }

    val ArrowBack: ImageVector by lazy {
        strokeIcon("ArrowBack") {
            path(stroke = stroke, strokeLineWidth = 2f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(19f, 12f); lineTo(5f, 12f)
                moveTo(12f, 19f); lineTo(5f, 12f); lineTo(12f, 5f)
            }
        }
    }

    val Star: ImageVector by lazy {
        strokeIcon("Star") {
            path(fill = stroke, stroke = stroke, strokeLineWidth = 1.2f, strokeLineJoin = StrokeJoin.Round) {
                moveTo(12f, 2f)
                lineTo(15.09f, 8.26f)
                lineTo(22f, 9.27f)
                lineTo(17f, 14.14f)
                lineTo(18.18f, 21.02f)
                lineTo(12f, 17.77f)
                lineTo(5.82f, 21.02f)
                lineTo(7f, 14.14f)
                lineTo(2f, 9.27f)
                lineTo(8.91f, 8.26f)
                close()
            }
        }
    }

    val Check: ImageVector by lazy {
        strokeIcon("Check") {
            path(stroke = stroke, strokeLineWidth = 2.2f, strokeLineCap = StrokeCap.Round, strokeLineJoin = StrokeJoin.Round) {
                moveTo(20f, 6f); lineTo(9f, 17f); lineTo(4f, 12f)
            }
        }
    }
}
