package com.iconwire.toolwindow.symbols

import com.iconwire.model.IconStyle
import com.intellij.ui.components.DropDownLink
import com.intellij.ui.components.JBCheckBox
import com.intellij.util.ui.JBUI
import javax.swing.Box
import javax.swing.BoxLayout
import javax.swing.JPanel

enum class BrowserView(val label: String) {
    GRID("Grid with Names"), COMPACT("Icons Only"), LIST("List")
}

/** Follow the current IDE look and feel, including its popup selection and keyboard handling. */
class SymbolFilterBar(defaultStyle: String, defaultSize: Int, preferFilled: Boolean) : JPanel() {
    var onVariant: () -> Unit = {}
    var onView: (BrowserView) -> Unit = {}
    var onRefresh: () -> Unit = {}
    var view = BrowserView.COMPACT
    var style = IconStyle.fromLabel(defaultStyle)
        private set
    var sizeDp = defaultSize.coerceIn(20, 48)
        private set

    val styleButton = DropDownLink(style.label, IconStyle.entries.map { it.label }) { value ->
        style = IconStyle.fromLabel(value)
        onVariant()
    }.apply { toolTipText = "Symbol style" }
    val fill = JBCheckBox("Fill", preferFilled).apply {
        isOpaque = false
        toolTipText = "Use the filled variant"
        addActionListener { onVariant() }
    }
    val sizeButton = DropDownLink(
        "$sizeDp dp", ((20..48 step 4).toList() + sizeDp).distinct().sorted().map { "$it dp" },
    ) { value ->
        sizeDp = value.substringBefore(' ').toInt()
        onVariant()
    }.apply { toolTipText = "Optical size" }
    init {
        isOpaque = false
        layout = BoxLayout(this, BoxLayout.X_AXIS)
        border = JBUI.Borders.empty(4, 5, 5, 5)
        add(styleButton)
        add(Box.createHorizontalStrut(JBUI.scale(12)))
        add(sizeButton)
        add(Box.createHorizontalStrut(JBUI.scale(10)))
        add(Box.createHorizontalGlue())
        add(fill)
    }
}
