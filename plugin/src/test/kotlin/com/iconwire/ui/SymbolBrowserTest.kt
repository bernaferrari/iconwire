package com.iconwire.ui

import com.iconwire.model.SymbolEntry
import com.iconwire.services.IconIndexService
import com.iconwire.toolwindow.symbols.BrowserView
import com.iconwire.toolwindow.symbols.CollectionTab
import com.iconwire.toolwindow.symbols.PreviewState
import com.iconwire.toolwindow.symbols.SymbolBrowserView
import com.iconwire.toolwindow.symbols.SymbolFilterBar
import com.iconwire.toolwindow.symbols.SymbolPreviewPanel
import com.intellij.util.ui.JBUI
import java.awt.Component
import java.awt.Container
import java.awt.Graphics
import java.awt.image.BufferedImage
import javax.swing.Icon
import javax.swing.SwingUtilities
import javax.swing.UIManager
import org.junit.jupiter.api.AfterAll
import org.junit.jupiter.api.Assertions.*
import org.junit.jupiter.api.BeforeAll
import org.junit.jupiter.api.Test

class SymbolBrowserTest {
    companion object {
        // The standalone Swing test process does not install the IDE's look and feel.
        private var originalUI: Any? = null

        @BeforeAll @JvmStatic
        fun installOptionButtonUI() {
            originalUI = UIManager.put("OptionButtonUI", "com.intellij.ui.components.BasicOptionButtonUI")
        }

        @AfterAll @JvmStatic
        fun restoreOptionButtonUI() {
            UIManager.put("OptionButtonUI", originalUI)
        }
    }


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
            assertEquals(BrowserView.GRID, filters.view)
            assertEquals(BrowserView.GRID, browser.catalog.view)
            val layouts = mutableListOf<BrowserView>()
            filters.onView = {
                layouts.add(it)
                browser.catalog.view = it
            }
            filters.chooseView(BrowserView.LIST)
            filters.chooseView(BrowserView.LIST)
            assertEquals(BrowserView.LIST, browser.catalog.view)
            filters.chooseView(BrowserView.GRID)
            assertEquals(listOf(BrowserView.LIST, BrowserView.GRID), layouts)
            browser.lock(true)
            assertFalse(filters.layoutButton.isEnabled)
            browser.lock(false)
            assertTrue(filters.layoutButton.isEnabled)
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
            assertEquals("Popular", browser.heading.text)
            browser.preview.isVisible = true
            browser.search.textEditor.text = "arrow"
            browser.showCount(91)
            assertEquals("91 results", browser.heading.text)
            browser.showCount(1)
            assertEquals("1 result", browser.heading.text)
            browser.showCount(0)
            assertFalse(browser.heading.isVisible)
            browser.showCount(91)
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
                assertTrue(filters.layoutButton.x + filters.layoutButton.width <= filters.width)
                assertTrue(filters.sizeButton.x + filters.sizeButton.width <= filters.layoutButton.x)
                assertTrue(filters.fill.x + filters.fill.width <= filters.sizeButton.x)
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
    fun namedTilesCenterTheIconAndWrappedLabelTogether() {
        SwingUtilities.invokeAndWait {
            var iconTop = -1
            val grid = SymbolGridPanel { _, size ->
                object : Icon {
                    override fun getIconWidth() = JBUI.scale(size)
                    override fun getIconHeight() = iconWidth
                    override fun paintIcon(c: Component, g: Graphics, x: Int, y: Int) { iconTop = y }
                }
            }.grid
            for ((name, lines) in listOf("home" to 1, "calendar_calendar" to 2)) {
                val tile = grid.cellRenderer.getListCellRendererComponent(grid, SymbolEntry(name), 0, true, false)
                val metrics = tile.getFontMetrics(tile.font)
                val width = metrics.stringWidth("Calendar") + JBUI.scale(16)
                tile.setSize(width, grid.fixedCellHeight)
                val g = BufferedImage(width, tile.height, BufferedImage.TYPE_INT_RGB).createGraphics()
                try { tile.paint(g) } finally { g.dispose() }
                val bottom = tile.height - iconTop - JBUI.scale(26) - JBUI.scale(5) - lines * metrics.height
                assertTrue(kotlin.math.abs(iconTop - bottom) <= 1, "$name: top=$iconTop bottom=$bottom")
            }
        }
    }

    @Test
    fun previewActionsFollowTheResolvedSymbolAndEditor() {
        SwingUtilities.invokeAndWait {
            val panel = SymbolPreviewPanel()
            panel.showActions(PreviewState.CHECKING, true, null)
            assertFalse(panel.insert.isEnabled)
            assertFalse(panel.copy.isVisible)
            assertEquals("Checking…", panel.insert.text)
            panel.showActions(PreviewState.FAILED, true, null)
            assertFalse(panel.insert.isVisible)
            assertFalse(panel.insert.isEnabled)
            panel.showActions(PreviewState.NEW, true, "Open a Kotlin file to insert.")
            assertFalse(panel.insert.isVisible)
            assertTrue(panel.copy.isEnabled)
            panel.showActions(PreviewState.NEW, true, null)
            assertTrue(panel.insert.isEnabled)
            assertEquals("Add & insert", panel.insert.text)
            panel.showActions(PreviewState.EXISTING, false, null)
            assertFalse(panel.insert.isEnabled)
            panel.showActions(PreviewState.EXISTING, true, null)
            assertTrue(panel.insert.isEnabled)
            assertEquals("Insert icon", panel.insert.text)
        }
    }

    @Test
    fun narrowToolWindowKeepsSelectionAndActionsVisible() {
        SwingUtilities.invokeAndWait {
            val gridPanel = SymbolGridPanel { _, _ -> null }
            val filter = SymbolFilterBar("Outlined", 24, false)
            val preview = SymbolPreviewPanel()
            preview.previewName.text = "Arrow Forward With A Very Long Name"
            preview.previewCode.text = "OutlinedArrowForwardWithAVeryLongName"
            preview.showActions(PreviewState.NEW, true, null)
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
                assertEquals(preview.favorite.y, preview.close.y)
                assertEquals(JBUI.scale(3), preview.previewCode.y - preview.previewName.bounds.maxY.toInt())
                assertEquals(JBUI.scale(3), preview.copy.x - preview.previewCode.bounds.maxX.toInt())
                assertTrue(preview.copy.bounds.maxX <= preview.copy.parent.width)
                assertFalse(preview.copy.bounds.intersects(preview.close.bounds))
                assertFalse(preview.copy.bounds.intersects(preview.favorite.bounds))
                assertTrue(preview.insert.height >= JBUI.scale(38))
                if (width >= 328) assertEquals(preview.close.parent.height / 2, preview.close.y + preview.close.height / 2)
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
