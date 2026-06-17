package com.iconwire.ui

import com.google.gson.Gson
import com.iconwire.model.IconUsage
import com.iconwire.model.ScanReport
import com.intellij.openapi.project.Project
import com.intellij.openapi.ui.DialogWrapper
import com.intellij.ui.components.JBCheckBox
import com.intellij.ui.components.JBLabel
import com.intellij.ui.components.JBScrollPane
import com.intellij.util.ui.JBUI
import java.awt.BorderLayout
import java.awt.GridLayout
import java.io.File
import javax.swing.Action
import javax.swing.JComponent
import javax.swing.JPanel

class IconApproveDialog(
    project: Project,
    private val groups: List<IconGroup>,
) : DialogWrapper(project) {

    private val checkboxes = groups.map { JBCheckBox(it.label, true) }

    init {
        title = "IconWire — Approve Replacements"
        setOKButtonText("Apply Selected")
        init()
    }

    override fun createCenterPanel(): JComponent {
        val listPanel = JPanel(GridLayout(groups.size.coerceAtMost(20), 1, 0, 2)).apply {
            isOpaque = false
            groups.forEachIndexed { index, group ->
                val cb = checkboxes[index]
                cb.text = "${group.matchText}  →  ${group.replacement}  (${group.count} use(s))"
                add(cb)
            }
        }

        return JPanel(BorderLayout(JBUI.scale(0), JBUI.scale(8))).apply {
            add(
                JBLabel(
                    "<html>Review each icon replacement. Uncheck any you want to skip.<br>" +
                        "<small>Filled icons will use <code>filled = true</code> in AppIcons.</small></html>",
                ),
                BorderLayout.NORTH,
            )
            add(JBScrollPane(listPanel), BorderLayout.CENTER)
            add(JBLabel("${groups.size} unique icon reference(s)"), BorderLayout.SOUTH)
        }
    }

    fun approvedComposeNames(): List<String> =
        groups.filterIndexed { index, _ -> checkboxes[index].isSelected }
            .map { it.composeName }
            .distinct()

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

        fun show(project: Project, exportFile: File): List<String>? {
            val groups = loadGroups(exportFile)
            if (groups.isEmpty()) return emptyList()
            val dialog = IconApproveDialog(project, groups)
            if (!dialog.showAndGet()) return null
            return dialog.approvedComposeNames()
        }
    }
}