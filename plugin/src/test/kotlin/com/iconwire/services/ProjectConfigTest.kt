package com.iconwire.services

import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertFalse
import org.junit.jupiter.api.Assertions.assertTrue
import org.junit.jupiter.api.Test
import org.junit.jupiter.api.io.TempDir
import java.nio.file.Path

class ProjectConfigTest {
    @Test
    fun approvalAndInsertionUseTheGeneratedVariantNames() {
        assertEquals("Home", ProjectConfig.iconReference("Home", "outlined", true))
        assertEquals("OutlinedHome", ProjectConfig.iconReference("Home", "outlined", false))
        assertEquals("AutoMirroredRoundedFilledHome", ProjectConfig.iconReference("Home", "rounded", true, true))
    }

    @Test
    fun `loads full iconwire toml with serde parity fields`(@TempDir tempDir: Path) {
        val configFile = tempDir.resolve("iconwire.toml")
        configFile.toFile().writeText(
            """
            module = ":app"
            package = "com.example.app"
            icons_dir = "src/main/kotlin/ui/icons"
            default_style = "rounded"
            default_size = 32
            generate_icon_files = false
            prefer_compose = false
            remove_deprecated_deps = false
            output_mode = "xml"
            ignore_icons = ["legacy_icon"]

            [icon_mappings]
            Add = "add_circle"
            """.trimIndent(),
        )

        val config = ProjectConfig.load(tempDir.toString())

        assertEquals(":app", config.module)
        assertEquals("com.example.app", config.packageName)
        assertEquals("src/main/kotlin/ui/icons", config.iconsDir)
        assertEquals("rounded", config.defaultStyle)
        assertEquals(32, config.defaultSize)
        assertEquals(false, config.generateIconFiles)
        assertFalse(config.preferCompose)
        assertFalse(config.removeDeprecatedDeps)
        assertEquals("xml", config.outputMode)
        assertFalse(config.isFontMode)
        assertFalse(config.isVectorMode)
        assertEquals(listOf("legacy_icon"), config.ignoreIcons)
        assertEquals(mapOf("Add" to "add_circle"), config.iconMappings)
    }

    @Test
    fun `icons package follows the namespace and the icons directory`(@TempDir tempDir: Path) {
        tempDir.resolve("app").toFile().mkdirs()
        tempDir.resolve("app/build.gradle.kts").toFile().writeText("android { namespace = \"com.example\" }")
        val base = tempDir.toString()
        assertEquals("com.example.ui.icons", ProjectConfig(module = ":app").iconsPackage(base))
        assertEquals(
            "com.example.icons",
            ProjectConfig(module = ":app", iconsDir = "src/main/kotlin/com/example/icons").iconsPackage(base),
        )
        assertEquals("custom", ProjectConfig(module = ":app", packageName = "custom").iconsPackage(base))
    }

    @Test
    fun `legacy generate key is still read`(@TempDir tempDir: Path) {
        tempDir.resolve("iconwire.toml").toFile().writeText("generate_app_icons = false\n")
        assertEquals(false, ProjectConfig.load(tempDir.toString()).generateIconFiles)
    }

    @Test
    fun `resolve paths relative to module`(@TempDir tempDir: Path) {
        val config = ProjectConfig(
            module = ":feature:home",
            iconsDir = "src/main/kotlin/ui/icons",
            fontDir = "src/main/res/font",
            drawableDir = "src/main/res/drawable",
        )

        assertEquals(
            tempDir.resolve("feature/home/src/main/kotlin/ui/icons").toFile(),
            config.resolveIconsDir(tempDir.toString()),
        )
        assertEquals(
            tempDir.resolve("feature/home/src/main/res/font").toFile(),
            config.resolveFontDir(tempDir.toString()),
        )
        assertEquals(
            tempDir.resolve("feature/home/src/main/res/drawable").toFile(),
            config.resolveDrawableDir(tempDir.toString()),
        )
    }

    @Test
    fun `resolveSymbolName maps compose and custom names`() {
        val config = ProjectConfig(iconMappings = mapOf("Add" to "add_circle"))

        assertEquals("add_circle", config.resolveSymbolName("Add"))
        assertEquals("favorite", config.resolveSymbolName("Favorite"))
        assertEquals("arrow_back", config.resolveSymbolName("arrow_back"))
    }

    @Test
    fun `defaults match cli defaults when file missing`() {
        val config = ProjectConfig.load(null)
        assertTrue(config.preferCompose)
        assertTrue(config.removeDeprecatedDeps)
        assertFalse(config.isFontMode)
        assertTrue(config.isVectorMode)
        assertEquals("vector", config.outputMode)
    }

    @Test
    fun `library mode inserts ImageVector facade references`() {
        assertTrue(ProjectConfig(outputMode = "library").isVectorMode)
    }
}
