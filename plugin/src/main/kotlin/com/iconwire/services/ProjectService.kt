package com.iconwire.services

import com.iconwire.model.IconStyle
import com.intellij.openapi.components.Service
import com.intellij.openapi.editor.Editor
import com.intellij.openapi.project.Project
import com.intellij.openapi.vfs.LocalFileSystem
import java.io.File

@Service(Service.Level.PROJECT)
class ProjectService(private val project: Project) {
    private val config: ProjectConfig by lazy {
        ProjectConfig.load(project.basePath)
    }

    companion object {
        fun getInstance(project: Project): ProjectService =
            project.getService(ProjectService::class.java)
    }

    fun projectConfig(): ProjectConfig = config

    fun findFontDir(): File {
        val base = project.basePath ?: return File("app/src/main/res/font")
        return config.resolveFontDir(base)
    }

    fun findDrawableDir(): File {
        val base = project.basePath ?: return File("app/src/main/res/drawable")
        return config.resolveDrawableDir(base)
    }

    fun findAppIconsFile(): File {
        val base = project.basePath ?: return File("app/src/main/kotlin/ui/icons/AppIcons.kt")
        return config.resolveAppIconsFile(base)
    }

    fun appIconsPackage(): String? = ProjectConfig.detectPackage(findAppIconsFile())

    fun importFont(style: IconStyle): File? {
        val fontService = SymbolFontService.getInstance()
        val cached = File(fontService.cacheDir(), style.fontFile)
        if (!cached.exists()) {
            fontService.ensureFont(style, refresh = true)
        }
        if (!cached.exists()) return null

        val fontDir = findFontDir()
        fontDir.mkdirs()
        val outFile = File(fontDir, style.projectFontName)
        cached.copyTo(outFile, overwrite = true)
        LocalFileSystem.getInstance().refreshAndFindFileByPath(outFile.absolutePath)
        return outFile
    }

    fun insertCode(iconName: String, style: IconStyle, filled: Boolean, size: Int): String {
        val symbolName = config.resolveSymbolName(iconName)
        val composeName = symbolName.split('_').joinToString("") { part ->
            part.replaceFirstChar { c -> c.uppercase() }
        }
        return if (config.isFontMode) {
            if (filled) "AppIcons.${composeName}Icon(filled = true)" else "AppIcons.${composeName}Icon()"
        } else {
            val styleLabel = if (filled) "filled" else style.label.lowercase()
            "painterResource(R.drawable.ic_${symbolName}_${styleLabel}_$size)"
        }
    }

    fun insertAtCursor(editor: Editor, code: String) {
        PsiIconService.getInstance(project).insertAtCursor(editor, code, appIconsPackage())
    }

    fun shouldGenerateAppIcons(settingsGenerate: Boolean): Boolean =
        config.generateAppIcons ?: settingsGenerate

}