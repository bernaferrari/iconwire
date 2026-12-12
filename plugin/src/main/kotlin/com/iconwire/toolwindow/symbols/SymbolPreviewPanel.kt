package com.iconwire.toolwindow.symbols

import com.intellij.icons.AllIcons
import com.intellij.ui.components.ActionLink
import com.intellij.ui.components.JBLabel
import com.intellij.ui.components.JBOptionButton
import com.intellij.util.ui.JBUI
import com.intellij.util.ui.UIUtil
import java.awt.BorderLayout
import java.awt.Font
import java.awt.GridLayout
import java.awt.event.ActionEvent
import javax.swing.*

class SymbolPreviewPanel : JPanel(BorderLayout(JBUI.scale(8), JBUI.scale(6))) {
    var onInsert: () -> Unit = {}
    var onImport: () -> Unit = {}
    var onCopyName: () -> Unit = {}

    val previewGlyph = JBLabel("", SwingConstants.CENTER).apply { preferredSize = JBUI.size(36, 36) }
    val previewName = JBLabel().apply { font = font.deriveFont(Font.BOLD) }
    val previewCode = JBLabel().apply {
        font = Font(Font.MONOSPACED, Font.PLAIN, JBUI.Fonts.smallFont().size)
        foreground = UIUtil.getContextHelpForeground()
    }

    private fun iconAction(label: String, image: Icon) = ActionLink("").apply {
        icon = image
        toolTipText = label
        accessibleContext.accessibleName = label
        preferredSize = JBUI.size(24, 24)
    }

    val copy = iconAction("Copy reference", AllIcons.Actions.Copy)
    val favorite = iconAction("Add to favorites", AllIcons.Nodes.NotFavoriteOnHover)
    val close = iconAction("Close preview (Esc)", AllIcons.Actions.Close)

    private fun action(name: String, invoke: () -> Unit) = object : AbstractAction(name) {
        override fun actionPerformed(e: ActionEvent) = invoke()
    }

    val insert = JBOptionButton(
        action("Insert Icon") { onInsert() },
        arrayOf(action("Import Only") { onImport() }, action("Copy Name") { onCopyName() }),
    )

    fun showFavorite(saved: Boolean) {
        favorite.icon = if (saved) AllIcons.Nodes.Favorite else AllIcons.Nodes.NotFavoriteOnHover
        favorite.toolTipText = if (saved) "Remove from favorites" else "Add to favorites"
        favorite.accessibleContext.accessibleName = favorite.toolTipText
    }

    init {
        isOpaque = false
        isVisible = false
        border = BorderFactory.createCompoundBorder(
            JBUI.Borders.customLine(UIUtil.getBoundsColor(), 1, 0, 0, 0), JBUI.Borders.empty(8),
        )
        fun row(content: JComponent, vararg actions: JButton) = JPanel(BorderLayout()).apply {
            isOpaque = false
            add(content, BorderLayout.CENTER)
            add(JPanel(GridLayout(1, actions.size)).apply {
                isOpaque = false
                actions.forEach { add(it) }
            }, BorderLayout.EAST)
        }
        add(previewGlyph, BorderLayout.WEST)
        add(JPanel(GridLayout(2, 1)).apply {
            isOpaque = false
            add(row(previewName, favorite, close))
            add(row(previewCode, copy))
        }, BorderLayout.CENTER)
        add(insert, BorderLayout.SOUTH)
    }
}
