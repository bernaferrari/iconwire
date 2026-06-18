package com.iconwire.util

import org.junit.jupiter.api.Assertions.assertFalse
import org.junit.jupiter.api.Assertions.assertTrue
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Test

class IconSearchTest {
    @Test
    fun fuzzyMatchRequiresAllQueryWords() {
        assertTrue(IconSearch.fuzzyMatch("calendar_today", "calendar today"))
        assertFalse(IconSearch.fuzzyMatch("calendar_month", "calendar today"))
    }

    @Test
    fun rankPrefersExactAndPrefixMatches() {
        assertEquals(0, IconSearch.rank("home", "home"))
        assertEquals(1, IconSearch.rank("home", "home_work"))
        assertTrue(IconSearch.rank("home", "work_home") > 1)
    }
}