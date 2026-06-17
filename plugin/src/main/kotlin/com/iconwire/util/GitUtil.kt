package com.iconwire.util

object GitUtil {
    data class Status(
        val isRepo: Boolean,
        val dirtyFiles: List<String>,
    ) {
        val isClean: Boolean get() = !isRepo || dirtyFiles.isEmpty()
    }

    fun checkStatus(projectRoot: String): Status {
        val insideWorkTree = runGit(projectRoot, "rev-parse", "--is-inside-work-tree")?.trim()
        if (insideWorkTree != "true") {
            return Status(isRepo = false, dirtyFiles = emptyList())
        }

        val porcelain = runGit(projectRoot, "status", "--porcelain").orEmpty()
        val dirtyFiles = porcelain.lines()
            .filter { it.isNotBlank() }
            .map { it.drop(3).trim() }

        return Status(isRepo = true, dirtyFiles = dirtyFiles)
    }

    private fun runGit(projectRoot: String, vararg args: String): String? {
        return try {
            val process = ProcessBuilder(listOf("git", "-C", projectRoot) + args)
                .redirectErrorStream(true)
                .start()
            val output = process.inputStream.bufferedReader().readText()
            if (process.waitFor() == 0) output else null
        } catch (_: Exception) {
            null
        }
    }
}