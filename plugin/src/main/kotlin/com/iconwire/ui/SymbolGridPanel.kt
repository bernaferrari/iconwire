package com.iconwire.ui

import com.iconwire.model.SymbolEntry
import com.iconwire.toolwindow.symbols.BrowserView
import com.intellij.util.ui.UIUtil
import com.intellij.ui.components.JBList
import com.intellij.ui.components.JBPanel
import com.intellij.ui.components.JBScrollPane
import com.intellij.util.ui.JBUI
import java.awt.*
import java.awt.event.MouseAdapter
import java.awt.event.MouseEvent
import java.awt.font.TextAttribute
import java.text.AttributedString
import javax.swing.*

internal fun cellWidth(width: Int, minimum: Int): Int =
    (width / (width / minimum).coerceAtLeast(1)).coerceAtLeast(1)

internal fun labelLines(name: String, fits: (String) -> Boolean): List<String> {
    fun clip(text: String): String {
        if (fits(text)) return text
        var end = text.length
        while (end > 0 && !fits(text.take(end) + "…")) end--
        return text.take(end) + "…"
    }
    if (fits(name)) return listOf(name)
    val split = name.indices.lastOrNull { name[it] == ' ' && fits(name.take(it)) }
        ?: name.indexOf(' ').takeIf { it > 0 } ?: return listOf(clip(name))
    return listOf(clip(name.take(split)), clip(name.drop(split + 1)))
}

/** A single virtualized selection model for all three presentations. */
class SymbolGridPanel(private val glyph: (SymbolEntry, Int) -> Icon?) :
    JBPanel<SymbolGridPanel>(BorderLayout()) {
    val grid = JBList<SymbolEntry>()
    private val scroll = JBScrollPane(grid)
    private var hover = -1
    private var query = ""
    var onViewportChanged: () -> Unit = {}
    var onInsert: () -> Unit = {}
    var view = BrowserView.COMPACT
        set(value) {
            field = value
            updateDimensions()
            revealSelection()
            grid.repaint()
        }

    init {
        isOpaque = false
        grid.isOpaque = false
        scroll.isOpaque = false
        scroll.viewport.isOpaque = false
        grid.border = JBUI.Borders.empty()
        grid.visibleRowCount = -1
        grid.selectionMode = ListSelectionModel.SINGLE_SELECTION
        grid.accessibleContext.accessibleName = "Material Symbols"
        grid.cellRenderer = Tile()
        val mouse = object : MouseAdapter() {
            private fun index(e: MouseEvent): Int {
                val i = grid.locationToIndex(e.point)
                return if (i >= 0 && grid.getCellBounds(i, i)?.contains(e.point) == true) i else -1
            }
            override fun mouseMoved(e: MouseEvent) {
                val next = index(e)
                if (hover != next) { hover = next; grid.repaint() }
            }
            override fun mouseExited(e: MouseEvent) { hover = -1; grid.repaint() }
            override fun mouseClicked(e: MouseEvent) {
                if (grid.isEnabled && e.clickCount == 2 && SwingUtilities.isLeftMouseButton(e) &&
                    index(e) >= 0 && index(e) == grid.selectedIndex) onInsert()
            }
        }
        grid.addMouseListener(mouse)
        grid.addMouseMotionListener(mouse)
        scroll.border = JBUI.Borders.empty()
        scroll.horizontalScrollBarPolicy = ScrollPaneConstants.HORIZONTAL_SCROLLBAR_NEVER
        scroll.viewport.addChangeListener {
            updateDimensions()
            onViewportChanged()
        }
        updateDimensions()
        add(scroll, BorderLayout.CENTER)
    }

    private fun updateDimensions() {
        val width = (scroll.viewport.extentSize.width - grid.insets.left - grid.insets.right)
            .takeIf { it > 0 } ?: JBUI.scale(320)
        val list = view == BrowserView.LIST
        val minimum = JBUI.scale(if (view == BrowserView.COMPACT) 58 else 74)
        grid.layoutOrientation = if (list) JList.VERTICAL else JList.HORIZONTAL_WRAP
        grid.fixedCellWidth = if (list) width else cellWidth(width, minimum)
        grid.fixedCellHeight = when (view) {
            BrowserView.GRID -> JBUI.scale(42) + 2 * grid.getFontMetrics(JBUI.Fonts.smallFont()).height
            BrowserView.COMPACT -> grid.fixedCellWidth.coerceAtMost(JBUI.scale(68))
            BrowserView.LIST -> JBUI.scale(36)
        }
    }

    fun setEntries(entries: List<SymbolEntry>, query: String, selected: SymbolEntry?) {
        this.query = query.trim().replace('_', ' ')
        hover = -1
        grid.setListData(entries.toTypedArray())
        grid.selectedIndex = entries.indexOf(selected)
        revealSelection()
    }

    private fun revealSelection() {
        if (grid.selectedIndex < 0 || scroll.viewport.extentSize.width == 0) {
            scroll.viewport.viewPosition = Point()
        }
        SwingUtilities.invokeLater {
            if (grid.selectedIndex >= 0) grid.ensureIndexIsVisible(grid.selectedIndex)
        }
    }

    private inner class Tile : DefaultListCellRenderer() {
        private var active = false
        private var hovered = false
        private var focused = false

        override fun getListCellRendererComponent(
            list: JList<*>?, value: Any?, index: Int, selected: Boolean, focus: Boolean,
        ): Component {
            super.getListCellRendererComponent(list, value, index, selected, focus)
            if (value is SymbolEntry) {
                active = selected
                hovered = hover == index
                focused = focus
                text = value.name.replace('_', ' ').replaceFirstChar { it.uppercase() }
                toolTipText = if (view == BrowserView.COMPACT) text else "${value.name} · U+${value.codepoint.uppercase()}"
                getAccessibleContext().accessibleName = text
                icon = glyph(value, when (view) {
                    BrowserView.COMPACT -> 28
                    BrowserView.GRID -> 24
                    BrowserView.LIST -> 20
                })
                font = if (view == BrowserView.LIST) grid.font else JBUI.Fonts.smallFont()
                foreground = if (active) UIUtil.getListSelectionForeground(grid.hasFocus()) else grid.foreground
                isOpaque = false
                border = null
            }
            return this
        }

        override fun paintComponent(graphics: Graphics) {
            val g = graphics.create() as Graphics2D
            try {
                g.setRenderingHint(RenderingHints.KEY_ANTIALIASING, RenderingHints.VALUE_ANTIALIAS_ON)
                if (active || hovered || focused) {
                    val inset = JBUI.scale(if (view == BrowserView.COMPACT) 5 else 2)
                    val radius = JBUI.scale(if (view == BrowserView.COMPACT) 16 else 10)
                    val rect = java.awt.geom.RoundRectangle2D.Float(inset.toFloat(), inset.toFloat(),
                        (width - 2 * inset).toFloat(), (height - 2 * inset).toFloat(), radius.toFloat(), radius.toFloat())
                    g.color = if (active) UIUtil.getListSelectionBackground(grid.hasFocus()) else JBUI.CurrentTheme.ActionButton.hoverBackground()
                    g.fill(rect)
                    if (focused && !active) { g.color = grid.selectionBackground; g.draw(rect) }
                }
                val list = view == BrowserView.LIST
                val names = view == BrowserView.GRID
                icon?.let {
                    it.paintIcon(this, g, if (list) JBUI.scale(9) else (width - it.iconWidth) / 2,
                        if (names) JBUI.scale(9) else (height - it.iconHeight) / 2)
                }
                if (view == BrowserView.COMPACT) return
                g.font = font
                val metrics = g.fontMetrics
                val maxWidth = width - JBUI.scale(if (list) 48 else 8)
                val lines = if (list) {
                    listOf(SwingUtilities.layoutCompoundLabel(
                        this, metrics, text, null, CENTER, LEFT, CENTER, LEFT,
                        Rectangle(maxWidth.coerceAtLeast(1), height), Rectangle(), Rectangle(), 0,
                    ))
                } else labelLines(text) { metrics.stringWidth(it) <= maxWidth }
                val baseline = if (list) (height - metrics.height) / 2 else JBUI.scale(37)
                val match = if (query.isEmpty()) -1 else text.indexOf(query, ignoreCase = true)
                var offset = 0
                for ((row, line) in lines.withIndex()) {
                    val x = if (list) JBUI.scale(40) else (width - metrics.stringWidth(line)) / 2
                    val y = baseline + metrics.ascent + row * metrics.height
                    g.color = if (active || list) foreground else UIUtil.getContextHelpForeground()
                    val from = (match - offset).coerceAtLeast(0)
                    val to = (match + query.length - offset).coerceAtMost(line.length)
                    if (match >= 0 && from < to) {
                        val styled = AttributedString(line)
                        styled.addAttribute(TextAttribute.FONT, font)
                        styled.addAttribute(TextAttribute.FOREGROUND, foreground, from, to)
                        styled.addAttribute(TextAttribute.UNDERLINE, TextAttribute.UNDERLINE_ON, from, to)
                        g.drawString(styled.iterator, x, y)
                    } else g.drawString(line, x, y)
                    offset += line.length + 1
                }
            } finally {
                g.dispose()
            }
        }
    }
}
