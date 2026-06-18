package com.iconwire.ui

import com.google.gson.Gson
import com.iconwire.model.ScanReport
import org.junit.jupiter.api.Assertions.assertEquals
import org.junit.jupiter.api.Assertions.assertTrue
import org.junit.jupiter.api.Test

class ScanReportContractTest {
    @Test
    fun parsesCliScanExportJson() {
        val json = requireNotNull(
            javaClass.classLoader.getResourceAsStream("scan-report.json"),
        ) { "scan-report.json fixture missing" }
            .bufferedReader()
            .readText()

        val report = Gson().fromJson(json, ScanReport::class.java)

        assertEquals(2, report.usages.size)
        assertEquals(2, report.deprecated_deps.size)
        assertTrue(report.deprecated_deps.any { it.coordinate.contains("material-icons-core") })
        assertTrue(report.deprecated_deps.any { it.coordinate.contains("material-icons-extended") })
        assertEquals(listOf("home", "favorite"), report.unique_icons)
        assertTrue(report.usages.any { it.compose_name == "Home" && it.filled })
    }

    @Test
    fun loadGroupsBuildsApproveDialogRows() {
        val json = requireNotNull(
            javaClass.classLoader.getResourceAsStream("scan-report.json"),
        )
            .bufferedReader()
            .readText()
        val file = kotlin.io.path.createTempFile("iconwire-scan-", ".json").toFile()
        file.writeText(json)

        val groups = IconApproveDialog.loadGroups(file, fontMode = true)

        assertEquals(2, groups.size)
        assertTrue(groups.any { it.composeName == "Home" && it.replacement.contains("AppIcons.HomeIcon") })
    }
}