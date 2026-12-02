package com.iconwire.actions

import com.iconwire.services.CliResult
import com.iconwire.services.CliService
import com.iconwire.services.PsiIconService
import com.iconwire.services.IconIndexService
import com.iconwire.services.ProjectService
import com.iconwire.services.SymbolSelectionService
import com.iconwire.ui.IconApproveDialog
import com.iconwire.ui.ScanResultDialog
import com.iconwire.util.CliOutput
import com.iconwire.util.GitUtil
import com.intellij.openapi.actionSystem.AnAction
import com.intellij.openapi.actionSystem.AnActionEvent
import com.intellij.openapi.actionSystem.CommonDataKeys
import com.intellij.openapi.application.ApplicationManager
import com.intellij.openapi.application.ModalityState
import com.intellij.openapi.command.WriteCommandAction
import com.intellij.openapi.fileEditor.FileDocumentManager
import com.intellij.openapi.fileEditor.FileEditorManager
import com.intellij.openapi.project.Project
import com.intellij.openapi.util.io.FileUtil
import com.intellij.openapi.ui.Messages
import com.intellij.openapi.wm.ToolWindowManager
import java.awt.Dimension
import java.awt.KeyboardFocusManager
import java.util.concurrent.CompletableFuture
import javax.swing.JOptionPane
import javax.swing.JScrollPane
import javax.swing.JTextArea

private val ICON_REGEX = Regex("""Icons\.(?:(?:AutoMirrored)\.)?(?:Default|Filled|Outlined|Rounded|Sharp|TwoTone)\.([A-Z][a-zA-Z0-9]*)""")

private enum class GitDecision { CLEAN, OVERRIDE, CANCELLED }

class ScanAction : AnAction() {
    override fun actionPerformed(e: AnActionEvent) {
        val project = e.project ?: return
        CliService.getInstance(project).scanWithExport().thenAccept { export ->
            ApplicationManager.getApplication().invokeLater {
                ScanResultDialog.show(project, export.exportFile, export.result.output)
            }
        }
    }
}

class MigrateAction : AnAction() {
    override fun actionPerformed(e: AnActionEvent) {
        e.project?.let(::showIconMigration)
    }
}

internal fun showIconMigration(project: Project) {
    val source = Messages.showDialog(
        project,
        "Choose which icons to migrate.",
        "Migrate Icons",
        arrayOf("Compose Material Icons", "Material Symbols Library", "Generated Material Symbols", "Individual Icons", "Cancel"),
        0,
        Messages.getQuestionIcon(),
    )
    if (source == 3) {
        runStepThrough(project)
        return
    }
    if (source !in 0..2) return

    val destinations = linkedMapOf(
        "Local Kotlin vectors" to "vector",
        "Android drawable XML" to "xml",
    ).apply { if (source != 1) put("Material Symbols library (compose-icons)", "library") }
    val targetIndex = Messages.showDialog(
        project,
        "Choose what to generate.",
        "Migrate Icons",
        (destinations.keys + "Cancel").toTypedArray(),
        0,
        Messages.getQuestionIcon(),
    )
    val target = destinations.values.elementAtOrNull(targetIndex) ?: return
    val cli = CliService.getInstance(project)
    val modality = ModalityState.current()
    val run: (Boolean) -> CompletableFuture<CliResult> = { dryRun ->
        when (source) {
            0 -> cli.migrate(dryRun = dryRun, target = target, source = "icons")
            1 -> cli.migrate(dryRun = dryRun, target = target, source = "symbols")
            else -> cli.switchBackend(target, dryRun, cleanupSource = false, force = false)
        }
    }
    run(true).thenAccept { preview ->
        val application = ApplicationManager.getApplication()
        application.invokeLater({
            if (!project.isDisposed && approveMigration(project, preview)) {
                run(false).thenAccept { result -> showCliResult(project, result, "Migrate Icons", modality) }
            }
        }, modality)
    }
}

private fun approveMigration(project: Project, preview: CliResult): Boolean {
    val scroll = cliOutputPane(preview)
    val parent = KeyboardFocusManager.getCurrentKeyboardFocusManager().activeWindow
    if (!preview.success) {
        JOptionPane.showMessageDialog(parent, scroll, "Migration Preview", JOptionPane.ERROR_MESSAGE)
        return false
    }
    val choice = JOptionPane.showOptionDialog(
        parent, scroll, "Migration Preview", JOptionPane.DEFAULT_OPTION, JOptionPane.PLAIN_MESSAGE,
        null, arrayOf("Cancel", "Apply"), "Cancel",
    )
    if (choice != 1) return false
    val root = project.basePath ?: return false
    val documents = FileDocumentManager.getInstance()
    if (documents.unsavedDocuments.any { doc ->
        documents.getFile(doc)?.path?.let { FileUtil.isAncestor(root, it, false) } == true
    }) {
        Messages.showWarningDialog(project, "Save open files before applying the migration.", "Migrate Icons")
        return false
    }
    return true
}

class ReplaceAction : AnAction() {
    override fun actionPerformed(e: AnActionEvent) {
        val project = e.project ?: return
        val editor = e.getData(CommonDataKeys.EDITOR)

        val iconName = editor?.let { ed ->
            ICON_REGEX.find(ed.document.text, ed.caretModel.offset)?.groupValues?.get(1)
        }

        val input = Messages.showInputDialog(
            project,
            "Enter icon compose name (e.g. Home) or leave blank to replace all:",
            "IconWire Replace",
            Messages.getQuestionIcon(),
            iconName ?: "",
            null,
        ) ?: return

        val all = input.isBlank()
        val mode = Messages.showDialog(
            project,
            if (all) "Replace all deprecated icon usages?" else "Replace '$input' everywhere?",
            "IconWire Replace",
            arrayOf("Preview", "Step Through", "Apply", "Force", "Cancel"),
            0,
            Messages.getQuestionIcon(),
        )

        when (mode) {
            0 -> {
                val cli = CliService.getInstance(project)
                cli.replace(if (all) emptyList() else listOf(input), all, dryRun = true, import = true)
                    .thenAccept { result -> showCliResult(project, result, "IconWire Replace") }
            }
            1 -> {
                if (all) runStepThrough(project) else runStepThrough(project, filterIcon = input)
            }
            2 -> {
                val git = checkGitClean(project)
                if (git == GitDecision.CANCELLED) return
                CliService.getInstance(project)
                    .replace(if (all) emptyList() else listOf(input), all, force = git == GitDecision.OVERRIDE, import = true)
                    .thenAccept { result -> showCliResult(project, result, "IconWire Replace") }
            }
            3 -> {
                CliService.getInstance(project)
                    .replace(if (all) emptyList() else listOf(input), all, force = true, import = true)
                    .thenAccept { result -> showCliResult(project, result, "IconWire Replace") }
            }
            else -> return
        }
    }
}

class RefreshIndexAction : AnAction() {
    override fun actionPerformed(e: AnActionEvent) {
        ApplicationManager.getApplication().executeOnPooledThread {
            val index = IconIndexService.getInstance().refreshIndex()
            ApplicationManager.getApplication().invokeLater {
                Messages.showInfoMessage("Indexed ${index.icons.size} Material Symbols.", "IconWire")
            }
        }
    }
}

class CleanupAction : AnAction() {
    override fun actionPerformed(e: AnActionEvent) {
        val project = e.project ?: return
        val mode = Messages.showDialog(
            project,
            "Find unused ic_* VectorDrawable XML files from legacy XML imports.\n" +
                "Font-mode projects usually have nothing to clean here.",
            "IconWire Cleanup",
            arrayOf("Preview", "Delete", "Cancel"),
            0,
            Messages.getQuestionIcon(),
        )

        val future = when (mode) {
            0 -> CliService.getInstance(project).cleanup(apply = false)
            1 -> {
                val git = checkGitClean(project)
                if (git == GitDecision.CANCELLED) return
                CliService.getInstance(project).cleanup(
                    apply = true,
                    force = git == GitDecision.OVERRIDE,
                )
            }
            else -> return
        }

        future.thenAccept { result -> showCliResult(project, result, "IconWire Cleanup") }
    }
}

class SwitchBackendAction : AnAction() {
    override fun actionPerformed(e: AnActionEvent) {
        val project = e.project ?: return
        val target = when (
            Messages.showDialog(
                project,
                "Choose how the generated icon files are implemented. Call sites keep the same names.",
                "IconWire Switch Backend",
                arrayOf("Local Kotlin (.kt)", "compose-icons Library", "Android Drawable XML", "Cancel"),
                0,
                Messages.getQuestionIcon(),
            )
        ) {
            0 -> "vector"
            1 -> "library"
            2 -> "xml"
            else -> return
        }
        val mode = Messages.showDialog(
            project,
            "Switch managed icons to '$target'? Old XML is retained unless you explicitly remove it.",
            "IconWire Switch Backend",
            arrayOf("Preview", "Switch", "Switch & Remove Old XML", "Cancel"),
            0,
            Messages.getWarningIcon(),
        )
        if (mode !in 0..2) return
        val dryRun = mode == 0
        val cleanupSource = mode == 2
        val force = if (dryRun) {
            false
        } else {
            when (checkGitClean(project)) {
                GitDecision.CLEAN -> false
                GitDecision.OVERRIDE -> true
                GitDecision.CANCELLED -> return
            }
        }
        CliService.getInstance(project)
            .switchBackend(target, dryRun, cleanupSource, force)
            .thenAccept { result -> showCliResult(project, result, "IconWire Switch Backend") }
    }
}

class OpenToolWindowAction : AnAction() {
    override fun actionPerformed(e: AnActionEvent) {
        val project = e.project ?: return
        ToolWindowManager.getInstance(project).getToolWindow("Material Symbols")?.show()
    }
}

class InsertAtCursorAction : AnAction() {
    override fun actionPerformed(e: AnActionEvent) {
        val project = e.project ?: return
        val editor = FileEditorManager.getInstance(project).selectedTextEditor
        val selection = SymbolSelectionService.getInstance(project)
        val entry = selection.lastEntry

        if (editor != null && entry != null) {
            val projectService = ProjectService.getInstance(project)
            val filter = selection.lastFilter
            val code = projectService.insertCode(entry.name, filter.style, filter.filled, filter.size)
            WriteCommandAction.runWriteCommandAction(project) {
                projectService.insertAtCursor(editor, code)
            }
            return
        }

        OpenToolWindowAction().actionPerformed(e)
    }

    override fun update(e: AnActionEvent) {
        e.presentation.isEnabledAndVisible = e.project != null
    }
}

class MigrateUsageAction : AnAction() {
    override fun actionPerformed(e: AnActionEvent) {
        val project = e.project ?: return
        val editor = e.getData(CommonDataKeys.EDITOR) ?: return
        val match = ICON_REGEX.find(editor.document.text, editor.caretModel.offset)
        if (match == null) {
            Messages.showWarningDialog(project, "Place the caret on an Icons.* reference.", "IconWire")
            return
        }

        val iconName = match.groupValues[1]
        val mode = Messages.showDialog(
            project,
            "Replace Icons.$iconName usages and install assets?",
            "IconWire Migrate",
            arrayOf("Preview", "Step Through", "Apply", "Force", "Cancel"),
            0,
            Messages.getQuestionIcon(),
        )

        when (mode) {
            0 -> CliService.getInstance(project).replace(listOf(iconName), dryRun = true, import = true)
                .thenAccept { result -> showCliResult(project, result, "IconWire Migrate") }
            1 -> runStepThrough(project, filterIcon = iconName)
            2 -> {
                val git = checkGitClean(project)
                if (git == GitDecision.CANCELLED) return
                CliService.getInstance(project).replace(listOf(iconName), force = git == GitDecision.OVERRIDE, import = true)
                    .thenAccept { result -> showCliResult(project, result, "IconWire Migrate") }
            }
            3 -> CliService.getInstance(project).replace(listOf(iconName), force = true, import = true)
                .thenAccept { result -> showCliResult(project, result, "IconWire Migrate") }
            else -> return
        }
    }

    override fun update(e: AnActionEvent) {
        val project = e.project
        val editor = e.getData(CommonDataKeys.EDITOR)
        val onIcon = project != null && editor != null &&
            PsiIconService.getInstance(project).findIconAtCaret(editor) != null
        e.presentation.isEnabledAndVisible = onIcon
    }
}

private fun runStepThrough(project: Project, filterIcon: String? = null) {
    CliService.getInstance(project).scanWithExport().thenAccept { export ->
        ApplicationManager.getApplication().invokeLater {
            val file = export.exportFile
            if (file == null) {
                showCliResult(project, export.result, "IconWire Scan")
                return@invokeLater
            }

            val fontMode = ProjectService.getInstance(project).projectConfig().isFontMode
            val approved = IconApproveDialog.show(project, file, fontMode, filterIcon) ?: return@invokeLater

            if (approved.isEmpty()) {
                Messages.showInfoMessage(project, "No icons selected.", "IconWire")
                return@invokeLater
            }

            val git = checkGitClean(project)
            if (git == GitDecision.CANCELLED) return@invokeLater

            CliService.getInstance(project)
                .replace(approved, force = git == GitDecision.OVERRIDE, import = true)
                .thenAccept { result -> showCliResult(project, result, "IconWire Replace") }
        }
    }
}

private fun showCliResult(project: Project, result: CliResult, title: String, modality: ModalityState = ModalityState.nonModal()) {
    ApplicationManager.getApplication().invokeLater({
        if (project.isDisposed) return@invokeLater
        JOptionPane.showMessageDialog(
            KeyboardFocusManager.getCurrentKeyboardFocusManager().activeWindow,
            cliOutputPane(result),
            "$title${if (result.success) "" else " — Error"}",
            if (result.success) JOptionPane.INFORMATION_MESSAGE else JOptionPane.ERROR_MESSAGE,
        )
    }, modality)
}

private fun cliOutputPane(result: CliResult): JScrollPane {
    val message = CliOutput.clean(result.output).ifBlank { "No output from iconwire CLI." }
    val lines = message.lines().size.coerceIn(8, 24)
    val area = JTextArea(message, lines, 72).apply {
        isEditable = false
        lineWrap = true
        wrapStyleWord = true
        caretPosition = 0
    }
    return JScrollPane(area).apply {
        preferredSize = Dimension(560, (lines * 18).coerceIn(160, 420))
    }
}

private fun checkGitClean(project: Project): GitDecision {
    val base = project.basePath ?: return GitDecision.CLEAN
    val status = GitUtil.checkStatus(base)
    if (status.isClean) return GitDecision.CLEAN

    val fileList = status.dirtyFiles.take(8).joinToString("\n") { "  • $it" }
    val suffix = if (status.dirtyFiles.size > 8) {
        "\n  … and ${status.dirtyFiles.size - 8} more"
    } else {
        ""
    }

    val answer = Messages.showYesNoDialog(
        project,
        "Git reports ${status.dirtyFiles.size} uncommitted change(s):\n\n$fileList$suffix\n\n" +
            "The CLI requires a clean git tree unless you force apply. Continue anyway?",
        "Uncommitted Changes",
        "Force Apply",
        "Cancel",
        Messages.getWarningIcon(),
    )
    return if (answer == Messages.YES) GitDecision.OVERRIDE else GitDecision.CANCELLED
}
