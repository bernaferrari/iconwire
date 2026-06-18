package com.iconwire.util

import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertTrue
import org.junit.jupiter.api.Test
import org.junit.jupiter.api.io.TempDir
import java.nio.file.Files
import java.nio.file.Path

class CliPathResolverTest {
    @Test
    fun prefersConfiguredExecutable(@TempDir tempDir: Path) {
        val cli = Files.createTempFile(tempDir, "iconwire", null).toFile()
        cli.setExecutable(true)

        val resolved = CliPathResolver.resolve(cli.absolutePath, tempDir.toString())

        assertEquals(cli.absolutePath, resolved)
    }

    @Test
    fun fallsBackToIconwireOnPathWhenNothingFound() {
        val resolved = CliPathResolver.resolve("", "/nonexistent/project")

        assertEquals("iconwire", resolved)
    }

    @Test
    fun discoversCliInProjectRelativeTarget(@TempDir tempDir: Path) {
        val projectDir = tempDir.resolve("sample-app")
        Files.createDirectories(projectDir)
        val targetDir = tempDir.resolve("cli/target/debug")
        Files.createDirectories(targetDir)
        val cli = targetDir.resolve("iconwire").toFile()
        cli.writeText("#!/bin/sh\necho ok\n")
        cli.setExecutable(true)

        val resolved = CliPathResolver.resolve("", projectDir.toString())

        assertTrue(resolved.endsWith("cli/target/debug/iconwire"))
    }
}