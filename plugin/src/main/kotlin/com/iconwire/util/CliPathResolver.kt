package com.iconwire.util

import java.io.File

object CliPathResolver {
    fun resolve(configured: String, projectBase: String?, bundled: File? = null): String {
        if (configured.isNotBlank()) {
            val file = File(configured)
            if (file.isFile && file.canExecute()) return configured
        }
        val os = System.getProperty("os.name").lowercase()
        val platform = when {
            os.startsWith("windows") -> "windows"
            os.startsWith("mac") -> "macos"
            else -> "linux"
        }
        val arch = when (val cpu = System.getProperty("os.arch")) {
            "arm64" -> "aarch64"
            "amd64" -> "x86_64"
            else -> cpu
        }
        val suffix = if (platform == "windows") ".exe" else ""
        val binary = bundled?.resolve("iconwire-$platform-$arch$suffix")
        if (binary != null && binary.isFile && (binary.canExecute() || binary.setExecutable(true))) {
            return binary.absolutePath
        }
        val candidates = listOfNotNull(
            "/opt/homebrew/bin/iconwire",
            "/usr/local/bin/iconwire",
            "${System.getProperty("user.home")}/.cargo/bin/iconwire",
            projectBase?.let { "$it/../cli/target/release/iconwire" },
            projectBase?.let { "$it/../cli/target/debug/iconwire" },
        )
        return candidates.firstOrNull { path ->
            val file = File(path)
            file.isFile && file.canExecute()
        } ?: "iconwire"
    }
}