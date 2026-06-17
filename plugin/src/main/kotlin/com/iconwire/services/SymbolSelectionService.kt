package com.iconwire.services

import com.iconwire.model.IconFilter
import com.iconwire.model.SymbolEntry
import com.intellij.openapi.components.Service
import com.intellij.openapi.project.Project

@Service(Service.Level.PROJECT)
class SymbolSelectionService {
    @Volatile
    var lastEntry: SymbolEntry? = null

    @Volatile
    var lastFilter: IconFilter = IconFilter()

    fun remember(entry: SymbolEntry?, filter: IconFilter) {
        lastEntry = entry
        lastFilter = filter
    }

    companion object {
        fun getInstance(project: Project): SymbolSelectionService =
            project.getService(SymbolSelectionService::class.java)
    }
}