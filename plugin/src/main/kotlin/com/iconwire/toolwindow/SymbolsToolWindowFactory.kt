package com.iconwire.toolwindow

import com.iconwire.toolwindow.symbols.installActions
import com.intellij.openapi.project.Project
import com.intellij.openapi.wm.ToolWindow
import com.intellij.openapi.wm.ToolWindowFactory

class SymbolsToolWindowFactory : ToolWindowFactory {
    override fun createToolWindowContent(project: Project, toolWindow: ToolWindow) {
        val panel = SymbolsPanel(project)
        val content = toolWindow.contentManager.factory.createContent(panel, "", false)
        content.setPreferredFocusableComponent(panel.browser.search.textEditor)
        toolWindow.contentManager.addContent(content)
        panel.browser.installActions(toolWindow)
    }
}