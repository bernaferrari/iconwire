package com.iconwire.ui

import com.google.gson.Gson
import com.iconwire.model.ScanReport
import com.iconwire.model.IconFilter
import com.iconwire.model.SymbolEntry
import com.iconwire.toolwindow.InsertionTarget
import org.junit.jupiter.api.Assertions.*
import org.junit.jupiter.api.Test

class SymbolOutlineTest {
    @Test
    fun rendersFilledAndOutlinedContoursDifferently() {
        val outer = "M 0 0 L 24 0 L 24 24 L 0 24 Z"
        val outline = SymbolOutline.parse("$outer M 6 6 L 6 18 L 18 18 L 18 6 Z")
        assertFalse(outline.contains(12.0, 12.0))
        assertTrue(SymbolOutline.parse(outer).contains(12.0, 12.0))
        assertTrue(outline.contains(2.0, 2.0))
    }

    @Test
    fun editsAndVariantChangesInvalidatePendingInsertion() {
        val target = InsertionTarget(7L, 20, 18, 20, SymbolEntry("home"), IconFilter())
        assertNotEquals(target, target.copy(stamp = 8))
        assertNotEquals(target, target.copy(offset = 18))
        assertNotEquals(target, target.copy(start = 20))
        assertNotEquals(target, target.copy(icon = SymbolEntry("search")))
        assertNotEquals(target, target.copy(filter = IconFilter(filled = true)))
    }

    @Test
    fun preservesWarningsAlongsideUsages() {
        val report = Gson().fromJson("""{"warnings":["missing catalog"],"usages":[{"line":1}]}""", ScanReport::class.java)
        assertEquals(listOf("missing catalog"), report.warnings)
        assertEquals(1, report.usages.size)
        assertTrue(Gson().fromJson("{}", ScanReport::class.java).warnings.isEmpty())
    }
}
