package com.iconwire.ui

import com.intellij.util.ui.JBUI
import java.awt.*
import java.awt.geom.Path2D
import javax.swing.Icon

/** IconWire returns absolute path commands in a 24 dp viewport. */
class SymbolOutline(private val path: Path2D, size: Int) : Icon {
    private val pixels = JBUI.scale(size)
    override fun getIconWidth() = pixels
    override fun getIconHeight() = pixels
    override fun paintIcon(c: Component, g: Graphics, x: Int, y: Int) {
        val graphics = g.create() as Graphics2D
        try {
            graphics.translate(x, y)
            graphics.scale(pixels / 24.0, pixels / 24.0)
            graphics.color = c.foreground
            graphics.setRenderingHint(RenderingHints.KEY_ANTIALIASING, RenderingHints.VALUE_ANTIALIAS_ON)
            graphics.fill(path)
        } finally {
            graphics.dispose()
        }
    }

    companion object {
        fun parse(data: String): Path2D {
            val parts = data.split(' ').iterator()
            fun number() = parts.next().toDouble()
            return Path2D.Double().apply {
                while (parts.hasNext()) {
                    when (val command = parts.next()) {
                        "M" -> moveTo(number(), number())
                        "L" -> lineTo(number(), number())
                        "Q" -> quadTo(number(), number(), number(), number())
                        "C" -> curveTo(number(), number(), number(), number(), number(), number())
                        "Z" -> closePath()
                        else -> error("Unknown outline command $command")
                    }
                }
            }
        }
    }
}
