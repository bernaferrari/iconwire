package com.iconwire.services

import com.intellij.openapi.components.Service
import com.intellij.openapi.editor.Editor
import com.intellij.openapi.project.Project
import java.io.File

@Service(Service.Level.PROJECT)
class ProjectService(private val project: Project) {
    private val config: ProjectConfig
        get() = ProjectConfig.load(project.basePath)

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

    fun findIconsDir(): File {
        val base = project.basePath ?: return File("app/src/main/kotlin/ui/icons")
        return config.resolveIconsDir(base)
    }

    fun iconsPackage(): String? = project.basePath?.let(config::iconsPackage)

    fun insertAtCursor(editor: Editor, code: String, iconsPackage: String?) {
        PsiIconService.getInstance(project).insertAtCursor(editor, code, iconsPackage)
    }

    fun shouldGenerateIconFiles(settingsGenerate: Boolean): Boolean =
        config.generateIconFiles ?: settingsGenerate

}
