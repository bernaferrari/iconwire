package com.iconwire.services

import com.google.gson.Gson
import com.google.gson.annotations.SerializedName
import com.moandjiezana.toml.Toml
import java.io.File

data class ProjectConfig(
    val module: String? = null,
    val packageName: String? = null,
    val iconsDir: String? = null,
    val fontDir: String? = null,
    val drawableDir: String? = null,
    val outputMode: String = "vector",
    val generateIconFiles: Boolean? = null,
    val preferCompose: Boolean = true,
    val removeDeprecatedDeps: Boolean = true,
    val defaultSize: Int? = null,
    val defaultStyle: String? = null,
    val namingTemplate: String? = null,
    val iconMappings: Map<String, String> = emptyMap(),
    val ignoreIcons: List<String> = emptyList(),
) {
    val isFontMode: Boolean get() = outputMode.equals("font", ignoreCase = true)
    val isVectorMode: Boolean get() =
        outputMode.equals("vector", ignoreCase = true) || outputMode.equals("library", ignoreCase = true)

    /** Directory holding one generated Kotlin file per Compose icon. */
    fun resolveIconsDir(base: String): File {
        iconsDir?.let { path ->
            return resolveConfiguredPath(base, path)
        }
        module?.let { mod ->
            return File(base, "${modulePath(mod)}/src/main/kotlin/ui/icons")
        }
        walkFor(base, "src/main/kotlin")?.let { kotlinRoot ->
            return File(kotlinRoot, "ui/icons")
        }
        return File(base, "app/src/main/kotlin/ui/icons")
    }

    /**
     * Package of the generated icons, matching the CLI: `package` from iconwire.toml,
     * else the Android namespace followed by the icons directory's path under kotlin/ or java/.
     */
    fun iconsPackage(base: String): String? {
        packageName?.takeIf { it.isNotBlank() }?.let { return it }
        val dir = resolveIconsDir(base)
        val parts = dir.path.split(File.separatorChar).filter { it.isNotEmpty() }
        val root = parts.indexOfLast { it == "kotlin" || it == "java" }
        val path = if (root < 0) null else parts.drop(root + 1)
            .takeIf { segments -> segments.isNotEmpty() && segments.all { it.matches(Regex("[A-Za-z_][A-Za-z0-9_]*")) } }
            ?.joinToString(".")
        val namespace = namespace(base)
        return when {
            namespace != null && path != null && (path == namespace || path.startsWith("$namespace.")) -> path
            namespace != null && path != null -> "$namespace.$path"
            else -> namespace ?: path
        }
    }

    private fun namespace(base: String): String? {
        val roots = module?.let { listOf(File(base, modulePath(it))) } ?: listOf(File(base, "app"), File(base))
        val patterns = listOf(
            Regex("""namespace\s*=?\s*["']([^"']+)["']"""),
            Regex("""applicationId\s*=?\s*["']([^"']+)["']"""),
        )
        for (root in roots) {
            for (name in listOf("build.gradle.kts", "build.gradle")) {
                val file = File(root, name)
                if (!file.isFile) continue
                val text = file.readText()
                patterns.firstNotNullOfOrNull { it.find(text)?.groupValues?.get(1) }?.let { return it }
            }
            val manifest = File(root, "src/main/AndroidManifest.xml")
            if (manifest.isFile) {
                Regex("""package\s*=\s*"([^"]+)"""").find(manifest.readText())?.let { return it.groupValues[1] }
            }
        }
        return null
    }

    fun resolveFontDir(base: String): File {
        if (!fontDir.isNullOrBlank()) return resolveConfiguredPath(base, fontDir)
        module?.let { return File(base, "${modulePath(it)}/src/main/res/font") }
        walkFor(base, "src/main/res/font")?.let { return it }
        return File(base, "app/src/main/res/font")
    }

    fun resolveDrawableDir(base: String): File {
        if (!drawableDir.isNullOrBlank()) return resolveConfiguredPath(base, drawableDir)
        module?.let { return File(base, "${modulePath(it)}/src/main/res/drawable") }
        walkFor(base, "src/main/res/drawable")?.let { return it }
        return File(base, "app/src/main/res/drawable")
    }

    fun resolveSymbolName(input: String): String {
        iconMappings[input]?.let { return it }
        return if (input.contains('_') || input.all { it.isLowerCase() || it.isDigit() }) {
            input.lowercase()
        } else {
            input.replace(Regex("([a-z])([A-Z])"), "$1_$2").lowercase()
        }
    }

    private fun resolveConfiguredPath(base: String, configured: String): File {
        val path = File(configured)
        if (path.isAbsolute) return path
        val modulePath = module?.let(::modulePath)
        return if (modulePath.isNullOrBlank()) File(base, configured) else File(base, "$modulePath/$configured")
    }

    companion object {
        /** The generated property for an icon variant, such as `OutlinedHome`. */
        fun iconReference(name: String, style: String, filled: Boolean, autoMirrored: Boolean = false): String {
            val variant = when (style.lowercase()) {
                "rounded" -> if (filled) "RoundedFilled" else "Rounded"
                "sharp" -> if (filled) "SharpFilled" else "Sharp"
                else -> if (filled) "" else "Outlined"
            }
            val mirror = if (autoMirrored) "AutoMirrored" else ""
            val numericPrefix = if (mirror.isEmpty() && variant.isEmpty() && name.firstOrNull()?.isDigit() == true) "Icon" else ""
            return "$mirror$variant$numericPrefix$name"
        }

        private val POPULAR_ICONS = listOf(
            "home", "search", "settings", "person", "menu", "close",
            "favorite", "star", "add", "delete", "edit", "share",
            "arrow_back", "arrow_forward", "check", "info", "warning",
            "notifications", "mail", "calendar_today", "photo_camera",
            "visibility", "lock", "logout", "download", "upload",
            "folder", "image", "attach_file", "link", "content_copy", "save",
            "bookmark", "schedule", "history", "event", "call", "chat",
            "send", "location_on", "map", "navigation", "directions_car", "flight",
            "play_arrow", "pause", "volume_up", "mic", "headphones", "videocam",
            "shopping_cart", "shopping_bag", "payments", "credit_card", "receipt", "store",
            "tune", "filter_list", "sort", "refresh", "more_vert", "more_horiz",
        )

        fun popularIcons(): List<String> = POPULAR_ICONS

        private fun modulePath(module: String): String =
            module.split(':').filter { it.isNotBlank() }.joinToString(File.separator)

        fun fromJson(json: String): ProjectConfig {
            val dto = Gson().fromJson(json, ConfigDto::class.java) ?: return ProjectConfig()
            return ProjectConfig(
                module = dto.module,
                packageName = dto.packageName,
                iconsDir = dto.iconsDir,
                fontDir = dto.fontDir,
                drawableDir = dto.drawableDir,
                outputMode = dto.outputMode ?: "vector",
                generateIconFiles = dto.generateIconFiles,
                preferCompose = dto.preferCompose ?: true,
                removeDeprecatedDeps = dto.removeDeprecatedDeps ?: true,
                defaultSize = dto.defaultSize,
                defaultStyle = dto.defaultStyle,
                namingTemplate = dto.namingTemplate,
                iconMappings = dto.iconMappings ?: emptyMap(),
                ignoreIcons = dto.ignoreIcons ?: emptyList(),
            )
        }

        fun load(projectBase: String?): ProjectConfig {
            if (projectBase.isNullOrBlank()) return ProjectConfig()
            val file = File(projectBase, "iconwire.toml")
            if (!file.exists()) return ProjectConfig()

            val toml = Toml().read(file)
            val iconMappings = toml.getTable("icon_mappings")
                ?.toMap()
                ?.mapNotNull { (key, value) ->
                    (value as? String)?.let { key to it }
                }
                ?.toMap()
                ?: emptyMap()

            return ProjectConfig(
                module = toml.getString("module"),
                packageName = toml.getString("package"),
                iconsDir = toml.getString("icons_dir"),
                fontDir = toml.getString("font_dir"),
                drawableDir = toml.getString("drawable_dir"),
                outputMode = toml.getString("output_mode") ?: "vector",
                generateIconFiles = toml.getBoolean("generate_icon_files"),
                preferCompose = toml.getBoolean("prefer_compose", true),
                removeDeprecatedDeps = toml.getBoolean("remove_deprecated_deps", true),
                defaultSize = toml.getLong("default_size")?.toInt(),
                defaultStyle = toml.getString("default_style"),
                namingTemplate = toml.getString("naming_template"),
                iconMappings = iconMappings,
                ignoreIcons = toml.getList<String>("ignore_icons") ?: emptyList(),
            )
        }

        private data class ConfigDto(
            val module: String? = null,
            @SerializedName("package") val packageName: String? = null,
            @SerializedName("icons_dir") val iconsDir: String? = null,
            @SerializedName("font_dir") val fontDir: String? = null,
            @SerializedName("drawable_dir") val drawableDir: String? = null,
            @SerializedName("output_mode") val outputMode: String? = null,
            @SerializedName("generate_icon_files") val generateIconFiles: Boolean? = null,
            @SerializedName("prefer_compose") val preferCompose: Boolean? = null,
            @SerializedName("remove_deprecated_deps") val removeDeprecatedDeps: Boolean? = null,
            @SerializedName("default_size") val defaultSize: Int? = null,
            @SerializedName("default_style") val defaultStyle: String? = null,
            @SerializedName("naming_template") val namingTemplate: String? = null,
            @SerializedName("icon_mappings") val iconMappings: Map<String, String>? = null,
            @SerializedName("ignore_icons") val ignoreIcons: List<String>? = null,
        )

        private fun walkFor(base: String, suffix: String): File? {
            File(base).walkTopDown().maxDepth(5).forEach { candidate ->
                if (candidate.isDirectory && candidate.path.endsWith(suffix)) {
                    return candidate
                }
            }
            return null
        }
    }
}
