package com.iconwire.toolwindow.symbols

import com.intellij.icons.AllIcons
import com.intellij.openapi.actionSystem.ActionUpdateThread
import com.intellij.openapi.actionSystem.AnActionEvent
import com.intellij.openapi.actionSystem.DefaultActionGroup
import com.intellij.openapi.project.DumbAwareAction
import com.intellij.openapi.project.DumbAwareToggleAction
import com.intellij.openapi.wm.ToolWindow
import javax.swing.Icon

/** Keep the catalog's actions in the host header so the IDE owns spacing and overflow. */
internal fun SymbolBrowserView.installActions(window: ToolWindow) {
    fun collection(item: CollectionTab, icon: Icon) = object : DumbAwareToggleAction(
        "Show ${item.title}", "Show ${item.title.lowercase()} symbols", icon,
    ) {
        override fun getActionUpdateThread() = ActionUpdateThread.EDT
        override fun isSelected(e: AnActionEvent) = tab == item
        override fun setSelected(e: AnActionEvent, state: Boolean) =
            selectCollection(if (state) item else CollectionTab.ALL)
        override fun update(e: AnActionEvent) {
            super.update(e)
            e.presentation.isEnabled = actionsEnabled
        }
    }
    val refresh = object : DumbAwareAction("Refresh Symbols", "Refresh the index and fonts", AllIcons.Actions.Refresh) {
        override fun getActionUpdateThread() = ActionUpdateThread.EDT
        override fun update(e: AnActionEvent) { e.presentation.isEnabled = actionsEnabled }
        override fun actionPerformed(e: AnActionEvent) = filters.onRefresh()
    }
    window.setTitleActions(listOf(
        collection(CollectionTab.FAVORITES, AllIcons.Nodes.Favorite),
        collection(CollectionTab.RECENT, AllIcons.General.History),
        refresh,
    ))
    window.setAdditionalGearActions(DefaultActionGroup().apply {
        addSeparator("Symbol Layout")
        for (mode in BrowserView.entries) {
            add(object : DumbAwareToggleAction(mode.label) {
                override fun getActionUpdateThread() = ActionUpdateThread.EDT
                override fun isSelected(e: AnActionEvent) = filters.view == mode
                override fun setSelected(e: AnActionEvent, state: Boolean) {
                    if (state) {
                        filters.view = mode
                        filters.onView(mode)
                    }
                }
            })
        }
    })
}
