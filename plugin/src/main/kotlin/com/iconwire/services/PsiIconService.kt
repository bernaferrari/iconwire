package com.iconwire.services

import com.intellij.openapi.components.Service
import com.intellij.openapi.editor.Editor
import com.intellij.openapi.project.Project
import com.intellij.psi.PsiElement
import com.intellij.psi.util.PsiTreeUtil
import org.jetbrains.kotlin.psi.KtDotQualifiedExpression
import org.jetbrains.kotlin.psi.KtFile
import com.iconwire.util.IconReferences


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
        if (iconsPackage != null && name != null && !code.startsWith("painterResource(") &&
            IconReferences.packageOf(document.text) != iconsPackage
        ) {
            addImportIfMissing(editor, "$iconsPackage.$name")
        }
    }

    private fun addImportIfMissing(editor: Editor, fqName: String) {
        val (offset, line) = IconReferences.importInsertion(editor.document.text, fqName) ?: return
        editor.document.insertString(offset, line)
        com.intellij.psi.PsiDocumentManager.getInstance(project).commitDocument(editor.document)
    }

    private fun referenceFromText(element: PsiElement, text: String): IconPsiReference? =
        IconReferences.parse(text)?.let {
            IconPsiReference(it.composeName, it.style, it.filled, it.autoMirrored, element, it.matchText)
        }
}
