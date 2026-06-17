package com.iconwire.ui

import com.google.gson.Gson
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
import javax.swing.ListSelectionModel
import javax.swing.table.AbstractTableModel

class ScanResultDialog(
    project: Project,
    private val report: ScanReport,
    private val rawOutput: String,
) : DialogWrapper(project) {

    private val tableModel = ScanTableModel(summarizeUsages(report.usages))

    init {
        title = "IconWire Scan Results"
        setOKButtonText("Close")
        init()
    }

    override fun createCenterPanel(): JComponent {
        val summary = buildString {
            append("<html>")
            append("${report.usages.size} usage(s) across ${report.unique_icons.size} unique icon(s)")
            if (report.deprecated_deps.isNotEmpty()) {
                append("<br><b>${report.deprecated_deps.size}</b> deprecated Gradle dependency(ies)")
            }
            append("</html>")
        }

        val table = JBTable(tableModel).apply {
            setSelectionMode(ListSelectionModel.SINGLE_SELECTION)
            setShowGrid(false)
            rowHeight = JBUI.scale(22)
        }
        return JPanel(BorderLayout(JBUI.scale(0), JBUI.scale(8))).apply {
            add(JBLabel(summary), BorderLayout.NORTH)
            add(JBScrollPane(table), BorderLayout.CENTER)
            if (report.usages.isEmpty() && rawOutput.isNotBlank()) {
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