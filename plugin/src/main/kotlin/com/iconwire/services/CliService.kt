package com.iconwire.services

import com.iconwire.settings.IconWireSettings
import com.iconwire.util.CliPathResolver
import com.intellij.execution.configurations.GeneralCommandLine
import com.intellij.execution.process.OSProcessHandler
import com.intellij.execution.process.ProcessAdapter
import com.intellij.execution.process.ProcessEvent
import com.intellij.execution.process.ProcessOutputTypes
import com.intellij.openapi.components.Service
import com.intellij.openapi.diagnostic.Logger
import com.intellij.openapi.project.Project
import com.intellij.openapi.util.Key
import java.io.File
import java.util.concurrent.CompletableFuture

@Service(Service.Level.PROJECT)
class CliService(private val project: Project) {
    private val log = Logger.getInstance(CliService::class.java)
    @Volatile
    private var cachedConfig: ProjectConfig? = null

    companion object {
        fun getInstance(project: Project): CliService =
            project.getService(CliService::class.java)
    }

    fun cliPath(): String =
        CliPathResolver.resolve(IconWireSettings.getInstance().cliPath, project.basePath)

    fun testCli(): CliResult {
        val future = runAsync("--version")
        return future.get()
    }

    private fun baseArgs(): MutableList<String> {
        return mutableListOf("--project", project.basePath ?: ".")
    }

    fun runAsync(vararg args: String): CompletableFuture<CliResult> {
        val future = CompletableFuture<CliResult>()
        val stdout = StringBuilder()
        val stderr = StringBuilder()

        try {
            val cmd = GeneralCommandLine(cliPath(), *args)
                .withWorkDirectory(project.basePath ?: ".")
                .withCharset(Charsets.UTF_8)

            val handler = OSProcessHandler(cmd)
            handler.addProcessListener(object : ProcessAdapter() {
                override fun onTextAvailable(event: ProcessEvent, outputType: Key<*>) {
                    val text = event.text
                    if (outputType == ProcessOutputTypes.STDERR) {
                        stderr.append(text)
                    } else {
                        stdout.append(text)
                    }
                }

                override fun processTerminated(event: ProcessEvent) {
                    future.complete(
                        CliResult(
                            exitCode = event.exitCode,
                            stdout = stdout.toString(),
                            stderr = stderr.toString(),
                        ),
                    )
                }
            })
            handler.startNotify()
        } catch (e: Exception) {
            log.error("Failed to run iconwire CLI", e)
            future.complete(CliResult(-1, "", e.message ?: "Unknown error"))
        }

        return future
    }

    fun scan(): CompletableFuture<CliResult> =
        runAsync("scan", *baseArgs().toTypedArray())

    fun scanWithExport(): CompletableFuture<ScanExportResult> {
        val exportFile = File.createTempFile("iconwire-scan-", ".json").apply {
            deleteOnExit()
        }
        return runAsync("scan", *baseArgs().toTypedArray(), "--export", exportFile.absolutePath)
            .thenApply { result ->
                ScanExportResult(
                    result = result,
                    exportFile = if (result.success && exportFile.exists() && exportFile.length() > 0) {
                        exportFile
                    } else {
                        null
                    },
                )
            }
    }

    fun import(iconName: String, style: String, filled: Boolean, size: Int): CompletableFuture<CliResult> {
        val settings = IconWireSettings.getInstance()
        val args = mutableListOf(
            "import",
            "--auto-yes",
            iconName,
            *baseArgs().toTypedArray(),
            "--style", style,
            "--size", size.toString(),
        )
        if (filled) args.add("--filled")
        if (!ProjectService.getInstance(project).shouldGenerateIconFiles(settings.generateIconFiles)) {
            args.add("--no-icon-files")
        }
        return runAsync(*args.toTypedArray())
    }

    fun migrate(
        dryRun: Boolean = false,
        interactive: Boolean = false,
        force: Boolean = false,
        target: String? = null,
        source: String? = null,
    ): CompletableFuture<CliResult> {
        val args = mutableListOf("migrate", *baseArgs().toTypedArray())
        if (dryRun) args.add("--dry-run")
        if (target != null) args.addAll(listOf("--to", target))
        if (source != null) args.addAll(listOf("--from", source))
        if (interactive) args.add("--interactive")
        if (force) args.add("--force")
        if (!dryRun && !interactive && !force) args.add("--auto-yes")
        return runAsync(*args.toTypedArray())
    }

    fun replace(
        icons: List<String>,
        all: Boolean = false,
        dryRun: Boolean = false,
        interactive: Boolean = false,
        force: Boolean = false,
        import: Boolean = false,
    ): CompletableFuture<CliResult> {
        val args = mutableListOf("replace", *baseArgs().toTypedArray())
        if (all) {
            args.add("--all")
        } else {
            args.addAll(icons)
        }
        if (dryRun) args.add("--dry-run")
        if (interactive) args.add("--interactive")
        if (force) args.add("--force")
        if (import) args.add("--import")
        if (!dryRun && !interactive && !force) args.add("--auto-yes")
        return runAsync(*args.toTypedArray())
    }

    fun refreshIndex(): CompletableFuture<CliResult> =
        runAsync("index", "--refresh")

    fun cleanup(apply: Boolean = false, force: Boolean = false): CompletableFuture<CliResult> {
        val args = mutableListOf("cleanup", *baseArgs().toTypedArray())
        if (apply) {
            args.add("--apply")
            args.add(if (force) "--force" else "--auto-yes")
        }
        return runAsync(*args.toTypedArray())
    }

    fun switchBackend(
        backend: String,
        dryRun: Boolean = false,
        cleanupSource: Boolean = false,
        force: Boolean = false,
    ): CompletableFuture<CliResult> {
        val args = mutableListOf("switch", backend, *baseArgs().toTypedArray())
        if (dryRun) {
            args.add("--dry-run")
        } else {
            args.add(if (force) "--force" else "--auto-yes")
        }
        if (cleanupSource) args.add("--cleanup-source")
        return runAsync(*args.toTypedArray())
    }

    fun resolvedConfig(): CompletableFuture<ProjectConfig> =
        exportConfig().thenApply { file ->
            val config = file?.readText()?.let { ProjectConfig.fromJson(it) }
                ?: ProjectConfig.load(project.basePath)
            cachedConfig = config
            config
        }

    fun exportConfig(): CompletableFuture<File?> {
        val exportFile = File.createTempFile("iconwire-config-", ".json").apply {
            deleteOnExit()
        }
        return runAsync("config", *baseArgs().toTypedArray(), "--export", exportFile.absolutePath)
            .thenApply { result ->
                if (result.success && exportFile.exists() && exportFile.length() > 0) {
                    exportFile
                } else {
                    null
                }
            }
    }
}

data class CliResult(
    val exitCode: Int,
    val stdout: String,
    val stderr: String,
) {
    val success: Boolean get() = exitCode == 0
    val output: String get() = if (stderr.isNotBlank()) "$stdout\n$stderr" else stdout
}

data class ScanExportResult(
    val result: CliResult,
    val exportFile: File?,
)
