package com.iconwire.toolwindow.symbols

import com.iconwire.model.IconStyle
import com.iconwire.ui.SymbolPalette
import com.intellij.openapi.util.IconLoader
import com.intellij.ui.JBColor
import com.intellij.ui.components.ActionLink
import com.intellij.ui.components.DropDownLink
import com.intellij.ui.scale.JBUIScale
import com.intellij.util.ui.JBUI
import java.awt.BasicStroke
import java.awt.Dimension
import java.awt.Graphics
import java.awt.Graphics2D
import java.awt.RenderingHints
import javax.swing.Box
import javax.swing.BoxLayout
import javax.swing.ButtonGroup
import javax.swing.JPanel
import javax.swing.JPopupMenu
import javax.swing.JRadioButtonMenuItem
import javax.swing.JToggleButton

enum class BrowserView(val label: String) {
    GRID("Grid with Names"), COMPACT("Icons Only"), LIST("List")
}

/** Follow the current IDE look and feel, including its popup selection and keyboard handling. */
class SymbolFilterBar(defaultStyle: String, defaultSize: Int, preferFilled: Boolean) : JPanel() {
    var onVariant: () -> Unit = {}
    var onView: (BrowserView) -> Unit = {}
    var onRefresh: () -> Unit = {}
    var view = BrowserView.GRID
        set(value) {
            field = value
            layoutButton.toolTipText = "Symbol layout: ${value.label}"
        }

    fun chooseView(mode: BrowserView) {
        if (view == mode) return
        view = mode
        onView(mode)
    }

    val layoutButton = ActionLink("").apply {
        icon = IconLoader.getIcon("/icons/symbolLayout.svg", SymbolFilterBar::class.java)
        toolTipText = "Symbol layout: ${view.label}"
        accessibleContext.accessibleName = "Symbol layout"
        preferredSize = JBUI.size(26, 26)
        addActionListener {
            val group = ButtonGroup()
            val popup = JPopupMenu()
            BrowserView.entries.forEach { mode ->
                val item = JRadioButtonMenuItem(mode.label, mode == view)
                item.addActionListener { chooseView(mode) }
                group.add(item)
                popup.add(item)
            }
            popup.show(this, width - popup.preferredSize.width, height)
        }
    }
    var style = IconStyle.fromLabel(defaultStyle)
        private set
    var sizeDp = defaultSize.coerceIn(20, 48)
        private set

    val styleButton = DropDownLink(style.label, IconStyle.entries.map { it.label }) { value ->
        style = IconStyle.fromLabel(value)
        onVariant()
    }.apply {
        toolTipText = "Symbol style"
        foreground = JBColor.foreground()
    }
    val fill: JToggleButton = FillToggle(preferFilled).apply {
        isOpaque = false
        toolTipText = "Use the filled variant"
        addActionListener { onVariant() }
    }
    val sizeButton = DropDownLink(
        "$sizeDp dp", ((20..48 step 4).toList() + sizeDp).distinct().sorted().map { "$it dp" },
    ) { value ->
        sizeDp = value.substringBefore(' ').toInt()
        onVariant()
    }.apply {
        toolTipText = "Optical size"
        foreground = JBColor.foreground()
    }
    init {
        isOpaque = false
        layout = BoxLayout(this, BoxLayout.X_AXIS)
        border = JBUI.Borders.empty(5, 2, 7, 2)
        add(styleButton)
        add(Box.createHorizontalStrut(JBUI.scale(8)))
        add(fill)
        add(Box.createHorizontalStrut(JBUI.scale(8)))
        add(sizeButton)
        add(Box.createHorizontalGlue())
        add(layoutButton)
    }
}

/** Retain Swing's toggle semantics and key bindings, with a compact fill sample. */
private class FillToggle(selected: Boolean) : JToggleButton("Fill", selected) {
    init {
        isOpaque = false
        isBorderPainted = false
        isContentAreaFilled = false
        isRolloverEnabled = true
    }

    override fun getPreferredSize() = Dimension(getFontMetrics(font).stringWidth(text) + JBUI.scale(31), JBUI.scale(26))
    override fun getMaximumSize() = preferredSize
    override fun getMinimumSize() = preferredSize

    override fun paintComponent(graphics: Graphics) {
        val g = graphics.create() as Graphics2D
        try {
            g.setRenderingHint(RenderingHints.KEY_ANTIALIASING, RenderingHints.VALUE_ANTIALIAS_ON)
            val arc = JBUI.scale(10)
            if (isSelected || model.isRollover || model.isPressed) {
                g.color = if (isSelected) SymbolPalette.selection else JBUI.CurrentTheme.ActionButton.hoverBackground()
                g.fillRoundRect(0, 0, width, height, arc, arc)
            }
            g.color = when {
                !isEnabled -> JBColor.GRAY
                isSelected || hasFocus() -> SymbolPalette.accent
                else -> JBColor.foreground()
            }
            if (hasFocus()) g.drawRoundRect(0, 0, width - 1, height - 1, arc, arc)
            val size = JBUI.scale(11)
            val y = (height - size) / 2
            g.stroke = BasicStroke(JBUIScale.scale(1.4f))
            if (isSelected) g.fillOval(JBUI.scale(7), y, size, size)
            else g.drawOval(JBUI.scale(7), y, size, size)
            g.font = font
            g.drawString(text, JBUI.scale(23), (height - g.fontMetrics.height) / 2 + g.fontMetrics.ascent)
        } finally {
            g.dispose()
        }
    }
}
