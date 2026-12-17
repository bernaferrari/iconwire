package com.iconwire.toolwindow.symbols

import com.iconwire.model.SymbolEntry
import com.iconwire.services.IconIndexService
import com.iconwire.services.ProjectConfig
import com.iconwire.ui.SymbolGridPanel
import com.iconwire.ui.SymbolPalette
import com.intellij.ui.components.JBLabel
import com.intellij.ui.SearchTextField
import com.intellij.util.ui.UIUtil
import com.intellij.util.ui.JBUI
import java.awt.*
import javax.swing.*

internal enum class CollectionTab(val title: String, val empty: String) {
    ALL("All", "No matching symbols"),
    FAVORITES("Favorites", "Star a symbol to save it here"),
    RECENT("Recent", "Inserted symbols will appear here");

    fun filter(entries: List<SymbolEntry>, searching: Boolean, favorites: List<String>, recent: List<String>): List<SymbolEntry> {
        if (this == ALL) return if (searching) entries else IconIndexService.ordered(entries, emptyList())
        val names = if (this == FAVORITES) favorites else recent
        if (searching) {
            val allowed = names.toSet()
            return entries.filter { it.name in allowed }
        }
        val index = entries.associateBy { it.name }
        return names.mapNotNull(index::get)
    }
}

internal class SymbolBrowserView(val filters: SymbolFilterBar, val catalog: SymbolGridPanel) :
    JPanel(BorderLayout()) {
    val search = SearchTextField(false).apply {
        textEditor.emptyText.text = "Search symbols"
        textEditor.accessibleContext.accessibleName = "Search symbols"
    }
    val heading = JBLabel().apply {
        border = JBUI.Borders.empty(10, 14, 4, 12)
        isVisible = false
    }
    val preview = SymbolPreviewPanel()
    val status = JBLabel().apply {
        font = JBUI.Fonts.smallFont()
        foreground = SymbolPalette.secondary
        isVisible = false
        addPropertyChangeListener("text") { isVisible = !text.isNullOrBlank(); toolTipText = text }
    }
    var actionsEnabled = true
    var tab = CollectionTab.ALL
        private set
    var onTab: () -> Unit = {}

    fun selectCollection(item: CollectionTab) {
        if (!actionsEnabled || item == tab) return
        tab = item
        val hint = if (item == CollectionTab.ALL) "Search symbols" else "Search ${item.title.lowercase()}"
        search.textEditor.emptyText.text = hint
        search.textEditor.accessibleContext.accessibleName = hint
        onTab()
    }

    fun updateSection() {
        if (tab == CollectionTab.ALL && search.text.isBlank()) {
            val popular = catalog.grid.firstVisibleIndex < ProjectConfig.popularIcons().size
            heading.text = if (popular) "Popular" else "All symbols"
        }
    }

    fun showCount(n: Int) {
        val searching = search.text.isNotBlank()
        heading.isVisible = n > 0
        heading.text = when {
            searching -> if (n == 1) "1 result" else "%,d results".format(n)
            tab == CollectionTab.ALL -> "Popular"
            else -> tab.title
        }
        heading.font = search.textEditor.font.deriveFont(if (searching) Font.PLAIN else Font.BOLD)
        heading.foreground = if (searching) SymbolPalette.secondary else search.textEditor.foreground
        if (!searching && tab == CollectionTab.ALL) {
            search.textEditor.emptyText.text = if (n > 0) "Search %,d symbols".format(n) else "Search symbols"
        }
        search.textEditor.toolTipText = "${tab.title} · %,d symbols".format(n)
    }

    fun lock(value: Boolean) {
        search.textEditor.isEnabled = !value
        filters.styleButton.isEnabled = !value
        filters.sizeButton.isEnabled = !value
        filters.fill.isEnabled = !value
        filters.layoutButton.isEnabled = !value
    }

    init {
        isOpaque = false
        add(JPanel(BorderLayout()).apply {
            isOpaque = false
            border = BorderFactory.createCompoundBorder(
                JBUI.Borders.customLine(UIUtil.getBoundsColor(), 0, 0, 1, 0),
                JBUI.Borders.empty(8, 10, 0, 10),
            )
            add(search, BorderLayout.NORTH)
            add(filters, BorderLayout.SOUTH)
        }, BorderLayout.NORTH)
        catalog.border = JBUI.Borders.empty(0, 8, 0, 8)
        add(JPanel(BorderLayout()).apply {
            isOpaque = false
            add(heading, BorderLayout.NORTH)
            add(catalog, BorderLayout.CENTER)
        }, BorderLayout.CENTER)
        add(JPanel(BorderLayout()).apply {
            isOpaque = false
            status.border = JBUI.Borders.empty(6, 12)
            add(status, BorderLayout.NORTH)
            add(preview, BorderLayout.CENTER)
        }, BorderLayout.SOUTH)
    }
}
