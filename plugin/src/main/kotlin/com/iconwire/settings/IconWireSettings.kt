package com.iconwire.settings

import com.intellij.openapi.application.ApplicationManager
import com.intellij.openapi.components.*

@State(
    name = "IconWireSettings",
    storages = [Storage("iconwire.xml")],
)
@Service
class IconWireSettings : PersistentStateComponent<IconWireSettings.State> {
    data class State(
        var favorites: List<String> = emptyList(),
        var recent: List<String> = emptyList(),
        var browserView: String = "COMPACT",
        var cliPath: String = "",
        var defaultStyle: String = "Outlined",
        var defaultSize: Int = 24,
        var preferFilled: Boolean = false,
        var generateIconFiles: Boolean = true,
        var namingTemplate: String = "ic_{name}_{style}_{size}",
    )

    private var state = State()

    var cliPath: String
        get() = state.cliPath
        set(value) { state.cliPath = value }

    var defaultStyle: String
        get() = state.defaultStyle
        set(value) { state.defaultStyle = value }

    var defaultSize: Int
        get() = state.defaultSize
        set(value) { state.defaultSize = value }

    var preferFilled: Boolean
        get() = state.preferFilled
        set(value) { state.preferFilled = value }

    var generateIconFiles: Boolean
        get() = state.generateIconFiles
        set(value) { state.generateIconFiles = value }

    var namingTemplate: String
        get() = state.namingTemplate
        set(value) { state.namingTemplate = value }

    companion object {
        fun getInstance(): IconWireSettings =
            ApplicationManager.getApplication().getService(IconWireSettings::class.java)
    }

    override fun getState(): State = state
    override fun loadState(state: State) { this.state = state }
}