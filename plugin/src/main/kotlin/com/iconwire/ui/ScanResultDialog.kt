package com.iconwire.ui

import com.google.gson.Gson
import com.iconwire.model.DeprecatedDep
import com.iconwire.model.IconUsage
import com.iconwire.model.ScanReport
import com.iconwire.util.CliOutput
import com.intellij.openapi.project.Project
import com.intellij.openapi.ui.DialogWrapper
import com.intellij.ui.components.JBLabel
import com.intellij.ui.components.JBScrollPane
import com.intellij.ui.table.JBTable
import com.intellij.util.ui.JBUI
import java.awt.BorderLayout
import java.io.File
import javax.swing.Action
import javax.swing.JComponent
import javax.swing.JPanel
import javax.swing.JTabbedPane
import javax.swing.ListSelectionModel
import javax.swing.table.AbstractTableModel

class ScanResultDialog(
    project: Project,
    private val report: ScanReport,
    private val rawOutput: String,
) : DialogWrapper(project) {

    private val usageTableModel = ScanTableModel(summarizeUsages(report.usages))
    private val depTableModel = DepTableModel(report.deprecated_deps)

    init {
        title = "IconWire Scan Results"
        setOKButtonText("Close")
        init()
    }

    override fun createCenterPanel(): JComponent {
        val twoToneCount = report.usages.count { it.style.equals("TwoTone", ignoreCase = true) }
        val summary = buildString {
            append("<html>")
            append("${report.usages.size} usage(s) across ${report.unique_icons.size} unique icon(s)")
            if (report.deprecated_deps.isNotEmpty()) {
                append("<br><b>${report.deprecated_deps.size}</b> deprecated Gradle dependency(ies)")
            }
            if (twoToneCount > 0) {
                append(
                    "<br><span style='color:#b58900'>$twoToneCount TwoTone icon(s) will migrate as outlined " +
                        "(no two-tone font variant).</span>",
                )
            }
            append("</html>")
        }

        val usageTable = JBTable(usageTableModel).apply {
            setSelectionMode(ListSelectionModel.SINGLE_SELECTION)
            setShowGrid(false)
            rowHeight = JBUI.scale(22)
        }

        val depTable = JBTable(depTableModel).apply {
            setSelectionMode(ListSelectionModel.SINGLE_SELECTION)
            setShowGrid(false)
            rowHeight = JBUI.scale(22)
        }

        val tabs = JTabbedPane().apply {
            addTab("Icon Usages (${report.usages.size})", JBScrollPane(usageTable))
            addTab("Gradle Dependencies (${report.deprecated_deps.size})", JBScrollPane(depTable))
        }

        return JPanel(BorderLayout(JBUI.scale(0), JBUI.scale(8))).apply {
            add(JBLabel(summary), BorderLayout.NORTH)
            add(tabs, BorderLayout.CENTER)
            if (report.warnings.isNotEmpty()) {
                add(javax.swing.JTextArea("Incomplete scan\n" + report.warnings.joinToString("\n"), 4, 55).apply {
                    isEditable = false
                    lineWrap = true
                    wrapStyleWord = true
                    isOpaque = false
                }.let { JBScrollPane(it) }, BorderLayout.SOUTH)
            } else if (report.usages.isEmpty() && rawOutput.isNotBlank()) {
                add(JBLabel("<html><small>${CliOutput.clean(rawOutput).take(500)}</small></html>"), BorderLayout.SOUTH)
            }
        }
    }

    override fun createActions(): Array<Action> = arrayOf(okAction)

    companion object {
        private val gson = Gson()

        fun show(project: Project, exportFile: File?, rawOutput: String) {
            val report = exportFile?.takeIf { it.exists() }?.let { file ->
                runCatching { gson.fromJson(file.readText(), ScanReport::class.java) }.getOrNull()
            } ?: ScanReport()

            ScanResultDialog(project, report, rawOutput).show()
        }

        private fun summarizeUsages(usages: List<IconUsage>): List<UsageSummary> {
            return usages
                .groupBy { it.occurrenceKey }
                .map { (_, group) ->
                    val first = group.first()
                    UsageSummary(first, group.size)
                }
                .sortedBy { it.usage.compose_name }
        }
    }
}

private data class UsageSummary(val usage: IconUsage, val count: Int)

private class ScanTableModel(private val rows: List<UsageSummary>) : AbstractTableModel() {
    private val columns = arrayOf("Icon", "Symbol", "Style", "Uses", "Example File", "Line")

    override fun getRowCount(): Int = rows.size
    override fun getColumnCount(): Int = columns.size
    override fun getColumnName(column: Int): String = columns[column]

    override fun getValueAt(rowIndex: Int, columnIndex: Int): Any = when (columnIndex) {
        0 -> rows[rowIndex].usage.compose_name
        1 -> rows[rowIndex].usage.symbol_name
        2 -> rows[rowIndex].usage.displayStyle
        3 -> rows[rowIndex].count
        4 -> File(rows[rowIndex].usage.file).name
        5 -> rows[rowIndex].usage.line
        else -> ""
    }
}

private class DepTableModel(private val rows: List<DeprecatedDep>) : AbstractTableModel() {
    private val columns = arrayOf("Coordinate", "File", "Line")

    override fun getRowCount(): Int = rows.size
    override fun getColumnCount(): Int = columns.size
    override fun getColumnName(column: Int): String = columns[column]

    override fun getValueAt(rowIndex: Int, columnIndex: Int): Any = when (columnIndex) {
        0 -> rows[rowIndex].coordinate
        1 -> File(rows[rowIndex].file).name
        2 -> rows[rowIndex].line
        else -> ""
    }
}