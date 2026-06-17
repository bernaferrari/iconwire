package com.iconwire.ui

import com.iconwire.services.SymbolFontService
import com.intellij.ui.components.JBPanel
import com.intellij.util.ui.JBUI
import com.intellij.util.ui.UIUtil
import java.awt.Dimension
import java.awt.Font
import java.awt.Graphics
import java.awt.Graphics2D
import java.awt.RenderingHints
import java.awt.geom.Rectangle2D

class SymbolGlyphPanel : JBPanel<SymbolGlyphPanel>() {
    var glyph: String = ""
    var symbolFont: Font? = null
    var filled: Boolean = false

    init {
        isOpaque = false
        preferredSize = Dimension(JBUI.scale(96), JBUI.scale(96))
    }

    fun update(glyph: String, font: Font?, filled: Boolean) {
        this.glyph = glyph
        this.symbolFont = font
        this.filled = filled
        repaint()
    }

    override fun paintComponent(g: Graphics) {
        super.paintComponent(g)
        if (glyph.isEmpty() || symbolFont == null) return

        val g2 = g as Graphics2D
        g2.setRenderingHint(RenderingHints.KEY_TEXT_ANTIALIASING, RenderingHints.VALUE_TEXT_ANTIALIAS_ON)
        g2.setRenderingHint(RenderingHints.KEY_FRACTIONALMETRICS, RenderingHints.VALUE_FRACTIONALMETRICS_ON)
        g2.color = UIUtil.getLabelForeground()

        SymbolFontService.getInstance().paintGlyph(g2, symbolFont!!, glyph, filled, width / 2f, height / 2f)
    }
}