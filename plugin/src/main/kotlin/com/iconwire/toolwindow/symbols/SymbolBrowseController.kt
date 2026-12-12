package com.iconwire.toolwindow.symbols

import com.iconwire.services.IconIndexService
import com.iconwire.services.SymbolFontService
import com.iconwire.model.SymbolEntry
import com.intellij.openapi.application.ApplicationManager

class SymbolBrowseController(
    private val indexService: IconIndexService = IconIndexService.getInstance(),
    private val fontService: SymbolFontService = SymbolFontService.getInstance(),
) {
    fun search(query: String, refresh: Boolean = false, complete: (List<SymbolEntry>, Int) -> Unit) {
        val app = ApplicationManager.getApplication()
        app.executeOnPooledThread {
            val (entries, total) = runCatching {
                if (refresh) indexService.refreshIndex()
                indexService.search(query) to indexService.totalIconCount()
            }.getOrElse { emptyList<SymbolEntry>() to 0 }
            app.invokeLater { complete(entries, total) }
        }
    }

    fun warmAssets(complete: () -> Unit) {
        val app = ApplicationManager.getApplication()
        app.executeOnPooledThread {
            try {
                fontService.ensureAllAssets()
            } finally {
                app.invokeLater { complete() }
            }
        }
    }
}
