package com.iconwire.services

import com.google.gson.Gson
import com.google.gson.annotations.SerializedName
import com.moandjiezana.toml.Toml
import java.io.File

data class ProjectConfig(
    val module: String? = null,
    val packageName: String? = null,
    val appIconsPath: String? = null,
    val fontDir: String? = null,
    val drawableDir: String? = null,
    val outputMode: String = "vector",
    val generateAppIcons: Boolean? = null,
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

    fun resolveAppIconsFile(base: String): File {
        appIconsPath?.let { path ->
            return resolveConfiguredPath(base, path)
        }
        module?.let { mod ->
            return File(base, "${modulePath(mod)}/src/main/kotlin/ui/icons/AppIcons.kt")
        }
        walkFor(base, "src/main/kotlin")?.let { kotlinRoot ->
            return File(kotlinRoot, "ui/icons/AppIcons.kt")
        }
        return File(base, "app/src/main/kotlin/ui/icons/AppIcons.kt")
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
        fun appIconReference(name: String, style: String, filled: Boolean, autoMirrored: Boolean = false): String {
            val variant = when (style.lowercase()) {
                "rounded" -> if (filled) "RoundedFilled" else "Rounded"
                "sharp" -> if (filled) "SharpFilled" else "Sharp"
                else -> if (filled) "" else "Outlined"
            }
            val mirror = if (autoMirrored) "AutoMirrored" else ""
            val numericPrefix = if (mirror.isEmpty() && variant.isEmpty() && name.firstOrNull()?.isDigit() == true) "Icon" else ""
            return "AppIcons.$mirror$variant$numericPrefix$name"
        }

        private val POPULAR_ICONS = listOf(
            "home", "search", "settings", "person", "menu", "close",
            "favorite", "star", "add", "delete", "edit", "share",
            "arrow_back", "arrow_forward", "check", "info", "warning",
            "notifications", "mail", "calendar_today", "photo_camera",
            "visibility", "lock", "logout", "download", "upload",
        )

        fun popularIcons(): List<String> = POPULAR_ICONS

        private fun modulePath(module: String): String =
            module.split(':').filter { it.isNotBlank() }.joinToString(File.separator)

        fun fromJson(json: String): ProjectConfig {
            val dto = Gson().fromJson(json, ConfigDto::class.java) ?: return ProjectConfig()
            return ProjectConfig(
                module = dto.module,
                packageName = dto.packageName,
                appIconsPath = dto.appIconsPath,
                fontDir = dto.fontDir,
                drawableDir = dto.drawableDir,
                outputMode = dto.outputMode ?: "vector",
                generateAppIcons = dto.generateAppIcons,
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
                appIconsPath = toml.getString("app_icons_path"),
                fontDir = toml.getString("font_dir"),
                drawableDir = toml.getString("drawable_dir"),
                outputMode = toml.getString("output_mode") ?: "vector",
                generateAppIcons = toml.getBoolean("generate_app_icons"),
                preferCompose = toml.getBoolean("prefer_compose", true),
                removeDeprecatedDeps = toml.getBoolean("remove_deprecated_deps", true),
                defaultSize = toml.getLong("default_size")?.toInt(),
                defaultStyle = toml.getString("default_style"),
                namingTemplate = toml.getString("naming_template"),
                iconMappings = iconMappings,
                ignoreIcons = toml.getList<String>("ignore_icons") ?: emptyList(),
            )
        }

        fun detectPackage(appIconsFile: File): String? {
            if (!appIconsFile.exists()) return null
            val pkgRegex = Regex("^package\\s+([a-zA-Z0-9_.]+)")
            appIconsFile.readLines().forEach { line ->
                pkgRegex.find(line.trim())?.groupValues?.getOrNull(1)?.let { return it }
            }
            var dir = appIconsFile.parentFile
            repeat(8) {
                dir ?: return null
                dir.listFiles()?.filter { it.extension == "kt" }?.forEach { kt ->
                    pkgRegex.find(kt.readText().lineSequence().firstOrNull()?.trim() ?: "")?.let {
                        return it.groupValues[1]
                    }
                }
                dir = dir.parentFile
            }
            return null
        }

        private data class ConfigDto(
            val module: String? = null,
            @SerializedName("package") val packageName: String? = null,
            @SerializedName("app_icons_path") val appIconsPath: String? = null,
            @SerializedName("font_dir") val fontDir: String? = null,
            @SerializedName("drawable_dir") val drawableDir: String? = null,
            @SerializedName("output_mode") val outputMode: String? = null,
            @SerializedName("generate_app_icons") val generateAppIcons: Boolean? = null,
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
