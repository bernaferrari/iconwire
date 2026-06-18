package com.iconwire.util

import java.io.File

object CliPathResolver {
    fun resolve(configured: String, projectBase: String?): String {
        if (configured.isNotBlank()) {
            val file = File(configured)
            if (file.isFile && file.canExecute()) return configured
        }
        val candidates = listOfNotNull(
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