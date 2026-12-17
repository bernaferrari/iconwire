package com.iconwire.toolwindow

import com.iconwire.toolwindow.symbols.installActions
import com.intellij.openapi.project.Project
import com.intellij.openapi.wm.ToolWindow
import com.intellij.openapi.wm.ToolWindowFactory

// Inherit IDE defaults directly so Kotlin emits no calls to deprecated or experimental hooks.
@JvmDefaultWithoutCompatibility
class SymbolsToolWindowFactory : ToolWindowFactory {
    override fun createToolWindowContent(project: Project, toolWindow: ToolWindow) {
        val panel = SymbolsPanel(project)
        val content = toolWindow.contentManager.factory.createContent(panel, "", false)
        content.setDisposer(panel)
        content.setPreferredFocusableComponent(panel.browser.search.textEditor)
        toolWindow.contentManager.addContent(content)
        panel.browser.installActions(toolWindow)
    }
}