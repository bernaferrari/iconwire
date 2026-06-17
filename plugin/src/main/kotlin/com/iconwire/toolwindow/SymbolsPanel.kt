package com.iconwire.toolwindow

import com.iconwire.model.IconFilter
import com.iconwire.model.IconStyle
import com.iconwire.model.SymbolEntry
import com.iconwire.services.CliService
import com.iconwire.services.ProjectService
import com.iconwire.services.SymbolFontService
import com.iconwire.services.SymbolSelectionService
import com.iconwire.settings.IconWireSettings
import com.iconwire.toolwindow.symbols.SymbolBrowseController
import com.iconwire.toolwindow.symbols.SymbolFilterBar
import com.iconwire.toolwindow.symbols.SymbolPreviewPanel
import com.iconwire.ui.SymbolGridPanel
import com.intellij.icons.AllIcons
import com.intellij.openapi.application.ApplicationManager
import com.intellij.openapi.command.WriteCommandAction
import com.intellij.openapi.fileEditor.FileEditorManager
import com.intellij.openapi.ide.CopyPasteManager
import com.intellij.openapi.project.Project
import com.intellij.openapi.ui.Messages
import com.intellij.openapi.util.text.StringUtil
import com.intellij.openapi.vfs.LocalFileSystem
import com.intellij.ui.OnePixelSplitter
import com.intellij.ui.SearchTextField
import com.intellij.ui.components.JBLabel
import com.intellij.ui.components.JBList
import com.intellij.ui.components.JBPanel
import com.intellij.ui.components.JBScrollPane
import com.intellij.util.ui.JBUI
import com.intellij.util.ui.UIUtil
import java.awt.BorderLayout
import java.awt.CardLayout
import java.awt.Component
import java.awt.Dimension
import java.awt.FlowLayout
import java.awt.Font
import java.awt.datatransfer.StringSelection
import java.awt.event.ActionEvent
import java.awt.event.KeyEvent
import javax.swing.AbstractAction
import javax.swing.ActionMap
import javax.swing.DefaultListCellRenderer
import javax.swing.DefaultListModel
import javax.swing.InputMap
import javax.swing.JButton
import javax.swing.JComponent
import javax.swing.JList
import javax.swing.JPanel
import javax.swing.KeyStroke
import javax.swing.ListSelectionModel
import javax.swing.SwingConstants
import javax.swing.SwingUtilities
import javax.swing.Timer
import javax.swing.event.DocumentEvent
import javax.swing.event.DocumentListener
import javax.swing.event.ListSelectionEvent

class SymbolsPanel(private val project: Project) : JBPanel<SymbolsPanel>(BorderLayout()) {
    private val fontService = SymbolFontService.getInstance()
    private val projectService = ProjectService.getInstance(project)
    private val cliService = CliService.getInstance(project)
    private val selectionService = SymbolSelectionService.getInstance(project)
    private val settings = IconWireSettings.getInstance()
    private val browseController = SymbolBrowseController()

    private val searchField = SearchTextField(false).apply {
        textEditor.emptyText.text = "Search 4,000+ symbols…"
    }
    private val filterBar = SymbolFilterBar(
        defaultStyle = resolveDefaultStyle(),
        defaultSize = projectService.projectConfig().defaultSize ?: settings.defaultSize,
        preferFilled = settings.preferFilled,
    )
    private val previewPanel = SymbolPreviewPanel()
    private val iconList = JBList<SymbolEntry>()
    private val listModel = DefaultListModel<SymbolEntry>()
    private val listRenderer = SymbolListRenderer()
    private val gridPanel = SymbolGridPanel()
    private val listCard = JBPanel<JBPanel<*>>(CardLayout())
    private val emptyStateLabel = JBLabel("No symbols match your search", SwingConstants.CENTER)
    private val loadingLabel = JBLabel(
        "<html><center>Loading Material Symbols…<br><small>Requires network on first launch</small></center>",
        SwingConstants.CENTER,
    )
    private val statusLabel = JBLabel(" ")
    private val insertBtn = JButton("Insert at Cursor", AllIcons.General.Add)
    private val importBtn = JButton("Import & Insert", AllIcons.Actions.Download)
    private val importOnlyBtn = JButton("Install Font", AllIcons.Toolbar.AddSlot)

    @Volatile
    private var displayFilter = IconFilter()
    private var searchTimer: Timer? = null
    private var busy = false
    private var gridView = false

    init {
        border = JBUI.Borders.empty(10)
        iconList.model = listModel
        iconList.cellRenderer = listRenderer
        iconList.fixedCellHeight = JBUI.scale(36)
        iconList.selectionMode = ListSelectionModel.SINGLE_SELECTION

        emptyStateLabel.foreground = UIUtil.getLabelDisabledForeground()
        loadingLabel.foreground = UIUtil.getLabelDisabledForeground()

        add(buildTopPanel(), BorderLayout.NORTH)
        add(buildCenterPanel(), BorderLayout.CENTER)
        add(buildBottomPanel(), BorderLayout.SOUTH)

        wireListeners()
        wireKeyboardShortcuts()
        setBusy(true, "Loading Material Symbols…")
        browseController.warmAssets { result -> applyResults(result.entries, result.status); setBusy(false) }
    }

    override fun addNotify() {
        super.addNotify()
        SwingUtilities.invokeLater { searchField.requestFocusInWindow() }
    }

    private fun buildTopPanel(): JPanel = JBPanel<JBPanel<*>>(BorderLayout(JBUI.scale(0), JBUI.scale(8))).apply {
        isOpaque = false
        add(searchField, BorderLayout.NORTH)
        add(filterBar, BorderLayout.SOUTH)
    }

    private fun buildCenterPanel(): JPanel {
        listCard.apply {
            add(JBScrollPane(iconList).apply { border = JBUI.Borders.empty() }, "list")
            add(gridPanel, "grid")
            add(emptyStateLabel, "empty")
            add(loadingLabel, "loading")
        }
        return OnePixelSplitter(false, 0.58f).apply {
            firstComponent = listCard
            secondComponent = previewPanel
            dividerWidth = 1
        }
    }

    private fun buildBottomPanel(): JPanel = JBPanel<JBPanel<*>>(BorderLayout()).apply {
        isOpaque = false
        border = JBUI.Borders.emptyTop(10)
        add(JPanel(FlowLayout(FlowLayout.LEFT, JBUI.scale(6), 0)).apply {
            isOpaque = false
            add(statusLabel)
        }, BorderLayout.WEST)
        add(JPanel(FlowLayout(FlowLayout.RIGHT, JBUI.scale(6), 0)).apply {
            isOpaque = false
            importOnlyBtn.isFocusable = false
            importBtn.isFocusable = false
            add(importOnlyBtn)
            add(importBtn)
            add(insertBtn)
        }, BorderLayout.EAST)
    }

    private fun wireListeners() {
        searchField.addDocumentListener(object : DocumentListener {
            override fun insertUpdate(e: DocumentEvent) = scheduleSearch()
            override fun removeUpdate(e: DocumentEvent) = scheduleSearch()
            override fun changedUpdate(e: DocumentEvent) = scheduleSearch()
        })

        val filterChanged = {
            syncDisplayFilter()
            iconList.repaint()
            gridPanel.repaintGlyphs()
            refreshPreview()
        }
        filterBar.styleCombo.addActionListener { filterChanged() }
        filterBar.filledCheck.addActionListener { filterChanged() }
        filterBar.sizeSpinner.addChangeListener { filterChanged() }
        filterBar.refreshBtn.addActionListener { refreshIndex() }
        filterBar.gridToggle.addActionListener { toggleViewMode() }

        iconList.addListSelectionListener { e: ListSelectionEvent ->
            if (!e.valueIsAdjusting) onSelectionChanged(iconList.selectedValue)
        }
        gridPanel.onSelectionChanged = { entry -> onSelectionChanged(entry) }

        previewPanel.onCopyName = { copyToClipboard(selectedIcon()?.name?.let(::formatDisplayName)) }
        previewPanel.onCopyCode = { copyInsertCode() }

        insertBtn.addActionListener { insertAtCursor() }
        importBtn.addActionListener { importAndWire() }
        importOnlyBtn.addActionListener { importOnly() }

        searchField.textEditor.addKeyListener(object : java.awt.event.KeyAdapter() {
            override fun keyPressed(e: KeyEvent) {
                when (e.keyCode) {
                    KeyEvent.VK_DOWN -> {
                        if (listModel.size > 0 && !gridView) {
                            iconList.requestFocusInWindow()
                            if (iconList.selectedIndex < 0) iconList.selectedIndex = 0
                        }
                        e.consume()
                    }
                    KeyEvent.VK_ESCAPE -> {
                        searchField.text = ""
                        e.consume()
                    }
                }
            }
        })
    }

    private fun wireKeyboardShortcuts() {
        val enter = KeyStroke.getKeyStroke(KeyEvent.VK_ENTER, 0)
        getInputMap(JComponent.WHEN_ANCESTOR_OF_FOCUSED_COMPONENT).put(enter, "insertAtCursor")
        actionMap.put("insertAtCursor", object : AbstractAction() {
            override fun actionPerformed(e: ActionEvent) {
                if (!busy) insertAtCursor()
            }
        })
    }

    private fun toggleViewMode() {
        gridView = !gridView
        filterBar.gridToggle.text = if (gridView) "List" else "Grid"
        if (listModel.isEmpty) {
            showListCard(if (busy) "loading" else "empty")
            return
        }
        showListCard(if (gridView) "grid" else "list")
        if (gridView) {
            gridPanel.setEntries(listModelElements(), displayFilter)
            gridPanel.selectedEntry()?.let { onSelectionChanged(it) }
        }
    }

    private fun onSelectionChanged(entry: SymbolEntry?) {
        refreshPreview()
        updateActionButtons()
        entry?.let { selectionService.remember(it, displayFilter) }
    }

    private fun syncDisplayFilter() {
        displayFilter = currentFilter()
        listRenderer.filter = displayFilter
    }

    private fun currentFilter(): IconFilter = IconFilter(
        query = searchField.text,
        style = IconStyle.fromLabel(filterBar.styleCombo.selectedItem as? String ?: "Outlined"),
        filled = filterBar.filledCheck.isSelected,
        size = filterBar.sizeSpinner.value as Int,
    )

    private fun scheduleSearch() {
        searchTimer?.stop()
        searchTimer = Timer(250) { refreshList() }.also {
            it.isRepeats = false
            it.start()
        }
    }

    private fun showListCard(name: String) {
        (listCard.layout as CardLayout).show(listCard, name)
    }

    private fun updateActionButtons() {
        val hasSelection = selectedIcon() != null
        insertBtn.isEnabled = !busy && hasSelection
        importBtn.isEnabled = !busy && hasSelection
    }

    private fun refreshList() {
        syncDisplayFilter()
        browseController.search(currentFilter()) { result -> applyResults(result.entries, result.status) }
    }

    private fun applyResults(results: List<SymbolEntry>, status: String) {
        listModel.clear()
        results.forEach { listModel.addElement(it) }
        statusLabel.text = status
        when {
            results.isEmpty() -> {
                showListCard("empty")
                emptyStateLabel.text = if (searchField.text.isBlank()) {
                    "No symbols available — try Refresh"
                } else {
                    "No symbols match \"${searchField.text}\""
                }
                previewPanel.clear()
            }
            else -> {
                showListCard(if (gridView) "grid" else "list")
                if (gridView) {
                    gridPanel.setEntries(results, displayFilter)
                } else if (iconList.selectedIndex < 0) {
                    iconList.selectedIndex = 0
                }
                refreshPreview()
            }
        }
    }

    private fun refreshPreview() {
        val selected = selectedIcon()
        if (selected == null) {
            previewPanel.clear()
            return
        }
        val filter = displayFilter
        val glyph = fontService.glyph(selected.codepoint)
        val symbolFont = fontService.deriveFont(filter.style, filter.size.toFloat() * 2.5f, filter.filled)

        previewPanel.previewName.text = formatDisplayName(selected.name)
        previewPanel.previewMeta.text = buildString {
            append(filter.style.label)
            if (filter.filled) append(" · filled")
            append(" · ${filter.size}dp")
        }
        previewPanel.previewCode.text = "U+${selected.codepoint.uppercase()} · ${selected.name}"

        if (glyph != null && symbolFont != null) {
            previewPanel.previewGlyph.text = glyph
            previewPanel.previewGlyph.font = symbolFont
            previewPanel.previewGlyph.foreground = UIUtil.getLabelForeground()
        } else {
            previewPanel.previewGlyph.font = previewPanel.previewGlyph.font.deriveFont(Font.PLAIN, 12f)
            previewPanel.previewGlyph.text = "?"
            previewPanel.previewGlyph.foreground = UIUtil.getLabelDisabledForeground()
        }
    }

    private fun selectedIcon(): SymbolEntry? =
        if (gridView) gridPanel.selectedEntry() else iconList.selectedValue

    private fun insertAtCursor() {
        val icon = selectedIcon() ?: return
        val filter = currentFilter()
        val code = projectService.insertCode(icon.name, filter.style, filter.filled, filter.size)
        val editor = FileEditorManager.getInstance(project).selectedTextEditor
        if (editor == null) {
            Messages.showWarningDialog(project, "Open a Kotlin file to insert the icon.", "IconWire")
            return
        }
        WriteCommandAction.runWriteCommandAction(project) {
            projectService.insertAtCursor(editor, code)
        }
        statusLabel.text = "Inserted $code"
    }

    private fun importOnly(onComplete: (Boolean) -> Unit = {}) {
        val icon = selectedIcon() ?: return onComplete(false)
        val filter = currentFilter()
        setBusy(true, "Installing font & AppIcons…")
        cliService.import(icon.name, filter.style.label.lowercase(), filter.filled, filter.size)
            .thenAccept { result ->
                ApplicationManager.getApplication().invokeLater {
                    if (result.success) {
                        refreshProjectAssets()
                        statusLabel.text = "Installed ${icon.name} + AppIcons"
                        setBusy(false)
                        onComplete(true)
                    } else {
                        fallbackFontInstall(filter, result.output, onComplete)
                    }
                }
            }
    }

    private fun fallbackFontInstall(filter: IconFilter, cliError: String, onComplete: (Boolean) -> Unit) {
        ApplicationManager.getApplication().executeOnPooledThread {
            val file = projectService.importFont(filter.style)
            ApplicationManager.getApplication().invokeLater {
                statusLabel.text = if (file != null) {
                    refreshProjectAssets()
                    "Installed ${file.name} (font only — CLI: $cliError)"
                } else {
                    "Install failed: $cliError"
                }
                setBusy(false)
                onComplete(file != null)
            }
        }
    }

    private fun refreshProjectAssets() {
        LocalFileSystem.getInstance().refreshAndFindFileByPath(projectService.findFontDir().absolutePath)
        LocalFileSystem.getInstance().refreshAndFindFileByPath(projectService.findAppIconsFile().absolutePath)
    }

    private fun importAndWire() {
        if (selectedIcon() == null) {
            Messages.showWarningDialog(project, "Select a symbol first.", "IconWire")
            return
        }
        importOnly { if (it) insertAtCursor() }
    }

    private fun refreshIndex() {
        setBusy(true, "Downloading font + codepoints…")
        browseController.refreshIndex { result ->
            applyResults(result.entries, result.status)
            setBusy(false)
        }
    }

    private fun copyToClipboard(text: String?) {
        if (text.isNullOrBlank()) return
        CopyPasteManager.getInstance().setContents(StringSelection(text))
        statusLabel.text = "Copied to clipboard"
    }

    private fun copyInsertCode() {
        val icon = selectedIcon() ?: return
        val filter = currentFilter()
        copyToClipboard(projectService.insertCode(icon.name, filter.style, filter.filled, filter.size))
    }

    private fun setBusy(value: Boolean, message: String? = null) {
        busy = value
        searchField.isEnabled = !value
        filterBar.styleCombo.isEnabled = !value
        filterBar.filledCheck.isEnabled = !value
        filterBar.sizeSpinner.isEnabled = !value
        filterBar.refreshBtn.isEnabled = !value
        filterBar.gridToggle.isEnabled = !value
        iconList.isEnabled = !value
        updateActionButtons()
        importOnlyBtn.isEnabled = !value
        message?.let { statusLabel.text = it }
    }

    private fun resolveDefaultStyle(): String {
        val tomlStyle = projectService.projectConfig().defaultStyle?.lowercase()
        return when (tomlStyle) {
            "rounded" -> "Rounded"
            "sharp" -> "Sharp"
            "outlined" -> "Outlined"
            else -> settings.defaultStyle
        }
    }

    private fun listModelElements(): List<SymbolEntry> =
        (0 until listModel.size).map { listModel.getElementAt(it) }

    private fun formatDisplayName(name: String): String =
        name.split('_').joinToString(" ") { word -> StringUtil.capitalize(word) }

    private class SymbolListRenderer : DefaultListCellRenderer() {
        var filter: IconFilter = IconFilter()
        private val fontService = SymbolFontService.getInstance()

        override fun getListCellRendererComponent(
            list: JList<*>?,
            value: Any?,
            index: Int,
            isSelected: Boolean,
            cellHasFocus: Boolean,
        ): Component {
            super.getListCellRendererComponent(list, value, index, isSelected, cellHasFocus)
            border = JBUI.Borders.empty(4, 8)
            if (value is SymbolEntry) {
                val glyph = fontService.glyph(value.codepoint)
                val symbolFont = fontService.deriveFont(filter.style, 18f, filter.filled)
                val displayName = value.name.split('_').joinToString(" ") { StringUtil.capitalize(it) }
                text = if (glyph != null) "  $glyph   $displayName" else displayName
                font = symbolFont ?: font.deriveFont(Font.PLAIN, 13f)
            }
            return this
        }
    }
}