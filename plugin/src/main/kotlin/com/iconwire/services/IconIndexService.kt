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
        const val SEARCH_LIMIT = 200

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
                cachedIndex = index
                return index
            } catch (e: Exception) {
                log.warn("Failed to read cached index", e)
            }
        }
        return parseCodepointsFile(SymbolFontService.getInstance().ensureCodepoints())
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

    fun browseInitial(): List<SymbolEntry> {
        val all = getIndex().icons
        if (all.isEmpty()) return fallbackIcons()
        val popular = ProjectConfig.popularIcons()
        val popularSet = popular.toSet()
        val curated = all.filter { it.name in popularSet }
        if (curated.isNotEmpty()) return curated
        return all.take(48)
    }

    fun search(query: String, limit: Int = SEARCH_LIMIT): List<SymbolEntry> {
        val q = query.trim().lowercase()
        val all = getIndex().icons
        if (q.isEmpty()) return browseInitial()
        return IconSearch.rankAll(all, q) { it.name }.take(limit)
    }

    private fun parseCodepointsFile(file: File): SymbolIndex {
        if (!file.exists()) return SymbolIndex(icons = fallbackIcons())
        val icons = parseCodepoints(file.readLines())
        return SymbolIndex(
            version = 2,
            updatedAt = System.currentTimeMillis().toString(),
            icons = icons,
        )
    }

    private fun fallbackIcons(): List<SymbolEntry> = listOf(
        "home", "favorite", "search", "settings", "person", "menu",
        "close", "arrow_back", "arrow_forward", "add", "delete", "edit",
    ).map { SymbolEntry(name = it) }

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
