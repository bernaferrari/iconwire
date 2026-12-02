package com.iconwire.util

object IconSearch {
    /** Prefix, word, substring, and alias matches score at least this; looser matches score below it. */
    const val STRONG_MATCH = 7_000

    /** Ranks [items] by how well their names match [query], dropping loose matches when real ones exist. */
    fun <T> rankAll(items: List<T>, query: String, name: (T) -> String): List<T> {
        val scored = items.mapNotNull { item -> score(name(item), query)?.let { item to it } }
        val hasStrong = scored.any { it.second >= STRONG_MATCH }
        return scored
            .filter { !hasStrong || it.second >= STRONG_MATCH }
            .sortedWith(compareByDescending<Pair<T, Int>> { it.second }.thenBy { name(it.first) })
            .map { it.first }
    }

    fun fuzzyMatch(name: String, query: String): Boolean = score(name, query) != null

    fun rank(query: String, name: String): Int = score(name, query)?.let { -it } ?: Int.MAX_VALUE

    fun score(nameInput: String, queryInput: String): Int? {
        val direct = lexicalScore(nameInput, queryInput)
        val alias = semanticAliases(nameInput)
            .mapNotNull { lexicalScore(it, queryInput) }
            .maxOrNull()
            ?.minus(400)
        return listOfNotNull(direct, alias).maxOrNull()
    }

    private fun lexicalScore(nameInput: String, queryInput: String): Int? {
        val name = normalize(nameInput)
        val query = normalize(queryInput)
        if (name.isEmpty() || query.isEmpty()) return null
        if (name == query) return 10_000
        if (name.startsWith(query)) return 9_000 - lengthPenalty(name, query)

        val nameTokens = name.split('_')
        val queryTokens = query.split('_')
        if (queryTokens.all { queryToken -> nameTokens.any { it.startsWith(queryToken) } }) {
            return 8_500 - lengthPenalty(name, query)
        }
        if (name.contains(query)) return 8_000 - lengthPenalty(name, query)
        if (query.startsWith(name)) return 7_800 - lengthPenalty(name, query)
        if (queryTokens.all { queryToken -> nameTokens.any { it.contains(queryToken) } }) {
            return 7_500 - lengthPenalty(name, query)
        }
        if (isSubsequence(query.replace("_", ""), name.replace("_", ""))) {
            return 6_500 - lengthPenalty(name, query)
        }

        val distances = queryTokens.map { queryToken ->
            nameTokens.minOf { nameToken -> levenshtein(queryToken, nameToken) }
        }
        if (distances.all { it <= 2 }) {
            val distance = distances.sum()
            // A single slip (one wrong, missing, extra, or swapped letter) is a better guess than a scattered subsequence.
            if (distance == 1) return 6_800 - lengthPenalty(name, query)
            return 5_500 - distance * 250 - lengthPenalty(name, query)
        }
        return null
    }

    private fun semanticAliases(name: String): List<String> = when (normalize(name)) {
        "delete" -> listOf("trash", "bin", "remove item")
        "search" -> listOf("magnifying glass", "magnifier", "find")
        "settings" -> listOf("gear", "cog", "preferences")
        "person", "account_circle" -> listOf("user", "avatar", "profile")
        "save" -> listOf("disk", "diskette", "store")
        "favorite" -> listOf("heart", "like")
        "close" -> listOf("cancel", "dismiss", "x")
        else -> emptyList()
    }

    private fun normalize(value: String): String = value
        .trim()
        .lowercase()
        .replace(Regex("[^a-z0-9]+"), "_")
        .trim('_')

    private fun lengthPenalty(left: String, right: String): Int =
        kotlin.math.abs(left.length - right.length).coerceAtMost(200)

    private fun isSubsequence(needle: String, haystack: String): Boolean {
        var index = 0
        for (character in haystack) {
            if (index < needle.length && character == needle[index]) index++
            if (index == needle.length) return true
        }
        return index == needle.length
    }

    // Optimal string alignment distance: Levenshtein plus adjacent transpositions ("serach" -> "search" is 1).
    private fun levenshtein(left: String, right: String): Int {
        var beforePrevious = IntArray(0)
        var previous = IntArray(right.length + 1) { it }
        left.forEachIndexed { leftIndex, leftCharacter ->
            val current = IntArray(right.length + 1)
            current[0] = leftIndex + 1
            right.forEachIndexed { rightIndex, rightCharacter ->
                current[rightIndex + 1] = minOf(
                    current[rightIndex] + 1,
                    previous[rightIndex + 1] + 1,
                    previous[rightIndex] + if (leftCharacter == rightCharacter) 0 else 1,
                )
                if (leftIndex > 0 && rightIndex > 0 &&
                    leftCharacter == right[rightIndex - 1] && left[leftIndex - 1] == rightCharacter
                ) {
                    current[rightIndex + 1] = minOf(current[rightIndex + 1], beforePrevious[rightIndex - 1] + 1)
                }
            }
            beforePrevious = previous
            previous = current
        }
        return previous[right.length]
    }
}
