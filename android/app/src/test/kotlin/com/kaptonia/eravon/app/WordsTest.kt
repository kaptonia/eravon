package com.kaptonia.eravon.app

import org.junit.Assert.assertEquals
import org.junit.Test

class WordsTest {
    @Test
    fun an_amount_or_a_passcode_typed_in_arabic_digits_is_taken() {
        assertEquals("victim: a buyer in Egypt whose keyboard writes ١٢٫٥", "12.5", asDigits("١٢٫٥"))
        assertEquals("48261537", asDigits("۴۸۲۶۱۵۳۷"))
        assertEquals("a1.b", asDigits("a1.b"))
    }

    @Test
    fun a_value_in_an_arabic_sentence_reads_its_own_way_and_a_count_stays_in_order() {
        assertEquals("\u20680x12…ab\u2069", Words.apart("ar", "0x12…ab"))
        assertEquals("victim: a buyer who reads step 1 of 4 as 4 of 1", "4", Words.apart("ar", "4"))
        assertEquals("0x12…ab", Words.apart("es", "0x12…ab"))
    }
}
