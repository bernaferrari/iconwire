package com.iconwire.toolwindow.symbols

import com.iconwire.ui.SymbolPalette
import com.intellij.icons.AllIcons
import com.intellij.ui.components.ActionLink
import com.intellij.ui.components.JBLabel
import com.intellij.ui.components.JBOptionButton
import com.intellij.util.ui.JBUI
import com.intellij.util.ui.UIUtil
import java.awt.BorderLayout
import java.awt.Dimension
import java.awt.Font
import java.awt.Graphics
import java.awt.Graphics2D
import java.awt.RenderingHints
import java.awt.event.ActionEvent
import javax.swing.*

class SymbolPreviewPanel : JPanel(BorderLayout(JBUI.scale(10), JBUI.scale(10))) {
    var onInsert: () -> Unit = {}
    var onImport: () -> Unit = {}
    var onCopyName: () -> Unit = {}
    var onRetry: () -> Unit = {}

    val previewGlyph = object : JBLabel("", SwingConstants.CENTER) {
        init {
            preferredSize = JBUI.size(52, 52)
            isOpaque = false
        }

        override fun paintComponent(graphics: Graphics) {
            val g = graphics.create() as Graphics2D
            try {
                g.setRenderingHint(RenderingHints.KEY_ANTIALIASING, RenderingHints.VALUE_ANTIALIAS_ON)
                g.color = JBUI.CurrentTheme.ActionButton.hoverBackground()
                g.fillRoundRect(0, 0, width, height, JBUI.scale(16), JBUI.scale(16))
            } finally {
                g.dispose()
            }
            super.paintComponent(graphics)
        }
    }
    val previewName = JBLabel().apply { font = font.deriveFont(Font.BOLD) }
    val previewCode = JBLabel().apply {
        font = Font(Font.MONOSPACED, Font.PLAIN, JBUI.Fonts.smallFont().size)
        foreground = SymbolPalette.secondary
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

    val insert = object : JBOptionButton(
        action("Insert icon") { onInsert() },
        arrayOf(action("Import only") { onImport() }, action("Copy name") { onCopyName() }),
    ) {
        // Use the IDE's primary styling without taking over the editor's Enter key.
        override fun isDefaultButton() = true
        override fun getPreferredSize() = super.getPreferredSize().apply {
            height = maxOf(height, JBUI.scale(38))
        }
    }

    fun showFavorite(saved: Boolean) {
        favorite.icon = if (saved) AllIcons.Nodes.Favorite else AllIcons.Nodes.NotFavoriteOnHover
        favorite.toolTipText = if (saved) "Remove from favorites" else "Add to favorites"
        favorite.accessibleContext.accessibleName = favorite.toolTipText
    }

    private val hint = JBLabel().apply {
        font = JBUI.Fonts.smallFont()
        foreground = SymbolPalette.secondary
    }
    private val retry = ActionLink("Retry preview").apply { addActionListener { onRetry() } }
    private val importOnly = ActionLink("Import only").apply { addActionListener { onImport() } }
    private val copyName = ActionLink("Copy name").apply { addActionListener { onCopyName() } }
    private val alternatives = JPanel(BorderLayout(0, JBUI.scale(4))).apply {
        isOpaque = false
        isVisible = false
        add(hint, BorderLayout.NORTH)
        add(Box.createHorizontalBox().apply {
            add(retry)
            add(importOnly)
            add(Box.createHorizontalGlue())
            add(copyName)
        }, BorderLayout.CENTER)
    }

    internal fun showActions(state: PreviewState, enabled: Boolean, targetHint: String?) {
        val ready = state == PreviewState.EXISTING || state == PreviewState.NEW
        val message = when (state) {
            PreviewState.CHECKING -> null
            PreviewState.FAILED -> "Check the CLI and project settings."
            else -> targetHint
        }
        val caption = when (state) {
            PreviewState.CHECKING -> "Checking…"
            PreviewState.NEW -> "Add & insert"
            else -> "Insert icon"
        }
        insert.action.putValue(Action.NAME, caption)
        insert.isVisible = message == null
        insert.isEnabled = enabled && ready && message == null
        copy.isVisible = ready
        copy.isEnabled = enabled && ready
        hint.text = message
        hint.toolTipText = message
        alternatives.isVisible = message != null
        importOnly.isVisible = state == PreviewState.NEW
        retry.isVisible = state == PreviewState.FAILED
        for (link in listOf(retry, importOnly, copyName)) link.isEnabled = enabled
    }

    // Keep the reference next to Copy. In a narrow sidebar the second line can
    // use the space under the two trailing actions instead of clipping early.
    private val header = object : JPanel(null) {
        init {
            isOpaque = false
            add(previewGlyph)
            add(previewName)
            add(previewCode)
            add(copy)
            add(favorite)
            add(close)
        }

        override fun getPreferredSize() = Dimension(JBUI.scale(220), maxOf(
            JBUI.scale(52), previewName.preferredSize.height + JBUI.scale(3) + previewCode.preferredSize.height,
        ))

        override fun doLayout() {
            val narrow = width < JBUI.scale(278)
            val side = JBUI.scale(if (narrow) 42 else 52)
            val start = side + JBUI.scale(if (narrow) 8 else 10)
            val button = JBUI.scale(24)
            val actionsX = width - 2 * button
            val nameHeight = previewName.preferredSize.height
            val codeHeight = previewCode.preferredSize.height
            val gap = JBUI.scale(3)
            val top = (height - nameHeight - gap - codeHeight) / 2
            val codeY = top + nameHeight + gap
            val codeEnd = if (narrow) width else actionsX
            val copyGap = JBUI.scale(3)
            val reserved = if (copy.isVisible) button + copyGap else 0
            val codeWidth = minOf(previewCode.preferredSize.width, (codeEnd - start - reserved).coerceAtLeast(0))
            val actionY = if (narrow) 0 else (height - button) / 2
            previewGlyph.setBounds(0, (height - side) / 2, side, side)
            previewName.setBounds(start, top, (actionsX - start).coerceAtLeast(0), nameHeight)
            previewCode.setBounds(start, codeY, codeWidth, codeHeight)
            val copyY = codeY + (codeHeight - button) / 2
            copy.setBounds(start + codeWidth + copyGap, if (narrow) maxOf(button, copyY) else copyY, button, button)
            favorite.setBounds(actionsX, actionY, button, button)
            close.setBounds(width - button, actionY, button, button)
        }
    }

    init {
        isOpaque = false
        isVisible = false
        border = BorderFactory.createCompoundBorder(
            JBUI.Borders.customLine(UIUtil.getBoundsColor(), 1, 0, 0, 0), JBUI.Borders.empty(12),
        )
        add(header, BorderLayout.CENTER)
        add(JPanel(BorderLayout()).apply {
            isOpaque = false
            add(insert, BorderLayout.NORTH)
            add(alternatives, BorderLayout.CENTER)
        }, BorderLayout.SOUTH)
    }
}

internal enum class PreviewState { CHECKING, FAILED, EXISTING, NEW }
