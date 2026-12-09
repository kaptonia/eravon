package com.kaptonia.eravon.app

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class SealedTest {
    @Test
    fun the_sealed_files_handed_on_are_the_full_paths_the_library_wrote() {
        val dir = kotlin.io.path.createTempDirectory("sealed").toFile()
        val kit = java.io.File(dir, "kit").apply { mkdirs() }
        val made = listOf(java.io.File(dir, "manifest.json.age"), java.io.File(kit, "a.pdf.age"))
        made.forEach { it.writeText(it.name) }
        val handed = sealedFiles(made.map { it.path })
        assertEquals(made.map { it.path }, handed.map { it.path })
        assertTrue(handed.all { it.isFile && it.readText() == it.name })
        dir.deleteRecursively()
    }
}
