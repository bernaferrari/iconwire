package com.iconwire.toolwindow

import com.intellij.openapi.project.Project
import com.intellij.openapi.wm.ToolWindow
import com.intellij.openapi.wm.ToolWindowFactory
class SymbolsToolWindowFactory : ToolWindowFactory {
    override fun createToolWindowContent(project: Project, toolWindow: ToolWindow) {
        val panel = SymbolsPanel(project)
        val content = toolWindow.contentManager.factory.createContent(panel, "Browse", false)
        toolWindow.contentManager.addContent(content)
    }
}