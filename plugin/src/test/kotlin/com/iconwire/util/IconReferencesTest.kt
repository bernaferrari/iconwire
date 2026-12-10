package com.iconwire.util

import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertNull
import org.junit.jupiter.api.Assertions.assertTrue
import org.junit.jupiter.api.Test

class IconReferencesTest {
    @Test
    fun parsesReceiverStyleAndAutoMirroredReferences() {
        val ref = IconReferences.parse("Icons.AutoMirrored.Filled.ArrowBack")!!
        assertEquals("ArrowBack", ref.composeName)
        assertEquals("Filled", ref.style)
        assertTrue(ref.filled)
        assertTrue(ref.autoMirrored)
    }

    @Test
    fun parsesFullyQualifiedReferences() {
        val ref = IconReferences.parse("androidx.compose.material.icons.twotone.Settings")!!
        assertEquals("TwoTone", ref.style)
        assertEquals("Settings", ref.composeName)
    }

    @Test
    fun ignoresAppDefinedIconObjects() {
        assertNull(IconReferences.parse("AppIcons.Filled.Home"))
        assertNull(IconReferences.parse("theme.Icons.Filled.Home"))
    }

    @Test
    fun addsAnImportAfterExistingImports() {
        val text = "package app\n\nimport a.B\nimport a.C\n\nfun f() {}\n"
        val (offset, line) = IconReferences.importInsertion(text, "app.icons.Home")!!
        assertEquals("package app\n\nimport a.B\nimport a.C\nimport app.icons.Home\n\nfun f() {}\n", text.substring(0, offset) + line + text.substring(offset))
    }

    @Test
    fun addsAnImportAfterThePackageOrAtTheTop() {
        val (afterPackage, _) = IconReferences.importInsertion("package app\nfun f() {}", "x.Home")!!
        assertEquals("package app\n".length, afterPackage)
        assertEquals(0, IconReferences.importInsertion("fun f() {}", "x.Home")!!.first)
        assertEquals("package app" to "\nimport x.Home\n", IconReferences.importInsertion("package app", "x.Home")!!.let { "package app" to it.second })
    }

    @Test
    fun aLongerOrAliasedImportDoesNotCountAsPresent() {
        val text = "package app\nimport x.HomeWork\nimport x.Home as H\n"
        val insertion = IconReferences.importInsertion(text, "x.Home")
        assertEquals("import x.Home\n", insertion?.second)
        assertNull(IconReferences.importInsertion("import x.Home\n", "x.Home"))
    }
}
