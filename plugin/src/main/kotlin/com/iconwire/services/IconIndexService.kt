package com.iconwire.services

import com.google.gson.Gson
import com.google.gson.annotations.SerializedName
import com.iconwire.model.SymbolEntry
import com.iconwire.model.SymbolIndex
import com.iconwire.util.CacheFiles
import com.iconwire.util.IconSearch
import com.intellij.openapi.application.ApplicationManager
import com.intellij.openapi.components.Service
import com.intellij.openapi.diagnostic.Logger
import java.io.File

@Service
class IconIndexService {
    private val log = Logger.getInstance(IconIndexService::class.java)
    private val gson = Gson()
    @Volatile
    private var cachedIndex: SymbolIndex? = null

    companion object {
        fun ordered(entries: List<SymbolEntry>, saved: List<String>): List<SymbolEntry> {
            val byName = entries.associateBy { it.name }
            val first = (saved + ProjectConfig.popularIcons()).toSet()
            return first.mapNotNull(byName::get) + entries.filterNot { it.name in first }
        }

        fun getInstance(): IconIndexService =
            ApplicationManager.getApplication().getService(IconIndexService::class.java)

        /** Parse a Material Symbols `.codepoints` file: `name hex` per line, sorted by name. */
        fun parseCodepoints(lines: List<String>): List<SymbolEntry> = lines
            .mapNotNull { line ->
                val trimmed = line.trim()
                if (trimmed.isEmpty() || trimmed.startsWith("#")) return@mapNotNull null
                val parts = trimmed.split(Regex("\\s+"), limit = 2)
                if (parts.size != 2) return@mapNotNull null
                SymbolEntry(name = parts[0], codepoint = parts[1].lowercase())
            }
            .sortedBy { it.name }
    }

    fun getIndex(): SymbolIndex {
        cachedIndex?.let { return it }
        val cacheFile = indexCachePath()
        if (cacheFile.exists()) {
            try {
                val index = gson.fromJson(cacheFile.readText(), SymbolIndexDto::class.java).toModel()
                if (index.icons.any { it.codepoint.isNotBlank() }) {
                    cachedIndex = index
                    return index
                }
            } catch (e: Exception) {
                log.warn("Failed to read cached index", e)
            }
        }
        return parseCodepointsFile(SymbolFontService.getInstance().ensureCodepoints()).also {
            if (it.icons.isNotEmpty()) cachedIndex = it
        }
    }

    fun totalIconCount(): Int = getIndex().icons.size

    fun refreshIndex(): SymbolIndex {
        val fontService = SymbolFontService.getInstance()
        fontService.ensureAllAssets(refresh = true)
        val index = parseCodepointsFile(fontService.ensureCodepoints())
        val cacheFile = indexCachePath()
        CacheFiles.writeAtomically(cacheFile, gson.toJson(SymbolIndexDto.fromModel(index)).toByteArray())
        cachedIndex = index
        return index
    }

    fun search(query: String): List<SymbolEntry> {
        val all = getIndex().icons
        return if (query.isBlank()) all else IconSearch.rankAll(all, query.trim()) { it.name }
    }

    private fun parseCodepointsFile(file: File): SymbolIndex {
        if (!file.exists()) return SymbolIndex(icons = emptyList())
        val icons = parseCodepoints(file.readLines())
        return SymbolIndex(
            version = 2,
            updatedAt = System.currentTimeMillis().toString(),
            icons = icons,
        )
    }

    private fun indexCachePath(): File {
        return File(SymbolFontService.getInstance().cacheDir().parentFile, "symbols-index.json")
    }

    private data class SymbolIndexDto(
        val version: Int,
        @SerializedName("updated_at") val updatedAt: String,
        val icons: List<SymbolEntryDto>,
    ) {
        fun toModel() = SymbolIndex(version, updatedAt, icons.map { it.toModel() })

        companion object {
            fun fromModel(index: SymbolIndex) = SymbolIndexDto(
                index.version,
                index.updatedAt,
                index.icons.map { SymbolEntryDto(it.name, it.codepoint, it.styles) },
            )
        }
    }

    private data class SymbolEntryDto(
        val name: String,
        val codepoint: String = "",
        val styles: List<String> = emptyList(),
    ) {
        fun toModel() = SymbolEntry(name, codepoint, styles.ifEmpty { listOf("outlined", "rounded", "sharp") })
    }
}
