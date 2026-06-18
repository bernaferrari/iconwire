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
import com.intellij.openapi.command.WriteCommandAction
import com.intellij.openapi.fileEditor.FileEditorManager
import com.intellij.openapi.project.Project
import com.intellij.openapi.ui.Messages
import com.intellij.openapi.wm.ToolWindowManager
import java.awt.Dimension
import javax.swing.JOptionPane
import javax.swing.JScrollPane
import javax.swing.JTextArea

private val ICON_REGEX = Regex("""Icons\.(Default|Filled|Outlined|Rounded|Sharp|TwoTone)\.([A-Z][a-zA-Z0-9]*)""")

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
        val project = e.project ?: return

        val mode = Messages.showDialog(
            project,
            "How do you want to run the migration?\n\n" +
                "• Preview — dry-run, shows all changes without writing\n" +
                "• Step Through — pick which icons to replace (IDE checklist)\n" +
                "• Apply All — replace everything (requires clean git)\n" +
                "• Force Apply — skip git clean check",
            "IconWire Migrate",
            arrayOf("Preview", "Step Through", "Apply All", "Force Apply", "Cancel"),
            0,
            Messages.getQuestionIcon(),
        )

        when (mode) {
            0 -> runMigrate(project, dryRun = true)
            1 -> runStepThrough(project)
            2 -> {
                val git = checkGitClean(project)
                if (git == GitDecision.CANCELLED) return
                runMigrate(project, force = git == GitDecision.OVERRIDE)
            }
            3 -> runMigrate(project, force = true)
            else -> return
        }
    }

    private fun runMigrate(project: Project, dryRun: Boolean = false, force: Boolean = false) {
        CliService.getInstance(project)
            .migrate(dryRun = dryRun, force = force)
            .thenAccept { result -> showCliResult(project, result, "IconWire Migrate") }
    }
}

class ReplaceAction : AnAction() {
    override fun actionPerformed(e: AnActionEvent) {
        val project = e.project ?: return
        val editor = e.getData(CommonDataKeys.EDITOR)

        val iconName = editor?.let { ed ->
            ICON_REGEX.find(ed.document.text, ed.caretModel.offset)?.groupValues?.get(2)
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
                CliService.getInstance(project).cleanup(apply = true)
            }
            else -> return
        }

        future.thenAccept { result -> showCliResult(project, result, "IconWire Cleanup") }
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

        val iconName = match.groupValues[2]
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
            var approved = IconApproveDialog.show(project, file, fontMode)
            if (approved == null) return@invokeLater

            if (filterIcon != null) {
                approved = approved.filter { it.equals(filterIcon, ignoreCase = true) }
            }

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

private fun showCliResult(project: Project, result: CliResult, title: String) {
    ApplicationManager.getApplication().invokeLater {
        val message = CliOutput.clean(result.output).ifBlank { "No output from iconwire CLI." }
        val lines = message.lines().size.coerceIn(8, 24)
        val area = JTextArea(message, lines, 72).apply {
            isEditable = false
            lineWrap = true
            wrapStyleWord = true
        }
        val scroll = JScrollPane(area).apply {
            preferredSize = Dimension(560, (lines * 18).coerceIn(160, 420))
        }
        JOptionPane.showMessageDialog(
            null,
            scroll,
            "$title${if (result.success) "" else " — Error"}",
            if (result.success) JOptionPane.INFORMATION_MESSAGE else JOptionPane.ERROR_MESSAGE,
        )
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