package com.iconwire.util

import java.io.File
import java.nio.file.Files
import java.nio.file.StandardCopyOption

/** The download cache the plugin shares with the `iconwire` CLI. */
object CacheFiles {
    /**
     * `$ICONWIRE_CACHE_DIR/fonts` when set (as in the CLI), otherwise the first existing
     * per-user cache (`~/.cache` on Linux, `~/Library/Caches` on macOS), else `~/.cache`.
     */
    fun fontsDir(cacheDirOverride: String?, home: String): File {
        if (!cacheDirOverride.isNullOrBlank()) return File(cacheDirOverride, "fonts")
        val candidates = listOf(
            File(home, ".cache/iconwire/fonts"),
            File(home, "Library/Caches/iconwire/fonts"),
        )
        return candidates.firstOrNull { it.isDirectory && it.listFiles()?.isNotEmpty() == true }
            ?: candidates.first()
    }

    /** Matches the CLI: any value other than empty, `0`, `false`, or `no` means offline. */
    fun isOffline(value: String?): Boolean =
        value != null && value.trim() !in setOf("", "0", "false", "no")

    /** Write through a sibling temp file so readers never see a truncated download. */
    fun writeAtomically(dest: File, bytes: ByteArray) {
        val parent = dest.absoluteFile.parentFile
        parent.mkdirs()
        val temp = File.createTempFile(".${dest.name}.", ".tmp", parent)
        try {
            temp.writeBytes(bytes)
            Files.move(temp.toPath(), dest.toPath(), StandardCopyOption.REPLACE_EXISTING, StandardCopyOption.ATOMIC_MOVE)
        } finally {
            temp.delete()
        }
    }
}
