package com.iconwire.ui

import com.intellij.ui.JBColor
import java.awt.Color

internal object SymbolPalette {
    val accent = JBColor.namedColor("Link.activeForeground", 0x245FBE, 0x75ADFF)
    val secondary = JBColor.namedColor("IconWire.secondaryForeground", 0x5B606B, 0xACAFB9)
    val selection: Color get() = Color(accent.red, accent.green, accent.blue, 32)
}
