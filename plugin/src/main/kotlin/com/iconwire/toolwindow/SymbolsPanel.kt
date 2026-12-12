package com.iconwire.toolwindow

import com.google.gson.Gson
import com.iconwire.model.IconFilter
import com.iconwire.model.SymbolEntry
import com.iconwire.toolwindow.symbols.BrowserView
import com.iconwire.toolwindow.symbols.SymbolBrowserView
import com.iconwire.toolwindow.symbols.CollectionTab
import com.iconwire.services.CliService
import com.iconwire.services.ProjectService
import com.iconwire.settings.IconWireSettings
import com.iconwire.toolwindow.symbols.SymbolBrowseController
import com.iconwire.toolwindow.symbols.SymbolFilterBar
import com.iconwire.ui.SymbolGridPanel
import com.iconwire.toolwindow.symbols.GlyphLoader
import com.intellij.openapi.application.ApplicationManager
import com.intellij.openapi.command.WriteCommandAction
import com.intellij.openapi.fileEditor.FileEditorManager
import com.intellij.openapi.ide.CopyPasteManager
import com.intellij.openapi.project.Project
import com.intellij.openapi.ui.Messages
import com.intellij.openapi.util.text.StringUtil
import com.intellij.openapi.vfs.LocalFileSystem
import com.intellij.ui.components.JBPanel
import java.awt.BorderLayout
import java.awt.datatransfer.StringSelection
import java.awt.event.ActionEvent
import java.awt.event.KeyEvent
import javax.swing.AbstractAction
import javax.swing.JComponent
import javax.swing.KeyStroke
import javax.swing.SwingUtilities
import javax.swing.Timer
import javax.swing.event.DocumentEvent
import javax.swing.event.DocumentListener

class SymbolsPanel(private val project: Project) : JBPanel<SymbolsPanel>(BorderLayout()) {
    private var searchRevision = 0
    private var previewRevision = 0
    private val projectService = ProjectService.getInstance(project)
    private val cliService = CliService.getInstance(project)
    private val settings = IconWireSettings.getInstance()
    private val browseController = SymbolBrowseController()

    private val filterBar = SymbolFilterBar(
        defaultStyle = resolveDefaultStyle(),
        defaultSize = projectService.projectConfig().defaultSize ?: settings.defaultSize,
        preferFilled = settings.preferFilled,
    )
    private val preferences get() = settings.state
    private val glyphs: GlyphLoader = GlyphLoader(project, cliService, ::currentFilter)
    private val gridPanel = SymbolGridPanel(glyphs::glyph)
    private val grid = gridPanel.grid
    internal val browser = SymbolBrowserView(filterBar, gridPanel)
    private val searchField = browser.search.textEditor
    private val statusLabel = browser.status
    private val previewPanel = browser.preview
    private val insertBtn = previewPanel.insert
    private var entries = emptyList<SymbolEntry>()
    private var busy = false
    private var appliedQuery = ""
    private var catalogAvailable = false
    private val restoreStatus = Timer(2800) { statusLabel.text = "" }.apply { isRepeats = false }
    private val searchTimer = Timer(100) { refreshList() }.apply { isRepeats = false }
    private val previewTimer = Timer(75) { resolvePreview() }.apply { isRepeats = false }
    private var searchPending = false
    private var focusResults = false

    init {
        glyphs.attach(grid)
        glyphs.onLoaded = { previewPanel.previewGlyph.icon = selectedIcon()?.let { glyphs.glyph(it, 28) } }
        glyphs.onError = { statusLabel.text = "Check the CLI and refresh symbols" }
        gridPanel.view = BrowserView.entries.firstOrNull { it.name == preferences.browserView } ?: BrowserView.COMPACT
        filterBar.view = gridPanel.view
        add(browser, BorderLayout.CENTER)
        wireListeners()
        setBusy(true, "Loading symbols…")
        browseController.warmAssets {
            if (!project.isDisposed) refreshList()
        }
    }

    private fun wireListeners() {
        searchField.document.addDocumentListener(object : DocumentListener {
            override fun insertUpdate(e: DocumentEvent) = scheduleSearch()
            override fun removeUpdate(e: DocumentEvent) = scheduleSearch()
            override fun changedUpdate(e: DocumentEvent) = scheduleSearch()
        })
        browser.onTab = {
            grid.clearSelection()
            showEntries()
        }
        filterBar.onVariant = ::changeVariant
        filterBar.onRefresh = {
            searchTimer.stop()
            setBusy(true, "Refreshing symbols…")
            refreshList(refresh = true)
        }
        filterBar.onView = {
            preferences.browserView = it.name
            gridPanel.view = it
        }
        gridPanel.onViewportChanged = { glyphs.schedule() }
        gridPanel.onInsert = { insertSelection() }
        grid.addListSelectionListener {
            if (!it.valueIsAdjusting) {
                refreshPreview()
                if (grid.selectedIndex >= 0) SwingUtilities.invokeLater {
                    if (grid.selectedIndex >= 0 && grid.hasFocus()) grid.ensureIndexIsVisible(grid.selectedIndex)
                }
            }
        }
        previewPanel.copy.addActionListener { copyInsertCode() }
        previewPanel.favorite.addActionListener {
            val name = selectedIcon()?.name ?: return@addActionListener
            preferences.favorites = if (name in preferences.favorites) preferences.favorites - name
                else listOf(name) + preferences.favorites
            previewPanel.showFavorite(name in preferences.favorites)
            if (browser.tab == CollectionTab.FAVORITES) showEntries()
        }
        previewPanel.close.addActionListener { closePreview() }
        previewPanel.onInsert = { insertSelection() }
        previewPanel.onImport = { if (!busy && !searchPending) importOnly() }
        previewPanel.onCopyName = { copyToClipboard(selectedIcon()?.name) }
        fun bind(component: JComponent, key: KeyStroke, action: () -> Unit) {
            component.getInputMap(JComponent.WHEN_FOCUSED).put(key, key)
            component.actionMap.put(key, object : AbstractAction() {
                override fun actionPerformed(e: ActionEvent) = action()
            })
        }
        for (key in listOf(KeyEvent.VK_DOWN, KeyEvent.VK_ENTER)) {
            bind(searchField, KeyStroke.getKeyStroke(key, 0)) {
                if (searchPending) focusResults = true else focusGrid()
            }
        }
        bind(searchField, KeyStroke.getKeyStroke(KeyEvent.VK_ESCAPE, 0)) {
            if (searchField.text.isEmpty()) closePreview() else searchField.text = ""
        }
        bind(grid, KeyStroke.getKeyStroke(KeyEvent.VK_ENTER, 0)) { insertSelection() }
        bind(grid, KeyStroke.getKeyStroke(KeyEvent.VK_ESCAPE, 0)) { closePreview() }
        bind(grid, KeyStroke.getKeyStroke('/')) { searchField.requestFocusInWindow() }
    }

    private fun focusGrid() {
        if (grid.model.size == 0 || busy) return
        grid.requestFocusInWindow()
        if (grid.selectedIndex < 0) grid.selectedIndex = 0
        grid.ensureIndexIsVisible(grid.selectedIndex)
    }

    private fun closePreview() {
        if (busy) return
        grid.clearSelection()
        searchField.requestFocusInWindow()
    }

    private fun currentFilter(): IconFilter = IconFilter(
        query = searchField.text,
        style = filterBar.style,
        filled = filterBar.fill.isSelected,
        size = filterBar.sizeDp,
    )

    private fun scheduleSearch() {
        searchRevision++
        focusResults = false
        searchPending = true
        updateActionButtons()
        searchTimer.restart()
    }

    private fun refreshList(refresh: Boolean = false) {
        val revision = ++searchRevision
        val query = searchField.text
        browseController.search(query, refresh) { results, total ->
            if (revision != searchRevision || project.isDisposed) return@search
            searchPending = false
            if (query != appliedQuery) grid.clearSelection()
            if (refresh) changeVariant()
            entries = results
            appliedQuery = query
            catalogAvailable = total > 0
            showEntries()
            setBusy(false)
            if (focusResults && searchField.hasFocus()) focusGrid()
            focusResults = false
        }
    }

    private fun showEntries() {
        val searching = appliedQuery.isNotBlank()
        val visible = browser.tab.filter(entries, searching, preferences.favorites, preferences.recent)
        browser.showCount(visible.size)
        grid.emptyText.text = when {
            !catalogAvailable -> "Use Refresh in the title bar"
            searching -> "No matching symbols"
            else -> browser.tab.empty
        }
        restoreStatus.stop()
        statusLabel.text = ""
        gridPanel.setEntries(visible, appliedQuery, selectedIcon())
        glyphs.schedule()
    }

    private fun changeVariant() {
        glyphs.invalidate()
        refreshPreview()
    }

    private fun refreshPreview() {
        previewRevision++
        previewTimer.stop()
        val selected = selectedIcon()
        previewPanel.isVisible = selected != null
        updateActionButtons()
        if (selected == null) return
        previewPanel.previewName.text = formatDisplayName(selected.name)
        previewPanel.previewName.toolTipText = "${selected.name} · U+${selected.codepoint.uppercase()}"
        previewPanel.previewGlyph.icon = glyphs.glyph(selected, 28)
        previewPanel.showFavorite(selected.name in preferences.favorites)
        previewPanel.previewCode.text = "Checking project…"
        previewPanel.previewCode.toolTipText = null
        previewPanel.copy.isEnabled = false
        insertBtn.toolTipText = null
        insertBtn.action.putValue(javax.swing.Action.NAME, "Insert Icon")
        previewTimer.restart()
        glyphs.schedule()
    }

    private fun resolvePreview() {
        val revision = previewRevision
        val selected = selectedIcon() ?: return
        if (project.isDisposed) return
        resolve(selected, currentFilter()) { resolved, error ->
            if (revision != previewRevision) return@resolve
            previewPanel.previewCode.text = resolved?.code ?: "Preview unavailable"
            previewPanel.previewCode.toolTipText = resolved?.let { "${it.code} · ${it.file}" } ?: error
            previewPanel.copy.isEnabled = resolved != null
            insertBtn.action.putValue(javax.swing.Action.NAME, if (resolved?.exists == false) "Add and Insert" else "Insert Icon")
            insertBtn.toolTipText = resolved?.file
        }
    }

    override fun addNotify() {
        super.addNotify()
        SwingUtilities.invokeLater { if (isShowing) glyphs.schedule() }
    }

    private fun selectedIcon(): SymbolEntry? = grid.selectedValue

    private fun updateActionButtons() {
        val enabled = !busy && !searchPending && selectedIcon() != null
        insertBtn.isEnabled = enabled
        previewPanel.favorite.isEnabled = enabled
        previewPanel.close.isEnabled = !busy
        grid.isEnabled = !busy && !searchPending
        browser.actionsEnabled = !busy && !searchPending
    }

    fun insertSelection(): Boolean {
        if (busy || searchPending || selectedIcon() == null) return false
        insertAtCursor()
        return true
    }

    private fun insertAtCursor() {
        val icon = selectedIcon() ?: return
        val filter = currentFilter()
        val editor = FileEditorManager.getInstance(project).selectedTextEditor
        val file = editor?.let { com.intellij.openapi.fileEditor.FileDocumentManager.getInstance().getFile(it.document) }
        if (editor == null || file?.extension != "kt" || editor.isViewer || !editor.document.isWritable || editor.caretModel.caretCount != 1) {
            Messages.showWarningDialog(project, "Choose one insertion point in a writable Kotlin file.", "IconWire")
            return
        }
        val document = editor.document
        fun snapshot() = InsertionTarget(
            document.modificationStamp, editor.caretModel.offset,
            editor.selectionModel.selectionStart, editor.selectionModel.selectionEnd,
            selectedIcon(), currentFilter(),
        )
        val target = snapshot()
        fun current() = !project.isDisposed && !editor.isDisposed && file.isValid &&
            FileEditorManager.getInstance(project).selectedTextEditor === editor &&
            editor.document === document && document.isWritable && !editor.isViewer && editor.caretModel.caretCount == 1 &&
            target == snapshot()

        fun insert(resolved: ResolvedSymbol) {
            val code = resolved.code
            if (!current()) {
                statusLabel.text = "Target changed. Choose the insertion point again."
                return
            }
            WriteCommandAction.runWriteCommandAction(project) {
                if (target.start != target.end) {
                    document.deleteString(target.start, target.end)
                    editor.caretModel.moveToOffset(target.start)
                }
                projectService.insertAtCursor(editor, code, resolved.importLine?.removePrefix("import ")?.substringBeforeLast('.'))
            }
            preferences.recent = (listOf(icon.name) + preferences.recent).distinct().take(12)
            if (browser.tab == CollectionTab.RECENT) showEntries()
            statusLabel.text = "Inserted $code"
            restoreStatus.restart()
        }

        setBusy(true, "Checking ${icon.name}…")
        resolve(icon, filter) { resolved, error ->
            setBusy(false)
            when {
                !current() -> statusLabel.text = "Target changed. Choose the insertion point again."
                resolved == null -> importFailed(error) {}
                resolved.exists -> insert(resolved)
                else -> importOnly { success ->
                    if (success) {
                        if (java.io.File(resolved.file).isFile) insert(resolved)
                        else statusLabel.text = "Could not find the generated file. Check the project configuration."
                    }
                }
            }
        }
    }

    private fun resolve(icon: SymbolEntry, filter: IconFilter, complete: (ResolvedSymbol?, String) -> Unit) {
        val args = mutableListOf(
            "resolve", icon.name, "--json", "--style", filter.style.label.lowercase(),
            "--size", filter.size.toString(),
        )
        if (filter.filled) args.add("--filled")
        cliService.runAsync(*args.toTypedArray()).thenAccept { result ->
            ApplicationManager.getApplication().invokeLater {
                if (project.isDisposed) return@invokeLater
                val resolved = runCatching {
                    check(result.success)
                    Gson().fromJson(result.stdout, ResolvedSymbol::class.java)
                }.getOrNull()
                complete(resolved, result.output)
            }
        }
    }

    private data class ResolvedSymbol(
        val code: String, val exists: Boolean, val file: String,
        @com.google.gson.annotations.SerializedName("import") val importLine: String?,
    )

    private fun importOnly(onComplete: (Boolean) -> Unit = {}) {
        val icon = selectedIcon() ?: return onComplete(false)
        val filter = currentFilter()
        setBusy(true, "Importing ${icon.name}…")
        cliService.import(icon.name, filter.style.label.lowercase(), filter.filled, filter.size)
            .thenAccept { result ->
                ApplicationManager.getApplication().invokeLater {
                    if (project.isDisposed) return@invokeLater
                    if (result.success) {
                        refreshProjectAssets()
                        statusLabel.text = "Imported ${icon.name}"
                        setBusy(false)
                        refreshPreview()
                        onComplete(true)
                    } else {
                        importFailed(result.output, onComplete)
                    }
                }
            }
    }

    private fun importFailed(cliError: String, onComplete: (Boolean) -> Unit) {
        statusLabel.text = "Import failed"
        Messages.showErrorDialog(project, cliError, "IconWire Import Failed")
        setBusy(false)
        onComplete(false)
    }

    private fun refreshProjectAssets() {
        LocalFileSystem.getInstance().refreshAndFindFileByPath(projectService.findDrawableDir().absolutePath)
        LocalFileSystem.getInstance().refreshAndFindFileByPath(projectService.findFontDir().absolutePath)
        LocalFileSystem.getInstance().refreshAndFindFileByPath(projectService.findIconsDir().absolutePath)
    }

    private fun copyToClipboard(text: String?) {
        if (text.isNullOrBlank()) return
        CopyPasteManager.getInstance().setContents(StringSelection(text))
        statusLabel.text = "Copied to clipboard"
        restoreStatus.restart()
    }

    private fun copyInsertCode() {
        if (previewPanel.copy.isEnabled) copyToClipboard(previewPanel.previewCode.text)
    }

    private fun setBusy(value: Boolean, message: String? = null) {
        busy = value
        browser.lock(value)
        updateActionButtons()
        message?.let {
            restoreStatus.stop()
            statusLabel.text = it
        }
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

    private fun formatDisplayName(name: String): String =
        name.split('_').joinToString(" ") { word -> StringUtil.capitalize(word) }

}

/** State which must still match when the asynchronous import returns. */
internal data class InsertionTarget(
    val stamp: Long,
    val offset: Int,
    val start: Int,
    val end: Int,
    val icon: SymbolEntry?,
    val filter: IconFilter,
)
