package com.iconwire.model

data class ScanReport(
    val project: String = "",
    val deprecated_deps: List<DeprecatedDep> = emptyList(),
    val usages: List<IconUsage> = emptyList(),
    val warnings: List<String> = emptyList(),
    val unique_icons: List<String> = emptyList(),
)

data class DeprecatedDep(
    val file: String = "",
    val line: Int = 0,
    val coordinate: String = "",
)

data class IconUsage(
    val compose_name: String = "",
    val symbol_name: String = "",
    val style: String = "",
    val icon_style: String = "",
    val filled: Boolean = false,
    val auto_mirrored: Boolean = false,
    val file: String = "",
    val line: Int = 0,
    val column: Int = 0,
    val match_text: String = "",
    val suggested_drawable: String = "",
) {
    val displayStyle: String
        get() = when {
            filled -> "filled"
            icon_style.isNotBlank() -> icon_style
            else -> style
        }

    val occurrenceKey: String get() = match_text
}
