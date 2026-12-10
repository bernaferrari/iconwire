package com.iconwire.util

import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertFalse
import org.junit.jupiter.api.Assertions.assertTrue
import org.junit.jupiter.api.Assumptions.assumeTrue
import org.junit.jupiter.api.Test
import java.io.File

class CliArgsTest {
    private val root = "/work/app"

    /** Every combination of the three mutation switches the UI can produce. */
    private val modes = listOf(false, true).flatMap { dry ->
        listOf(false, true).flatMap { interactive -> listOf(false, true).map { force -> Triple(dry, interactive, force) } }
    }

    @Test
    fun mutationsAlwaysCarryAnExplicitMode() {
        for ((dry, interactive, force) in modes) {
            for (args in listOf(
                CliArgs.migrate(root, dry, interactive, force),
                CliArgs.replace(root, listOf("Home"), dryRun = dry, interactive = interactive, force = force),
            )) {
                val explicit = listOf("--dry-run", "--interactive", "--force", "--auto-yes").filter { it in args }
                assertTrue(explicit.isNotEmpty(), "no confirmation mode in $args")
                assertFalse("--auto-yes" in args && explicit.size > 1, "--auto-yes mixed with another mode in $args")
            }
        }
    }

    @Test
    fun forceIsNeverAddedImplicitly() {
        for ((dry, interactive, _) in modes) {
            assertFalse("--force" in CliArgs.migrate(root, dry, interactive, force = false))
            assertFalse("--force" in CliArgs.replace(root, emptyList(), all = true, dryRun = dry, interactive = interactive))
        }
        assertFalse("--force" in CliArgs.cleanup(root, apply = true))
        assertFalse("--force" in CliArgs.switchBackend(root, "xml"))
        assertEquals("--force", CliArgs.switchBackend(root, "xml", force = true)[4])
    }

    @Test
    fun dryRunSwitchNeverConfirms() {
        val args = CliArgs.switchBackend(root, "library", dryRun = true, force = true)
        assertEquals(listOf("switch", "library", "--project", root, "--dry-run"), args)
    }

    @Test
    fun cleanupOnlyDeletesWhenAsked() {
        assertEquals(listOf("cleanup", "--project", root), CliArgs.cleanup(root))
        assertEquals(listOf("cleanup", "--project", root, "--apply", "--auto-yes"), CliArgs.cleanup(root, apply = true))
    }

    @Test
    fun importPassesStyleSizeAndBackendChoice() {
        assertEquals(
            listOf("import", "--auto-yes", "home", "--project", root, "--style", "rounded", "--size", "20", "--filled", "--no-icon-files"),
            CliArgs.import(root, "home", "rounded", filled = true, size = 20, generateIconFiles = false),
        )
    }

    @Test
    fun missingProjectRootFallsBackToTheWorkingDirectory() {
        assertEquals(listOf("scan", "--project", "."), CliArgs.scan(null))
    }

    /**
     * Drift check against the real CLI: each flag the plugin sends must appear in that
     * subcommand's `--help`. Skipped when no CLI binary has been built.
     */
    @Test
    fun everyFlagIsAcceptedByTheCli() {
        val cli = listOfNotNull(System.getenv("ICONWIRE_CLI"), "../cli/target/debug/iconwire", "../cli/target/release/iconwire")
            .map(::File)
            .firstOrNull { it.canExecute() }
        assumeTrue(cli != null, "build the CLI (cd cli && cargo build) to run the contract check")
        val invocations = listOf(
            CliArgs.scan(root, "/tmp/out.json"),
            CliArgs.import(root, "home", "outlined", filled = true, size = 24, generateIconFiles = false),
            CliArgs.migrate(root, dryRun = true, interactive = true, force = true, target = "xml", source = "symbols"),
            CliArgs.migrate(root),
            CliArgs.replace(root, emptyList(), all = true, dryRun = true, interactive = true, force = true, import = true),
            CliArgs.replace(root, listOf("Home")),
            CliArgs.cleanup(root, apply = true, force = true),
            CliArgs.cleanup(root, apply = true),
            CliArgs.switchBackend(root, "xml", cleanupSource = true, force = true),
            CliArgs.switchBackend(root, "xml"),
            CliArgs.switchBackend(root, "xml", dryRun = true),
            CliArgs.config(root, "/tmp/config.json"),
            CliArgs.refreshIndex(),
        )
        for (args in invocations) {
            val subcommand = args.first()
            val help = ProcessBuilder(cli!!.path, subcommand, "--help").redirectErrorStream(true).start()
                .let { process -> process.inputStream.bufferedReader().readText().also { process.waitFor() } }
            for (flag in args.filter { it.startsWith("--") }) {
                assertTrue(Regex("""(^|[\s,])${Regex.escape(flag)}\b""").containsMatchIn(help), "`iconwire $subcommand` does not accept $flag")
            }
        }
    }
}
