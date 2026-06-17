package com.iconwire.ui

import com.iconwire.ui.IconApproveDialog.IconGroup
import com.intellij.ui.components.JBCheckBox
import com.intellij.ui.components.JBLabel
import com.intellij.ui.components.JBScrollPane
import com.intellij.util.ui.JBUI
import java.awt.BorderLayout
import java.awt.FlowLayout
import javax.swing.JButton
import javax.swing.JPanel

class IconApprovePanel(groups: List<IconGroup>) : JPanel(BorderLayout()) {
    private val checkboxes = groups.map { JBCheckBox(buildLabel(it), true) }

    init {
        border = JBUI.Borders.emptyTop(4)
        val listPanel = JPanel().apply {
            layout = javax.swing.BoxLayout(this, javax.swing.BoxLayout.Y_AXIS)
            isOpaque = false
            checkboxes.forEach { add(it) }
        }

        val toolbar = JPanel(FlowLayout(FlowLayout.LEFT, JBUI.scale(8), 0)).apply {
            isOpaque = false
            add(JButton("Select All").apply { addActionListener { checkboxes.forEach { it.isSelected = true } } })
            add(JButton("Select None").apply { addActionListener { checkboxes.forEach { it.isSelected = false } } })
        }

        add(
            JBLabel(
                "<html>Review replacements. Uncheck icons to skip.<br>" +
                    "<small>${groups.size} unique reference(s)</small></html>",
            ),
            BorderLayout.NORTH,
        )
        add(toolbar, BorderLayout.CENTER)
        add(JBScrollPane(listPanel).apply { border = JBUI.Borders.emptyTop(8) }, BorderLayout.SOUTH)
    }

    fun approvedComposeNames(groups: List<IconGroup>): List<String> =
        groups.filterIndexed { index, _ -> checkboxes[index].isSelected }
            .map { it.composeName }
            .distinct()

    private fun buildLabel(group: IconGroup): String =
        "${group.matchText}  →  ${group.replacement}  (${group.count} use${if (group.count == 1) "" else "s"})"
}