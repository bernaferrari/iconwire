package com.iconwire.services

import com.iconwire.model.IconStyle
import com.intellij.openapi.application.ApplicationManager
import com.intellij.openapi.components.Service
import com.intellij.openapi.diagnostic.Logger
import java.awt.Font
import java.awt.Graphics2D
import java.awt.font.TextAttribute
import java.io.File
import java.text.AttributedCharacterIterator
import java.util.concurrent.ConcurrentHashMap

@Service
class SymbolFontService {
    private val log = Logger.getInstance(SymbolFontService::class.java)
    private val loadedFonts = ConcurrentHashMap<IconStyle, Font>()

    companion object {
        private const val GITHUB_RAW =
            "https://raw.githubusercontent.com/google/material-design-icons/master/variablefont"
        private const val CODEPOINTS_FILE = "MaterialSymbolsOutlined%5BFILL,GRAD,opsz,wght%5D.codepoints"

        fun getInstance(): SymbolFontService =
            ApplicationManager.getApplication().getService(SymbolFontService::class.java)
    }

    fun cacheDir(): File {
        val home = System.getProperty("user.home")
        val candidates = listOf(
            File(home, ".cache/iconwire/fonts"),
            File(home, "Library/Caches/iconwire/fonts"),
        )
        return candidates.firstOrNull { it.isDirectory && it.listFiles()?.isNotEmpty() == true }
            ?: candidates.first().also { it.mkdirs() }
    }

    fun ensureFont(style: IconStyle, refresh: Boolean = false): Font? {
        if (!refresh) {
            loadedFonts[style]?.let { return it }
        }

        val cached = File(cacheDir(), style.fontFile)
        if (!cached.exists() || refresh) {
            downloadFont(style, cached)
        }
        if (!cached.exists()) return null

        return try {
            Font.createFont(Font.TRUETYPE_FONT, cached.inputStream()).also {
                loadedFonts[style] = it
            }
        } catch (e: Exception) {
            log.warn("Failed to load font ${style.fontFile}", e)
            null
        }
    }

    fun ensureCodepoints(refresh: Boolean = false): File {
        val dest = File(cacheDir(), "codepoints.txt")
        if (!dest.exists() || refresh) {
            val bytes = HttpSupport.getBytes(
                "$GITHUB_RAW/$CODEPOINTS_FILE",
                mapOf("User-Agent" to "iconwire-plugin/0.0.1"),
            )
            if (bytes != null) {
                dest.writeBytes(bytes)
            }
        }
        return dest
    }

    fun glyph(codepointHex: String): String? {
        val code = codepointHex.trim().removePrefix("0x").toIntOrNull(16) ?: return null
        return Char(code).toString()
    }

    fun deriveFont(style: IconStyle, size: Float, filled: Boolean): Font? =
        deriveFontForPaint(style, size, filled)

    fun deriveFontForPaint(style: IconStyle, size: Float, filled: Boolean): Font? {
        val base = ensureFont(style) ?: return null
        val attrs = HashMap<AttributedCharacterIterator.Attribute, Any>()
        attrs[TextAttribute.FAMILY] = base
        attrs[TextAttribute.SIZE] = size
        if (filled) {
            attrs[TextAttribute.WEIGHT] = TextAttribute.WEIGHT_BOLD
            attrs[TextAttribute.TRACKING] = TextAttribute.TRACKING_TIGHT
        } else {
            attrs[TextAttribute.WEIGHT] = TextAttribute.WEIGHT_REGULAR
        }
        return try {
            base.deriveFont(attrs)
        } catch (e: Exception) {
            val derived = base.deriveFont(size)
            if (filled) derived.deriveFont(Font.BOLD) else derived
        }
    }

    fun ensureAllAssets(refresh: Boolean = false) {
        ensureCodepoints(refresh)
        IconStyle.entries.forEach { ensureFont(it, refresh) }
    }

    fun paintGlyph(
        g2: Graphics2D,
        font: Font,
        glyph: String,
        filled: Boolean,
        centerX: Float,
        centerY: Float,
    ) {
        val metrics = g2.getFontMetrics(font)
        val x = centerX - metrics.stringWidth(glyph) / 2f
        val y = centerY - (metrics.ascent + metrics.descent) / 2f + metrics.ascent
        val previous = g2.font
        g2.font = font
        g2.drawString(glyph, x, y)
        g2.font = previous
    }

    private fun downloadFont(style: IconStyle, dest: File) {
        val encoded = style.fontFile.replace("[", "%5B").replace("]", "%5D")
        val url = "$GITHUB_RAW/$encoded"
        try {
            dest.parentFile?.mkdirs()
            val bytes = HttpSupport.getBytes(url, mapOf("User-Agent" to "iconwire-plugin/0.0.1"))
            if (bytes != null) {
                dest.writeBytes(bytes)
            }
        } catch (e: Exception) {
            log.warn("Failed to download font $url", e)
        }
    }
}
