package com.iconwire.util

object CliOutput {
    private val ANSI_REGEX = Regex("""\u001B\[[0-9;]*[mK]""")

    fun clean(raw: String): String = raw
        .replace(ANSI_REGEX, "")
        .replace("\r\n", "\n")
        .trim()
}