package com.iconwire.util

import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertFalse
import org.junit.jupiter.api.Assertions.assertTrue
import org.junit.jupiter.api.Test

class IconSearchTest {
    @Test
    fun fuzzyMatchRequiresAllQueryWords() {
        assertTrue(IconSearch.fuzzyMatch("calendar_today", "calendar today"))
        assertFalse(IconSearch.fuzzyMatch("calendar_month", "calendar today"))
    }

    @Test
    fun rankPrefersExactAndPrefixMatches() {
        assertTrue(IconSearch.score("home", "home")!! > IconSearch.score("home_work", "home")!!)
        assertTrue(IconSearch.score("home_work", "home")!! > IconSearch.score("work_home", "home")!!)
    }

    @Test
    fun handlesSubsequenceAndTypos() {
        assertTrue(IconSearch.fuzzyMatch("arrow_forward", "arrfor"))
        assertTrue(IconSearch.fuzzyMatch("search", "serach"))
        assertTrue(IconSearch.fuzzyMatch("delete", "tras"))
        assertFalse(IconSearch.fuzzyMatch("settings", "totally unrelated"))
    }

    @Test
    fun dropsLooseMatchesWhenRealMatchesExist() {
        assertEquals(listOf("home", "add_home"), IconSearch.rankAll(listOf("thermometer", "home", "add_home"), "home") { it })
    }

    @Test
    fun oneLetterSlipOutranksScatteredSubsequence() {
        assertEquals("search", IconSearch.rankAll(listOf("nest_wake_on_approach", "search"), "serach") { it }.first())
        assertEquals("arrow_forward", IconSearch.rankAll(listOf("error", "arrow_forward"), "arrfor") { it }.first())
    }
}
