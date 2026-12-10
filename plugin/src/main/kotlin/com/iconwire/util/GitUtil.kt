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
        return Status(isRepo = true, dirtyFiles = parsePorcelain(porcelain))
    }

    /** Paths from `git status --porcelain` v1, using the new path for renames and copies. */
    fun parsePorcelain(porcelain: String): List<String> = porcelain.lines()
        .filter { it.length > 3 }
        .map { line ->
            val path = line.substring(3)
            val target = if (line[0] == 'R' || line[0] == 'C') path.substringAfter(" -> ") else path
            target.trim().removeSurrounding("\"")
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