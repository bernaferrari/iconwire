package com.iconwire.toolwindow.symbols

import com.iconwire.model.SymbolEntry
import com.iconwire.services.IconIndexService
import com.iconwire.ui.SymbolGridPanel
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
    val preview = SymbolPreviewPanel()
    val status = JBLabel().apply {
        font = JBUI.Fonts.smallFont()
        foreground = UIUtil.getContextHelpForeground()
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

    fun showCount(n: Int) {
        if (search.text.isBlank() && tab == CollectionTab.ALL) {
            search.textEditor.emptyText.text = if (n > 0) "Search %,d symbols".format(n) else "Search symbols"
        }
        search.textEditor.toolTipText = "${tab.title} · %,d symbols".format(n)
    }

    fun lock(value: Boolean) {
        search.textEditor.isEnabled = !value
        filters.styleButton.isEnabled = !value
        filters.sizeButton.isEnabled = !value
        filters.fill.isEnabled = !value
    }

    init {
        isOpaque = false
        add(JPanel(BorderLayout()).apply {
            isOpaque = false
            border = JBUI.Borders.empty(4, 8, 0, 8)
            add(search, BorderLayout.NORTH)
            add(filters, BorderLayout.SOUTH)
        }, BorderLayout.NORTH)
        catalog.border = JBUI.Borders.empty(0, 8, 0, 8)
        add(catalog, BorderLayout.CENTER)
        add(JPanel(BorderLayout()).apply {
            isOpaque = false
            status.border = JBUI.Borders.empty(6, 12)
            add(status, BorderLayout.NORTH)
            add(preview, BorderLayout.CENTER)
        }, BorderLayout.SOUTH)
    }
}
