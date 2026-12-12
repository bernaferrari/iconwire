package com.iconwire.ui

import com.google.gson.Gson
import com.iconwire.services.ProjectConfig
import com.iconwire.model.ScanReport
import com.intellij.openapi.project.Project
import com.intellij.openapi.ui.DialogWrapper
import com.intellij.util.ui.JBUI
import java.io.File
import javax.swing.Action
import javax.swing.JComponent

class IconApproveDialog(
    project: Project,
    private val groups: List<IconGroup>,
) : DialogWrapper(project) {

    private val approvePanel = IconApprovePanel(groups)

    init {
        title = "IconWire — Approve Replacements"
        setOKButtonText("Apply Selected")
        init()
    }

    override fun createCenterPanel(): JComponent =
        approvePanel.apply { border = JBUI.Borders.empty() }

    fun approvedReferences(): List<String> = approvePanel.approvedReferences(groups)

    override fun createActions(): Array<Action> = arrayOf(okAction, cancelAction)

    data class IconGroup(
        val composeName: String,
        val matchText: String,
        val replacement: String,
        val count: Int,
    ) {
        val label: String get() = matchText
    }

    companion object {
        private val gson = Gson()

        fun loadGroups(exportFile: File, fontMode: Boolean = true): List<IconGroup> {
            val report = gson.fromJson(exportFile.readText(), ScanReport::class.java)
            return report.usages
                .groupBy { it.match_text }
                .map { (matchText, usages) ->
                    val first = usages.first()
                    val replacement = if (fontMode) {
                        val args = listOfNotNull(
                            "filled = true".takeIf { first.filled },
                            "autoMirrored = true".takeIf { first.auto_mirrored },
                        )
                        "${first.compose_name}Icon(${args.joinToString()})"
                    } else {
                        ProjectConfig.iconReference(first.compose_name, first.icon_style, first.filled, first.auto_mirrored)
                    }
                    IconGroup(
                        composeName = first.compose_name,
                        matchText = matchText,
                        replacement = replacement,
                        count = usages.size,
                    )
                }
                .sortedBy { it.matchText }
        }

        fun show(project: Project, exportFile: File, fontMode: Boolean = true, filterIcon: String? = null): List<String>? {
            val warnings = gson.fromJson(exportFile.readText(), ScanReport::class.java).warnings
            if (warnings.isNotEmpty()) {
                com.intellij.openapi.ui.Messages.showWarningDialog(project, warnings.joinToString("\n"), "Incomplete IconWire Scan")
                return null
            }
            val groups = loadGroups(exportFile, fontMode).filter { filterIcon == null || it.composeName.equals(filterIcon, ignoreCase = true) }
            if (groups.isEmpty()) return emptyList()
            val dialog = IconApproveDialog(project, groups)
            if (!dialog.showAndGet()) return null
            return dialog.approvedReferences()
        }
    }
}