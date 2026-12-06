package com.kaptonia.eravon.app

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class VersionTest {
    private fun of(product: String, build: Int): String = System.getProperty("eravon.androidVersion.$product.$build") ?: error("the build script gave no version for $product build $build")

    @Test
    fun build_one_is_the_product_version_itself() {
        assertEquals("10201 0.1.2", of("0.1.2", 1))
    }

    @Test
    fun a_later_build_names_its_number_and_outranks_the_released_package() {
        assertEquals("10202 0.1.2 (2)", of("0.1.2", 2))
        assertEquals("10299 0.1.2 (99)", of("0.1.2", 99))
        assertTrue(of("0.1.2", 2).substringBefore(' ').toInt() > 102)
    }

    @Test
    fun the_next_product_version_starts_above_every_build_of_this_one() {
        assertEquals("10301 0.1.3", of("0.1.3", 1))
        assertTrue(of("0.1.3", 1).substringBefore(' ').toInt() > of("0.1.2", 99).substringBefore(' ').toInt())
    }

    @Test
    fun a_build_number_outside_one_to_ninety_nine_is_refused_by_name() {
        for (b in listOf(0, 100)) {
            val got = of("0.1.2", b)
            assertTrue(got, got.startsWith("refused: ") && got.contains("1 to 99") && got.contains("$b"))
        }
    }
}
