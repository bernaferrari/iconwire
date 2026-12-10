package com.iconwire.util

/**
 * Builds the argument lists the plugin passes to the `iconwire` CLI.
 *
 * Kept free of IDE services so the safety contract is unit-testable:
 * - a mutation is either a `--dry-run`, `--interactive`, or explicitly confirmed with
 *   `--auto-yes`; the CLI never waits on a hidden stdin prompt;
 * - `--force` (which bypasses the clean-Git gate) appears only when the caller asked for it.
 */
object CliArgs {
    private fun project(root: String?) = listOf("--project", root ?: ".")

    private fun confirmation(dryRun: Boolean, interactive: Boolean, force: Boolean): List<String> = buildList {
        if (dryRun) add("--dry-run")
        if (interactive) add("--interactive")
        if (force) add("--force")
        if (!dryRun && !interactive && !force) add("--auto-yes")
    }

    fun scan(root: String?, exportPath: String? = null): List<String> = buildList {
        add("scan")
        addAll(project(root))
        if (exportPath != null) addAll(listOf("--export", exportPath))
    }

    fun import(
        root: String?,
        iconName: String,
        style: String,
        filled: Boolean,
        size: Int,
        generateIconFiles: Boolean,
    ): List<String> = buildList {
        addAll(listOf("import", "--auto-yes", iconName))
        addAll(project(root))
        addAll(listOf("--style", style, "--size", size.toString()))
        if (filled) add("--filled")
        if (!generateIconFiles) add("--no-icon-files")
    }

    fun migrate(
        root: String?,
        dryRun: Boolean = false,
        interactive: Boolean = false,
        force: Boolean = false,
        target: String? = null,
        source: String? = null,
    ): List<String> = buildList {
        add("migrate")
        addAll(project(root))
        if (target != null) addAll(listOf("--to", target))
        if (source != null) addAll(listOf("--from", source))
        addAll(confirmation(dryRun, interactive, force))
    }

    fun replace(
        root: String?,
        icons: List<String>,
        all: Boolean = false,
        dryRun: Boolean = false,
        interactive: Boolean = false,
        force: Boolean = false,
        import: Boolean = false,
    ): List<String> = buildList {
        add("replace")
        addAll(project(root))
        if (all) add("--all") else addAll(icons)
        if (import) add("--import")
        addAll(confirmation(dryRun, interactive, force))
    }

    fun cleanup(root: String?, apply: Boolean = false, force: Boolean = false): List<String> = buildList {
        add("cleanup")
        addAll(project(root))
        if (apply) {
            add("--apply")
            add(if (force) "--force" else "--auto-yes")
        }
    }

    fun switchBackend(
        root: String?,
        backend: String,
        dryRun: Boolean = false,
        cleanupSource: Boolean = false,
        force: Boolean = false,
    ): List<String> = buildList {
        addAll(listOf("switch", backend))
        addAll(project(root))
        when {
            dryRun -> add("--dry-run")
            force -> add("--force")
            else -> add("--auto-yes")
        }
        if (cleanupSource) add("--cleanup-source")
    }

    fun config(root: String?, exportPath: String): List<String> =
        listOf("config") + project(root) + listOf("--export", exportPath)

    fun refreshIndex(): List<String> = listOf("index", "--refresh")
}
