package com.iconwire.toolwindow.symbols

import com.iconwire.model.IconFilter
import com.iconwire.model.SymbolEntry
import com.iconwire.services.IconIndexService
import com.iconwire.services.SymbolFontService
import com.intellij.openapi.application.ApplicationManager

class SymbolBrowseController(
    private val indexService: IconIndexService = IconIndexService.getInstance(),
    private val fontService: SymbolFontService = SymbolFontService.getInstance(),
) {
    data class BrowseResult(
        val entries: List<SymbolEntry>,
        val status: String,
    )

    fun warmAssets(onComplete: (BrowseResult) -> Unit) {
        ApplicationManager.getApplication().executeOnPooledThread {
            fontService.ensureAllAssets(refresh = false)
            val results = indexService.search("")
            val total = indexService.totalIconCount()
            val status = if (total > results.size) {
                "${results.size} popular icons — search ${formatCount(total)} total"
            } else {
                "${formatCount(total)} symbols loaded"
            }
            deliver(results, status, onComplete)
        }
    }

    fun search(filter: IconFilter, onComplete: (BrowseResult) -> Unit) {
        ApplicationManager.getApplication().executeOnPooledThread {
            val results = indexService.search(filter.query)
            val total = indexService.totalIconCount()
            val status = if (filter.query.isBlank()) {
                "${results.size} popular icons — search ${formatCount(total)} total"
            } else {
                "${formatCount(results.size)} of ${formatCount(total)} matches"
            }
            deliver(results, status, onComplete)
        }
    }

    fun refreshIndex(onComplete: (BrowseResult) -> Unit) {
        ApplicationManager.getApplication().executeOnPooledThread {
            val index = indexService.refreshIndex()
            val results = indexService.search("")
            deliver(
                results,
                "Refreshed ${formatCount(index.icons.size)} symbols",
                onComplete,
            )
        }
    }

    private fun deliver(
        entries: List<SymbolEntry>,
        status: String,
        onComplete: (BrowseResult) -> Unit,
    ) {
        ApplicationManager.getApplication().invokeLater {
            onComplete(BrowseResult(entries, status))
        }
    }

    private fun formatCount(count: Int): String = "%,d".format(count)
}