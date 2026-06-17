package com.iconwire.ui

import com.iconwire.model.IconFilter
import com.iconwire.model.SymbolEntry
import com.iconwire.services.SymbolFontService
import com.intellij.ui.components.JBPanel
import com.intellij.ui.components.JBScrollPane
import com.intellij.util.ui.JBUI
import com.intellij.util.ui.UIUtil
import com.intellij.util.ui.WrapLayout
import java.awt.BorderLayout
import java.awt.Color
import java.awt.Dimension
import java.awt.FlowLayout
import java.awt.Font
import java.awt.event.KeyAdapter
import java.awt.event.KeyEvent
import java.awt.event.MouseAdapter
import java.awt.event.MouseEvent
import javax.swing.JComponent
import javax.swing.JLabel
import javax.swing.JPanel
import javax.swing.SwingConstants

class SymbolGridPanel : JBPanel<SymbolGridPanel>(BorderLayout()) {
    private val fontService = SymbolFontService.getInstance()
    private val gridHost = JPanel(WrapLayout(FlowLayout.LEFT, JBUI.scale(4), JBUI.scale(4))).apply {
        isOpaque = false
    }
    private val scroll = JBScrollPane(gridHost).apply {
        border = JBUI.Borders.empty()
        horizontalScrollBarPolicy = JBScrollPane.HORIZONTAL_SCROLLBAR_NEVER
    }

    private var entries: List<SymbolEntry> = emptyList()
    private var filter: IconFilter = IconFilter()
    private var selectedIndex: Int = -1
    private var cells: List<SymbolGridCell> = emptyList()

    var onSelectionChanged: ((SymbolEntry?) -> Unit)? = null

    init {
        isOpaque = false
        add(scroll, BorderLayout.CENTER)
        isFocusable = true

        addKeyListener(object : KeyAdapter() {
            override fun keyPressed(e: KeyEvent) {
                when (e.keyCode) {
                    KeyEvent.VK_RIGHT, KeyEvent.VK_DOWN -> moveSelection(1)
                    KeyEvent.VK_LEFT, KeyEvent.VK_UP -> moveSelection(-1)
                    KeyEvent.VK_HOME -> selectIndex(0)
                    KeyEvent.VK_END -> selectIndex(entries.size - 1)
                }
            }
        })
    }

    fun setEntries(entries: List<SymbolEntry>, filter: IconFilter) {
        this.entries = entries
        this.filter = filter
        rebuildCells()
        if (entries.isNotEmpty() && selectedIndex < 0) {
            selectIndex(0, notify = true)
        } else if (selectedIndex >= entries.size) {
            selectIndex(entries.size - 1, notify = true)
        } else {
            updateSelectionHighlight()
        }
    }

    fun selectedEntry(): SymbolEntry? = entries.getOrNull(selectedIndex)

    fun repaintGlyphs() {
        cells.forEach { it.refreshGlyph(filter) }
    }

    private fun rebuildCells() {
        gridHost.removeAll()
        cells = entries.mapIndexed { index, entry ->
            SymbolGridCell(entry, filter, fontService).apply {
                addMouseListener(object : MouseAdapter() {
                    override fun mouseClicked(e: MouseEvent) {
                        selectIndex(index, notify = true)
                        requestFocusInWindow()
                    }
                })
                gridHost.add(this)
            }
        }
        gridHost.revalidate()
        gridHost.repaint()
    }

    private fun moveSelection(delta: Int) {
        if (entries.isEmpty()) return
        val next = (selectedIndex + delta).coerceIn(0, entries.size - 1)
        selectIndex(next, notify = true)
    }

    private fun selectIndex(index: Int, notify: Boolean = false) {
        if (index < 0 || index >= entries.size) return
        selectedIndex = index
        updateSelectionHighlight()
        cells.getOrNull(index)?.let { scrollRectToVisible(it.bounds) }
        if (notify) onSelectionChanged?.invoke(entries[index])
    }

    private fun updateSelectionHighlight() {
        cells.forEachIndexed { index, cell -> cell.isSelected = index == selectedIndex }
    }
}

private class SymbolGridCell(
    private val entry: SymbolEntry,
    private var filter: IconFilter,
    private val fontService: SymbolFontService,
) : JBPanel<SymbolGridCell>(BorderLayout()) {
    private val glyphLabel = JLabel("", SwingConstants.CENTER)
    private val nameLabel = JLabel("", SwingConstants.CENTER)

    var isSelected: Boolean = false
        set(value) {
            field = value
            updateBorder()
        }

    init {
        isOpaque = true
        background = UIUtil.getPanelBackground()
        border = JBUI.Borders.empty(6)
        preferredSize = Dimension(JBUI.scale(76), JBUI.scale(76))

        glyphLabel.isOpaque = false
        nameLabel.font = nameLabel.font.deriveFont(Font.PLAIN, 10f)
        nameLabel.foreground = UIUtil.getLabelDisabledForeground()

        add(glyphLabel, BorderLayout.CENTER)
        add(nameLabel, BorderLayout.SOUTH)

        refreshGlyph(filter)
        updateBorder()
    }

    fun refreshGlyph(filter: IconFilter) {
        this.filter = filter
        val glyph = fontService.glyph(entry.codepoint)
        val font = fontService.deriveFontForPaint(filter.style, 26f, filter.filled)
        glyphLabel.text = glyph ?: "?"
        glyphLabel.font = font ?: glyphLabel.font.deriveFont(20f)
        nameLabel.text = entry.name.replace('_', ' ').take(12).let {
            if (entry.name.length > 12) "$it…" else it
        }
    }

    private fun updateBorder() {
        border = if (isSelected) {
            JBUI.Borders.compound(
                JBUI.Borders.customLine(UIUtil.getFocusedBorderColor(), 2),
                JBUI.Borders.empty(4),
            )
        } else {
            JBUI.Borders.compound(
                JBUI.Borders.customLine(UIUtil.getBoundsColor(), 1),
                JBUI.Borders.empty(5),
            )
        }
        background = if (isSelected) UIUtil.getListSelectionBackground(true) else UIUtil.getPanelBackground()
    }
}