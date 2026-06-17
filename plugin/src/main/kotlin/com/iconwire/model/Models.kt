package com.iconwire.model

enum class IconStyle(val label: String, val folderName: String, val fontFile: String) {
    OUTLINED("Outlined", "materialsymbolsoutlined", "MaterialSymbolsOutlined[FILL,GRAD,opsz,wght].ttf"),
    ROUNDED("Rounded", "materialsymbolsrounded", "MaterialSymbolsRounded[FILL,GRAD,opsz,wght].ttf"),
    SHARP("Sharp", "materialsymbolssharp", "MaterialSymbolsSharp[FILL,GRAD,opsz,wght].ttf");

    val projectFontName: String
        get() = "material_symbols_${label.lowercase()}.ttf"

    companion object {
        fun fromLabel(label: String): IconStyle =
            entries.find { it.label.equals(label, ignoreCase = true) } ?: OUTLINED
    }
}

data class SymbolEntry(
    val name: String,
    val codepoint: String = "",
    val styles: List<String> = listOf("outlined", "rounded", "sharp"),
)

data class SymbolIndex(
    val version: Int = 2,
    val updatedAt: String = "",
    val icons: List<SymbolEntry> = emptyList(),
)

data class IconFilter(
    val query: String = "",
    val style: IconStyle = IconStyle.OUTLINED,
    val filled: Boolean = false,
    val size: Int = 24,
)