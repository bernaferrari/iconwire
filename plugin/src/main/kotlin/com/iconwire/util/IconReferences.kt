package com.iconwire.util

/** A Material Icons reference found in Kotlin source text. */
data class IconReference(
    val composeName: String,
    val style: String,
    val filled: Boolean,
    val autoMirrored: Boolean,
    val matchText: String,
)

/** Text-level Kotlin helpers used by the editor actions, kept free of PSI for testing. */
object IconReferences {
    // The word boundary keeps app-defined receivers such as `AppIcons.Filled.Home` out.
    private val ICONS_REGEX =
        Regex("""(?<![\w.])Icons\.(?:(AutoMirrored)\.)?(Default|Filled|Outlined|Rounded|Sharp|TwoTone)\.([A-Z][a-zA-Z0-9]*)""")
    private val FQN_REGEX =
        Regex("""androidx\.compose\.material\.icons\.(?:(automirrored)\.)?(filled|outlined|rounded|sharp|twotone)\.([A-Z][a-zA-Z0-9]*)""")
    private val PACKAGE_REGEX = Regex("""^package\s+([\w.]+)""", RegexOption.MULTILINE)

    fun parse(text: String): IconReference? {
        ICONS_REGEX.find(text)?.let { match ->
            val style = match.groupValues[2]
            return IconReference(
                composeName = match.groupValues[3],
                style = style,
                filled = style == "Filled",
                autoMirrored = match.groupValues[1].isNotEmpty(),
                matchText = match.value,
            )
        }
        FQN_REGEX.find(text)?.let { match ->
            val style = when (match.groupValues[2]) {
                "filled" -> "Filled"
                "outlined" -> "Outlined"
                "rounded" -> "Rounded"
                "sharp" -> "Sharp"
                "twotone" -> "TwoTone"
                else -> "Default"
            }
            return IconReference(
                composeName = match.groupValues[3],
                style = style,
                filled = style == "Filled",
                autoMirrored = match.groupValues[1].isNotEmpty(),
                matchText = match.value,
            )
        }
        return null
    }

    fun packageOf(text: String): String? = PACKAGE_REGEX.find(text)?.groupValues?.get(1)

    /**
     * Where to insert `import [fqName]` in [text], or null when it is already imported.
     * Only an exact, unaliased import counts: `import a.Home` is not satisfied by
     * `import a.HomeWork` or by `import a.Home as H`.
     */
    fun importInsertion(text: String, fqName: String): Pair<Int, String>? {
        val existing = Regex("""^[ \t]*import[ \t]+${Regex.escape(fqName)}[ \t]*;?[ \t]*\r?$""", RegexOption.MULTILINE)
        if (existing.containsMatchIn(text)) return null
        val line = "import $fqName\n"
        val lastImport = Regex("""^[ \t]*import[ \t].*$""", RegexOption.MULTILINE).findAll(text).lastOrNull()
        val anchor = lastImport ?: PACKAGE_REGEX.find(text) ?: return 0 to line
        val newline = text.indexOf('\n', anchor.range.last)
        return if (newline < 0) text.length to "\n$line" else (newline + 1) to line
    }
}
