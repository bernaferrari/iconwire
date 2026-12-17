package com.iconwire.toolwindow.symbols

import com.iconwire.model.IconFilter
import com.iconwire.model.SymbolEntry
import com.iconwire.services.CliService
import com.iconwire.ui.SymbolOutline
import com.intellij.openapi.application.ApplicationManager
import com.intellij.openapi.project.Project
import java.awt.event.HierarchyEvent
import java.awt.geom.Path2D
import javax.swing.JList
import javax.swing.Timer

/** Coalesce scrolling and discard late outlines when the variant changes. */
internal class GlyphLoader(
    private val project: Project,
    private val cliService: CliService,
    private val currentFilter: () -> IconFilter,
) {
    private lateinit var grid: JList<SymbolEntry>
    private val outlines = mutableMapOf<String, Path2D>()
    private var glyphRevision = 0
    private val glyphTimer = Timer(45) { loadGlyphs() }.apply { isRepeats = false }
    private val requested = mutableSetOf<String>()
    private var glyphLoading = false
    private var glyphFailed = false
    private val hex = Regex("[0-9A-Fa-f]{1,6}")
    var onLoaded: () -> Unit = {}
    var onError: () -> Unit = {}

    fun attach(list: JList<SymbolEntry>) {
        grid = list
        // A restored tool window can finish loading its catalog before the IDE shows it.
        grid.addHierarchyListener { event ->
            if (event.changeFlags and HierarchyEvent.SHOWING_CHANGED.toLong() != 0L && grid.isShowing) schedule()
        }
    }

    fun schedule() = glyphTimer.restart()

    fun invalidate() {
        glyphRevision++
        outlines.clear()
        requested.clear()
        glyphFailed = false
        glyphLoading = false
        grid.repaint()
        schedule()
    }

    fun glyph(entry: SymbolEntry, size: Int) = outlines[entry.codepoint]?.let { SymbolOutline(it, size) }

    private fun loadGlyphs() {
        if (glyphLoading || glyphFailed || project.isDisposed || grid.model.size == 0 || !grid.isShowing) return
        val first = grid.firstVisibleIndex.coerceAtLeast(0)
        val last = maxOf(first + 48, grid.lastVisibleIndex + 24).coerceAtMost(grid.model.size - 1)
        val codes = (listOfNotNull(grid.selectedValue) + (first..last).map { grid.model.getElementAt(it) })
            .map { it.codepoint }.distinct().filter { it !in requested && hex.matches(it) }.take(120)
        if (codes.isEmpty()) return
        requested.addAll(codes)
        glyphLoading = true
        val revision = glyphRevision
        val filter = currentFilter()
        val args = mutableListOf("glyphs", "--style", filter.style.label.lowercase(), "--size", filter.size.toString())
        if (filter.filled) args.add("--filled")
        args.addAll(codes)
        cliService.runAsync(*args.toTypedArray()).thenApplyAsync { result ->
            runCatching {
                check(result.success)
                com.google.gson.JsonParser.parseString(result.stdout).asJsonObject.entrySet()
                    .associate { it.key to SymbolOutline.parse(it.value.asString) }
            }.getOrDefault(emptyMap())
        }.thenAccept { paths ->
            ApplicationManager.getApplication().invokeLater {
                if (project.isDisposed || revision != glyphRevision) return@invokeLater
                glyphLoading = false
                outlines.putAll(paths)
                grid.repaint()
                if (paths.isEmpty()) {
                    glyphFailed = true
                    onError()
                } else {
                    onLoaded()
                    schedule()
                }
            }
        }
    }
}
