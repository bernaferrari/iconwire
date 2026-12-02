package com.iconwire.services

import com.intellij.openapi.components.Service
import com.intellij.openapi.editor.Editor
import com.intellij.openapi.project.Project
import com.intellij.psi.PsiElement
import com.intellij.psi.util.PsiTreeUtil
import org.jetbrains.kotlin.psi.KtDotQualifiedExpression
import org.jetbrains.kotlin.psi.KtFile


data class IconPsiReference(
    val composeName: String,
    val style: String,
    val filled: Boolean,
    val autoMirrored: Boolean,
    val element: PsiElement,
    val matchText: String,
)

@Service(Service.Level.PROJECT)
class PsiIconService(private val project: Project) {
    companion object {
        private val ICONS_REGEX =
            Regex("""Icons\.(?:(AutoMirrored)\.)?(Default|Filled|Outlined|Rounded|Sharp|TwoTone)\.([A-Z][a-zA-Z0-9]*)""")
        private val FQN_REGEX =
            Regex("""androidx\.compose\.material\.icons\.(?:(automirrored)\.)?(filled|outlined|rounded|sharp|twotone)\.([A-Z][a-zA-Z0-9]*)""")

        fun getInstance(project: Project): PsiIconService =
            project.getService(PsiIconService::class.java)
    }

    fun findIconAtCaret(editor: Editor): IconPsiReference? {
        val ktFile = com.intellij.psi.PsiDocumentManager.getInstance(project)
            .getPsiFile(editor.document) as? KtFile ?: return null
        val offset = editor.caretModel.offset

        PsiTreeUtil.findElementOfClassAtOffset(ktFile, offset, KtDotQualifiedExpression::class.java, false)
            ?.let { return referenceFromText(it, it.text) }

        val leaf = ktFile.findElementAt(offset) ?: return null
        var current: PsiElement? = leaf
        while (current != null) {
            if (current is KtDotQualifiedExpression) {
                referenceFromText(current, current.text)?.let { return it }
            }
            current = current.parent
        }
        return null
    }

    fun insertAtCursor(editor: Editor, code: String, iconsPackage: String?) {
        val document = editor.document
        val offset = editor.caretModel.offset
        document.insertString(offset, code)

        // Generated icons are top-level declarations, one per file, named like the reference.
        val name = Regex("^[A-Za-z_][A-Za-z0-9_]*").find(code)?.value
        val filePackage = Regex("^package\\s+([\\w.]+)", RegexOption.MULTILINE).find(document.text)?.groupValues?.get(1)
        if (iconsPackage != null && name != null && !code.startsWith("painterResource(") && filePackage != iconsPackage) {
            addImportIfMissing(editor, "$iconsPackage.$name")
        }
    }

    private fun addImportIfMissing(editor: Editor, fqName: String) {
        val importLine = "import $fqName"
        val text = editor.document.text
        if (text.contains(importLine)) return

        val pkgMatch = Regex("^package\\s+.+$", RegexOption.MULTILINE).find(text)
        val insertAt = if (pkgMatch != null) {
            text.indexOf('\n', pkgMatch.range.last).let { if (it < 0) text.length else it + 1 }
        } else {
            0
        }
        editor.document.insertString(insertAt, "$importLine\n")
        com.intellij.psi.PsiDocumentManager.getInstance(project).commitDocument(editor.document)
    }

    private fun referenceFromText(element: PsiElement, text: String): IconPsiReference? {
        ICONS_REGEX.find(text)?.let { match ->
            val autoMirrored = match.groupValues[1].isNotEmpty()
            val style = match.groupValues[2]
            val composeName = match.groupValues[3]
            return IconPsiReference(
                composeName = composeName,
                style = style,
                filled = style == "Filled",
                autoMirrored = autoMirrored,
                element = element,
                matchText = match.value,
            )
        }

        FQN_REGEX.find(text)?.let { match ->
            val autoMirrored = match.groupValues[1].isNotEmpty()
            val pkgStyle = match.groupValues[2]
            val composeName = match.groupValues[3]
            val style = when (pkgStyle.lowercase()) {
                "filled" -> "Filled"
                "outlined" -> "Outlined"
                "rounded" -> "Rounded"
                "sharp" -> "Sharp"
                "twotone" -> "TwoTone"
                else -> "Default"
            }
            return IconPsiReference(
                composeName = composeName,
                style = style,
                filled = style == "Filled",
                autoMirrored = autoMirrored,
                element = element,
                matchText = match.value,
            )
        }
        return null
    }
}
