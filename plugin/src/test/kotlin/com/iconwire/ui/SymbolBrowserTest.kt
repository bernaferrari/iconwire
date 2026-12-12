package com.iconwire.ui

import com.iconwire.model.SymbolEntry
import com.iconwire.services.IconIndexService
import com.iconwire.toolwindow.symbols.BrowserView
import com.iconwire.toolwindow.symbols.CollectionTab
import com.iconwire.toolwindow.symbols.SymbolBrowserView
import com.iconwire.toolwindow.symbols.SymbolFilterBar
import com.iconwire.toolwindow.symbols.SymbolPreviewPanel
import org.junit.jupiter.api.Assertions.*
import org.junit.jupiter.api.Test
import java.awt.Container
import java.awt.image.BufferedImage
import javax.swing.SwingUtilities

class SymbolBrowserTest {
    @Test
    fun collectionsPreserveSearchRankAndNeverMoveTheCatalog() {
        val entries = listOf("abc", "home", "arrow_back", "arrow_forward").map { SymbolEntry(it) }
        val saved = listOf("arrow_forward", "missing", "arrow_back")
        val recent = listOf("abc", "home")
        fun names(tab: CollectionTab, searching: Boolean = false) =
            tab.filter(entries, searching, saved, recent).map { it.name }
        assertEquals("home", names(CollectionTab.ALL).first())
        assertEquals(listOf("arrow_forward", "arrow_back"), names(CollectionTab.FAVORITES))
        assertEquals(listOf("arrow_back", "arrow_forward"), names(CollectionTab.FAVORITES, true))
        assertEquals(recent, names(CollectionTab.RECENT))
    }

    @Test
    fun completeBrowserFitsAndSurvivesThemeUpdates() {
        SwingUtilities.invokeAndWait {
            val filters = SymbolFilterBar("Rounded", 24, false)
            val browser = SymbolBrowserView(filters, SymbolGridPanel { _, _ -> null })
            val styleUi = filters.styleButton.ui
            SwingUtilities.updateComponentTreeUI(browser)
            assertEquals(styleUi.javaClass, filters.styleButton.ui.javaClass)
            browser.selectCollection(CollectionTab.FAVORITES)
            assertEquals(CollectionTab.FAVORITES, browser.tab)
            browser.actionsEnabled = false
            browser.selectCollection(CollectionTab.RECENT)
            assertEquals(CollectionTab.FAVORITES, browser.tab)
            browser.actionsEnabled = true
            browser.selectCollection(CollectionTab.ALL)
            browser.showCount(4304)
            browser.preview.isVisible = true
            browser.search.textEditor.text = "arrow"
            var changes = 0
            filters.onVariant = { changes++ }
            filters.fill.doClick(0)
            assertTrue(filters.fill.isSelected)
            assertEquals(1, changes)
            fun layout(root: Container) {
                root.doLayout()
                root.components.filterIsInstance<Container>().forEach(::layout)
            }
            for (width in listOf(260, 344, 420)) {
                browser.setSize(width, 640)
                repeat(3) { layout(browser) }
                assertTrue(browser.catalog.height > 320)
                assertTrue(browser.preview.insert.width > 150)
                assertTrue(filters.sizeButton.width >= filters.sizeButton.preferredSize.width)
                assertTrue(filters.styleButton.width >= filters.styleButton.preferredSize.width)
                assertTrue(filters.fill.x + filters.fill.width <= filters.width)
            }
        }
    }

    @Test
    fun favoritesAndRecentPrecedePopularAndRemainder() {
        val icons = listOf("abc", "add", "home", "search", "star", "xyz").map { SymbolEntry(it) }
        val ordered = IconIndexService.ordered(icons, listOf("star", "xyz", "missing", "star"))
        assertEquals(listOf("star", "xyz", "home", "search", "add", "abc"), ordered.map { it.name })
    }

    @Test
    fun gridFillsAvailableWidth() {
        for (width in 180..900) {
            val size = cellWidth(width, 74)
            assertTrue(size >= 74)
            assertTrue(width % size < width / size)
        }
    }

    @Test
    fun wrapLabelsAtWordsAndClipLongNames() {
        assertEquals(listOf("Arrow", "forward"), labelLines("Arrow forward") { it.length <= 8 })
        assertEquals(listOf("Notific…", "active"), labelLines("Notifications active") { it.length <= 8 })
        assertEquals(listOf("Home"), labelLines("Home") { it.length <= 8 })
    }

    @Test
    fun narrowToolWindowKeepsSelectionAndActionsVisible() {
        SwingUtilities.invokeAndWait {
            val gridPanel = SymbolGridPanel { _, _ -> null }
            val filter = SymbolFilterBar("Outlined", 24, false)
            val preview = SymbolPreviewPanel()
            preview.previewCode.text = "OutlinedArrowForwardWithAVeryLongName"
            val entries = (1..4304).map { SymbolEntry("arrow_forward_$it") }
            gridPanel.setEntries(entries, "arrow", entries[2])
            fun layout(root: Container) {
                root.doLayout()
                root.components.filterIsInstance<Container>().forEach(::layout)
            }
            for (width in listOf(244, 328, 404)) {
                filter.setSize(width, 32)
                preview.setSize(width, preview.preferredSize.height)
                layout(filter)
                layout(preview)
                assertTrue(filter.styleButton.width > 0)
                assertTrue(preview.previewCode.width >=
                    preview.previewCode.getFontMetrics(preview.previewCode.font).stringWidth("OutlinedFavorite"))
                assertTrue(preview.close.width > 0)
                gridPanel.setSize(width, 440)
                for (mode in BrowserView.entries) {
                    gridPanel.view = mode
                    repeat(3) { layout(gridPanel) }
                    // BasicListUI computes wrapping columns during the first paint after a resize.
                    val image = BufferedImage(width, 440, BufferedImage.TYPE_INT_RGB)
                    val g = image.createGraphics()
                    try { gridPanel.paint(g) } finally { g.dispose() }
                    layout(gridPanel)
                    val grid = gridPanel.grid
                    assertEquals(entries[2], grid.selectedValue)
                    assertEquals(0, grid.firstVisibleIndex)
                    if (mode == BrowserView.GRID) {
                        val first = grid.getCellBounds(0, 0)
                        val info = "width=$width grid=${grid.size} first=$first"
                        assertEquals(first.y, grid.getCellBounds(2, 2).y, info)
                        if (width >= 328) assertEquals(first.y, grid.getCellBounds(3, 3).y, info)
                    }
                    assertTrue(grid.fixedCellWidth in 1..width)
                }
            }
        }
    }
}
