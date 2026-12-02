package com.iconwire.toolwindow.symbols

import com.intellij.icons.AllIcons
import com.intellij.ui.components.JBLabel
import com.intellij.ui.components.JBPanel
import com.intellij.util.ui.JBUI
import com.intellij.util.ui.UIUtil
import java.awt.BorderLayout
import java.awt.FlowLayout
import java.awt.Font
import javax.swing.BorderFactory
import javax.swing.JButton
import javax.swing.JPanel
import javax.swing.SwingConstants

class SymbolPreviewPanel : JBPanel<SymbolPreviewPanel>(BorderLayout()) {
    val previewGlyph = JBLabel("", SwingConstants.CENTER)
    val previewName = JBLabel("Select an icon", SwingConstants.CENTER)
    val previewMeta = JBLabel(" ", SwingConstants.CENTER)
    val previewCode = JBLabel(" ", SwingConstants.CENTER)

    var onCopyName: (() -> Unit)? = null
    var onCopyCode: (() -> Unit)? = null

    init {
        border = JBUI.Borders.emptyLeft(12)
        isOpaque = false

        previewName.font = previewName.font.deriveFont(Font.BOLD, previewName.font.size2D + 1f)
        previewMeta.font = previewMeta.font.deriveFont(Font.PLAIN, 11f)
        previewMeta.foreground = UIUtil.getLabelDisabledForeground()
        previewCode.font = JBUI.Fonts.smallFont()
        previewCode.foreground = UIUtil.getLabelDisabledForeground()
        previewGlyph.preferredSize = java.awt.Dimension(JBUI.scale(96), JBUI.scale(96))

        val card = JBPanel<JBPanel<*>>(BorderLayout()).apply {
            border = BorderFactory.createCompoundBorder(
                JBUI.Borders.customLine(UIUtil.getBoundsColor(), 1),
                JBUI.Borders.empty(16),
            )
            background = UIUtil.getPanelBackground()
            isOpaque = true
        }

        val header = JBLabel("Preview", SwingConstants.CENTER).apply {
            border = JBUI.Borders.emptyBottom(8)
            foreground = UIUtil.getLabelDisabledForeground()
        }

        val glyphPanel = JBPanel<JBPanel<*>>(BorderLayout()).apply {
            isOpaque = false
            border = JBUI.Borders.empty(8, 0, 12, 0)
            add(previewGlyph, BorderLayout.CENTER)
        }

        val metaPanel = JBPanel<JBPanel<*>>(BorderLayout(0, 4)).apply {
            isOpaque = false
            add(previewName, BorderLayout.NORTH)
            add(previewMeta, BorderLayout.CENTER)
            add(previewCode, BorderLayout.SOUTH)
        }

        val copyRow = JPanel(FlowLayout(FlowLayout.CENTER, JBUI.scale(6), 0)).apply {
            isOpaque = false
            border = JBUI.Borders.emptyTop(12)
            add(JButton("Copy name", AllIcons.Actions.Copy).apply {
                addActionListener { onCopyName?.invoke() }
            })
            add(JButton("Copy code", AllIcons.Actions.Copy).apply {
                addActionListener { onCopyCode?.invoke() }
            })
        }

        card.add(header, BorderLayout.NORTH)
        card.add(glyphPanel, BorderLayout.CENTER)
        val footer = JPanel(BorderLayout()).apply {
            isOpaque = false
            add(metaPanel, BorderLayout.CENTER)
            add(copyRow, BorderLayout.SOUTH)
        }
        card.add(footer, BorderLayout.SOUTH)
        add(card, BorderLayout.CENTER)
    }

    fun clear() {
        previewGlyph.text = ""
        previewName.text = "Select an icon"
        previewMeta.text = " "
        previewCode.text = " "
    }
}