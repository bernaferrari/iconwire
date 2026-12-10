package com.iconwire.util

import com.iconwire.services.IconIndexService
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertFalse
import org.junit.jupiter.api.Assertions.assertTrue
import org.junit.jupiter.api.Test
import org.junit.jupiter.api.io.TempDir
import java.io.File
import java.nio.file.Path

class CacheAndGitTest {
    @Test
    fun porcelainParsingUsesRenameTargetsAndUnquotesPaths() {
        val porcelain = " M app/Screen.kt\nR  old/Icon.kt -> new/Icon.kt\n?? \"with space.kt\"\n\n"
        assertEquals(listOf("app/Screen.kt", "new/Icon.kt", "with space.kt"), GitUtil.parsePorcelain(porcelain))
        assertTrue(GitUtil.parsePorcelain("").isEmpty())
    }

    @Test
    fun cacheDirectoryFollowsTheCliOverride(@TempDir home: Path) {
        assertEquals(File("/custom/cache", "fonts"), CacheFiles.fontsDir("/custom/cache", home.toString()))
        assertEquals(File(home.toFile(), ".cache/iconwire/fonts"), CacheFiles.fontsDir(null, home.toString()))
        val mac = File(home.toFile(), "Library/Caches/iconwire/fonts").apply { mkdirs() }
        File(mac, "codepoints.txt").writeText("home e88a")
        assertEquals(mac, CacheFiles.fontsDir("", home.toString()))
    }

    @Test
    fun offlineValuesMatchTheCli() {
        for (on in listOf("1", "true", "yes")) assertTrue(CacheFiles.isOffline(on))
        for (off in listOf(null, "", " ", "0", "false", "no")) assertFalse(CacheFiles.isOffline(off))
    }

    @Test
    fun atomicWritesReplaceContentWithoutLeavingTempFiles(@TempDir dir: Path) {
        val dest = File(dir.toFile(), "nested/font.ttf")
        CacheFiles.writeAtomically(dest, byteArrayOf(1, 2))
        CacheFiles.writeAtomically(dest, byteArrayOf(3))
        assertEquals(listOf<Byte>(3), dest.readBytes().toList())
        assertEquals(listOf("font.ttf"), dest.parentFile.list()!!.toList())
    }

    @Test
    fun codepointsParserSkipsCommentsAndMalformedLines() {
        val entries = IconIndexService.parseCodepoints(listOf("# header", "search E8B6", "", "broken", "home e88a"))
        assertEquals(listOf("home" to "e88a", "search" to "e8b6"), entries.map { it.name to it.codepoint })
    }

    @Test
    fun cliOutputStripsAnsiAndNormalizesNewlines() {
        assertEquals("ok\nnext", CliOutput.clean("\u001B[32mok\u001B[0m\r\nnext\n"))
    }
}
