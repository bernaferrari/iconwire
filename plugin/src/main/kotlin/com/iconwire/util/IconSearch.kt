package com.iconwire.util

object IconSearch {
    fun fuzzyMatch(name: String, query: String): Boolean {
        val words = query.split(' ', '_', '-').filter { it.isNotBlank() }
        return words.all { word -> name.contains(word) }
    }

    fun rank(query: String, name: String): Int = when {
        name == query -> 0
        name.startsWith(query) -> 1
        name.contains(query) -> 2
        fuzzyMatch(name, query) -> 3
        else -> 4
    }
}