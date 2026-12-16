package com.iconwire.services

import com.iconwire.settings.IconWireSettings
import com.iconwire.util.CliArgs
import com.iconwire.util.CliPathResolver
import com.intellij.execution.configurations.GeneralCommandLine
import com.intellij.execution.process.OSProcessHandler
import com.intellij.execution.process.ProcessEvent
import com.intellij.execution.process.ProcessListener
import com.intellij.execution.process.ProcessOutputTypes
import com.intellij.ide.plugins.cl.PluginAwareClassLoader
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

    fun cliPath(): String {
        val configured = IconWireSettings.getInstance().cliPath
        val loader = CliService::class.java.classLoader as? PluginAwareClassLoader
        val bundled = loader?.pluginDescriptor?.pluginPath?.resolve("bin")?.toFile()
        return CliPathResolver.resolve(configured, project.basePath, bundled)
    }

    fun testCli(): CliResult {
        val future = runAsync("--version")
        return future.get()
    }

    private val root: String? get() = project.basePath

    fun runAsync(vararg args: String): CompletableFuture<CliResult> {
        val future = CompletableFuture<CliResult>()
        val stdout = StringBuilder()
        val stderr = StringBuilder()

        try {
            val cmd = GeneralCommandLine(cliPath(), *args)
                .withWorkDirectory(project.basePath ?: ".")
                .withCharset(Charsets.UTF_8)

            if (args.firstOrNull() == "glyphs") {
                cmd.withEnvironment("ICONWIRE_CACHE_DIR", SymbolFontService.getInstance().cacheDir().parent)
            }
            val handler = OSProcessHandler(cmd)
            handler.addProcessListener(object : ProcessListener {
                override fun onTextAvailable(event: ProcessEvent, outputType: Key<*>) {
                    // SYSTEM events include the command line, which would corrupt JSON responses.
                    when (outputType) {
                        ProcessOutputTypes.STDOUT -> stdout.append(event.text)
                        ProcessOutputTypes.STDERR -> stderr.append(event.text)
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

    fun scan(): CompletableFuture<CliResult> = run(CliArgs.scan(root))

    fun scanWithExport(): CompletableFuture<ScanExportResult> {
        val exportFile = File.createTempFile("iconwire-scan-", ".json").apply {
            deleteOnExit()
        }
        return run(CliArgs.scan(root, exportFile.absolutePath))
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
        val generateIconFiles = ProjectService.getInstance(project)
            .shouldGenerateIconFiles(IconWireSettings.getInstance().generateIconFiles)
        val args = CliArgs.import(root, iconName, style, filled, size, generateIconFiles)
        return run(args.map { if (it == "--auto-yes") "--dry-run" else it }).thenCompose { preview ->
            if (preview.success) run(args) else CompletableFuture.completedFuture(preview)
        }
    }

    fun migrate(
        dryRun: Boolean = false,
        interactive: Boolean = false,
        force: Boolean = false,
        target: String? = null,
        source: String? = null,
    ): CompletableFuture<CliResult> =
        run(CliArgs.migrate(root, dryRun, interactive, force, target, source))

    fun replace(
        icons: List<String>,
        all: Boolean = false,
        dryRun: Boolean = false,
        interactive: Boolean = false,
        force: Boolean = false,
        import: Boolean = false,
    ): CompletableFuture<CliResult> =
        run(CliArgs.replace(root, icons, all, dryRun, interactive, force, import))

    fun refreshIndex(): CompletableFuture<CliResult> = run(CliArgs.refreshIndex())

    fun cleanup(apply: Boolean = false, force: Boolean = false): CompletableFuture<CliResult> =
        run(CliArgs.cleanup(root, apply, force))

    fun switchBackend(
        backend: String,
        dryRun: Boolean = false,
        cleanupSource: Boolean = false,
        force: Boolean = false,
    ): CompletableFuture<CliResult> =
        run(CliArgs.switchBackend(root, backend, dryRun, cleanupSource, force))

    private fun run(args: List<String>): CompletableFuture<CliResult> = runAsync(*args.toTypedArray())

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
        return run(CliArgs.config(root, exportFile.absolutePath))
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
