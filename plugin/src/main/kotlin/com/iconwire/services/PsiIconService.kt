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
    val element: PsiElement,
    val matchText: String,
)

@Service(Service.Level.PROJECT)
class PsiIconService(private val project: Project) {
    companion object {
        private val ICONS_REGEX =
            Regex("""Icons\.(Default|Filled|Outlined|Rounded|Sharp|TwoTone)\.([A-Z][a-zA-Z0-9]*)""")
        private val FQN_REGEX =
            Regex("""androidx\.compose\.material\.icons\.(filled|outlined|rounded|sharp|twotone)\.([A-Z][a-zA-Z0-9]*)""")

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

    fun insertAtCursor(editor: Editor, code: String, appIconsPackage: String?) {
        val document = editor.document
        val offset = editor.caretModel.offset
        document.insertString(offset, code)

        if (appIconsPackage != null && code.startsWith("AppIcons.")) {
            addImportIfMissing(editor, "$appIconsPackage.AppIcons")
        }
    }

    fun replaceElement(reference: IconPsiReference, replacement: String) {
        val document = com.intellij.psi.PsiDocumentManager.getInstance(project)
            .getDocument(reference.element.containingFile) ?: return
        val range = reference.element.textRange
        document.replaceString(range.startOffset, range.endOffset, replacement)
        com.intellij.psi.PsiDocumentManager.getInstance(project).commitDocument(document)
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
            val style = match.groupValues[1]
            val composeName = match.groupValues[2]
            return IconPsiReference(
                composeName = composeName,
                style = style,
                filled = style == "Filled",
                element = element,
                matchText = match.value,
            )
        }

        FQN_REGEX.find(text)?.let { match ->
            val pkgStyle = match.groupValues[1]
            val composeName = match.groupValues[2]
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
                element = element,
                matchText = match.value,
            )
        }
        return null
    }
}