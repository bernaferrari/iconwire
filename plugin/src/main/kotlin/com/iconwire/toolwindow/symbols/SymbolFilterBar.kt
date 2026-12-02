package com.iconwire.toolwindow.symbols

import com.iconwire.model.IconStyle
import com.intellij.icons.AllIcons
import com.intellij.ui.components.JBLabel
import com.intellij.ui.components.JBPanel
import com.intellij.util.ui.JBUI
import java.awt.Dimension
import java.awt.GridBagConstraints
import java.awt.GridBagLayout
import java.awt.Insets
import javax.swing.JButton
import javax.swing.JCheckBox
import javax.swing.JComboBox
import javax.swing.JPanel
import javax.swing.JSpinner
import javax.swing.SpinnerNumberModel

class SymbolFilterBar(
    defaultStyle: String,
    defaultSize: Int,
    preferFilled: Boolean,
) : JBPanel<SymbolFilterBar>(GridBagLayout()) {
    val styleCombo = JComboBox(IconStyle.entries.map { it.label }.toTypedArray())
    val filledCheck = JCheckBox("Filled").apply {
        toolTipText = "Uses the Material Symbols FILL axis in the generated icon (preview is approximate)"
    }
    val sizeSpinner = JSpinner(SpinnerNumberModel(defaultSize, 20, 48, 4))
    val refreshBtn = JButton("Refresh", AllIcons.Actions.Refresh)
    val gridToggle = JButton("Grid", AllIcons.Graph.Layout)

    init {
        isOpaque = false
        filledCheck.isSelected = preferFilled
        styleCombo.selectedItem = defaultStyle

        val gbc = GridBagConstraints().apply {
            anchor = GridBagConstraints.WEST
            insets = JBUI.insetsRight(8)
        }

        gbc.gridx = 0
        add(JBLabel("Style"), gbc)
        gbc.gridx = 1
        styleCombo.preferredSize = Dimension(JBUI.scale(110), styleCombo.preferredSize.height)
        add(styleCombo, gbc)

        gbc.gridx = 2
        add(filledCheck, gbc)

        gbc.gridx = 3
        add(JBLabel("Size"), gbc)
        gbc.gridx = 4
        sizeSpinner.preferredSize = Dimension(JBUI.scale(64), sizeSpinner.preferredSize.height)
        add(sizeSpinner, gbc)

        gbc.gridx = 5
        gbc.weightx = 1.0
        add(JPanel().apply { isOpaque = false }, gbc)

        gbc.gridx = 6
        gbc.weightx = 0.0
        gridToggle.isFocusable = false
        add(gridToggle, gbc)

        gbc.gridx = 7
        gbc.insets = Insets(0, 0, 0, 0)
        refreshBtn.isFocusable = false
        add(refreshBtn, gbc)
    }
}