package com.iconwire.ui

import com.google.gson.Gson
import com.iconwire.model.IconUsage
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

    fun approvedComposeNames(): List<String> = approvePanel.approvedComposeNames(groups)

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
                        if (first.filled) "AppIcons.${first.compose_name}Icon(filled = true)"
                        else "AppIcons.${first.compose_name}Icon()"
                    } else {
                        "AppIcons.${first.compose_name}"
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

        fun show(project: Project, exportFile: File, fontMode: Boolean = true): List<String>? {
            val groups = loadGroups(exportFile, fontMode)
            if (groups.isEmpty()) return emptyList()
            val dialog = IconApproveDialog(project, groups)
            if (!dialog.showAndGet()) return null
            return dialog.approvedComposeNames()
        }
    }
}