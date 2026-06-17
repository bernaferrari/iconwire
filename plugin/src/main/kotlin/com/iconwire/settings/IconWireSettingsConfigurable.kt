package com.iconwire.settings

import com.iconwire.services.CliResult
import com.iconwire.services.CliService
import com.iconwire.util.CliOutput
import com.intellij.openapi.fileChooser.FileChooserDescriptorFactory
import com.intellij.openapi.options.Configurable
import com.intellij.openapi.project.ProjectManager
import com.intellij.openapi.ui.Messages
import com.intellij.openapi.ui.TextFieldWithBrowseButton
import com.intellij.ui.TitledSeparator
import com.intellij.ui.components.JBCheckBox
import com.intellij.ui.components.JBLabel
import com.intellij.ui.components.JBTextField
import com.intellij.util.ui.FormBuilder
import com.intellij.util.ui.JBUI
import java.io.File
import javax.swing.JButton
import javax.swing.JComboBox
import javax.swing.JComponent
import javax.swing.JPanel

class IconWireSettingsConfigurable : Configurable {
    private var panel: JPanel? = null
    private var cliPathField: TextFieldWithBrowseButton? = null
    private var styleCombo: JComboBox<String>? = null
    private var sizeField: JBTextField? = null
    private var namingField: JBTextField? = null
    private var filledCheck: JBCheckBox? = null
    private var appIconsCheck: JBCheckBox? = null

    override fun getDisplayName(): String = "IconWire"

    override fun createComponent(): JComponent {
        cliPathField = TextFieldWithBrowseButton().apply {
            addBrowseFolderListener(
                "Select iconwire CLI",
                "Path to the iconwire binary used for scan, replace, and migrate.",
                null,
                FileChooserDescriptorFactory.createSingleFileDescriptor(),
            )
        }
        styleCombo = JComboBox(arrayOf("Outlined", "Rounded", "Sharp"))
        sizeField = JBTextField()
        namingField = JBTextField()
        filledCheck = JBCheckBox("Prefer filled variant in preview and insert")
        appIconsCheck = JBCheckBox("Generate AppIcons.kt on import/migrate")

        val cliHint = JBLabel(
            "<html><body style='color:#808080'>" +
                "Install: <code>cd cli && cargo install --path .</code><br>" +
                "Auto-detects <code>~/.cargo/bin/iconwire</code> and sibling <code>cli/target/</code> builds.</body></html>",
        )
        val projectHint = JBLabel(
            "<html><body style='color:#808080'>" +
                "Module, paths, <code>output_mode</code>, and <code>icon_mappings</code> are in " +
                "<code>iconwire.toml</code> at the project root.</body></html>",
        )

        val testBtn = JButton("Test CLI Connection").apply {
            addActionListener { testCli() }
        }

        panel = FormBuilder.createFormBuilder()
            .addComponent(TitledSeparator("CLI"))
            .addLabeledComponent("Binary path:", cliPathField!!)
            .addComponent(cliHint)
            .addComponent(testBtn)
            .addComponent(TitledSeparator("Tool Window Defaults"))
            .addLabeledComponent("Style:", styleCombo!!)
            .addLabeledComponent("Size (dp):", sizeField!!)
            .addLabeledComponent("Drawable naming:", namingField!!)
            .addComponent(filledCheck!!)
            .addComponent(TitledSeparator("Migration"))
            .addComponent(appIconsCheck!!)
            .addComponent(projectHint)
            .addComponentFillVertically(JPanel(), 0)
            .panel.apply {
                border = JBUI.Borders.empty(8, 16)
            }

        reset()
        return panel!!
    }

    private fun testCli() {
        val path = cliPathField?.text?.trim().orEmpty()
        val project = ProjectManager.getInstance().openProjects.firstOrNull()
        val resolved = if (project != null) {
            CliService.getInstance(project).resolveCliPath(path, project.basePath)
        } else {
            CliService.getInstance(ProjectManager.getInstance().defaultProject)
                .resolveCliPath(path, null)
        }

        if (path.isNotBlank()) {
            val file = File(path)
            if (!file.isFile || !file.canExecute()) {
                Messages.showErrorDialog("File not found or not executable:\n$path", "IconWire CLI")
                return
            }
        }

        Thread {
            val result = if (project != null) {
                CliService.getInstance(project).testCli()
            } else {
                CliResult(-1, "", "Open a project to test the CLI.")
            }
            com.intellij.openapi.application.ApplicationManager.getApplication().invokeLater {
                if (result.success) {
                    Messages.showInfoMessage(
                        "Connected to iconwire at:\n$resolved\n\n${CliOutput.clean(result.output)}",
                        "IconWire CLI",
                    )
                } else {
                    Messages.showErrorDialog(
                        "Could not run iconwire at:\n$resolved\n\n${CliOutput.clean(result.output)}",
                        "IconWire CLI",
                    )
                }
            }
        }.start()
    }

    override fun isModified(): Boolean {
        val s = IconWireSettings.getInstance()
        return cliPathField?.text != s.cliPath ||
            styleCombo?.selectedItem != s.defaultStyle ||
            sizeField?.text?.toIntOrNull() != s.defaultSize ||
            namingField?.text != s.namingTemplate ||
            filledCheck?.isSelected != s.preferFilled ||
            appIconsCheck?.isSelected != s.generateAppIcons
    }

    override fun apply() {
        val s = IconWireSettings.getInstance()
        s.cliPath = cliPathField?.text?.trim() ?: ""
        s.defaultStyle = styleCombo?.selectedItem as? String ?: "Outlined"
        s.defaultSize = sizeField?.text?.toIntOrNull()?.coerceIn(20, 48) ?: 24
        s.namingTemplate = namingField?.text?.trim()?.ifBlank { s.namingTemplate } ?: s.namingTemplate
        s.preferFilled = filledCheck?.isSelected ?: false
        s.generateAppIcons = appIconsCheck?.isSelected ?: true
    }

    override fun reset() {
        val s = IconWireSettings.getInstance()
        cliPathField?.text = s.cliPath
        styleCombo?.selectedItem = s.defaultStyle
        sizeField?.text = s.defaultSize.toString()
        namingField?.text = s.namingTemplate
        filledCheck?.isSelected = s.preferFilled
        appIconsCheck?.isSelected = s.generateAppIcons
    }
}