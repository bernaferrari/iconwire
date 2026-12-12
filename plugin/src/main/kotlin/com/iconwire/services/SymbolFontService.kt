package com.iconwire.services

import com.iconwire.model.IconStyle
import com.iconwire.util.CacheFiles
import com.intellij.openapi.application.ApplicationManager
import com.intellij.openapi.components.Service
import com.intellij.openapi.diagnostic.Logger
import java.io.File

@Service
class SymbolFontService {
    private val log = Logger.getInstance(SymbolFontService::class.java)

    companion object {
        private const val GITHUB_RAW =
            "https://raw.githubusercontent.com/google/material-design-icons/master/variablefont"
        private const val CODEPOINTS_FILE = "MaterialSymbolsOutlined%5BFILL,GRAD,opsz,wght%5D.codepoints"

        fun getInstance(): SymbolFontService =
            ApplicationManager.getApplication().getService(SymbolFontService::class.java)
    }

    fun cacheDir(): File =
        CacheFiles.fontsDir(System.getenv("ICONWIRE_CACHE_DIR"), System.getProperty("user.home"))
            .also { it.mkdirs() }

    fun ensureCodepoints(refresh: Boolean = false): File {
        val dest = File(cacheDir(), "codepoints.txt")
        if (!dest.exists() || refresh) {
            download("$GITHUB_RAW/$CODEPOINTS_FILE", dest)
        }
        return dest
    }

    fun ensureAllAssets(refresh: Boolean = false) {
        ensureCodepoints(refresh)
        for (style in IconStyle.entries) {
            val cached = File(cacheDir(), style.fontFile)
            if (refresh || !cached.exists()) downloadFont(style, cached)
        }
    }

    private fun downloadFont(style: IconStyle, dest: File) {
        val encoded = style.fontFile.replace("[", "%5B").replace("]", "%5D")
        download("$GITHUB_RAW/$encoded", dest)
    }

    /** Download into the shared cache unless offline; failures leave any old file intact. */
    private fun download(url: String, dest: File) {
        if (CacheFiles.isOffline(System.getenv("ICONWIRE_OFFLINE"))) return
        try {
            val bytes = HttpSupport.getBytes(url, mapOf("User-Agent" to "iconwire-plugin/0.0.1"))
            if (bytes != null) CacheFiles.writeAtomically(dest, bytes)
        } catch (e: Exception) {
            log.warn("Failed to download $url", e)
        }
    }
}
