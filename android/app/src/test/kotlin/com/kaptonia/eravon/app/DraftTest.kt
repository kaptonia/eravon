package com.kaptonia.eravon.app

import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotSame
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

private const val AT = "0xAbc"

class DraftTest {
    @Test
    fun hidden_words_that_come_back_go_out_hidden_again_and_never_on_the_judges_line() {
        val ui = Ui()
        val all = ui.draft(AT, "all")
        val judge = ui.draft(AT, "judge")
        assertNotSame(all, judge)
        all.take("门禁码", true)
        assertEquals("victim: a buyer whose hidden words the judge reads after one more press", Goes("门禁码", "true", "门禁码", "true"), all.goes("all"))
        assertTrue(all.hiding("all"))
        assertEquals("nothing of it stands in the judge's box", "", judge.text)
        judge.text = "请看第三条"
        assertEquals(Goes("请看第三条", "", "", ""), judge.goes("judge"))
        assertTrue("the same box whatever the case the address is written in", ui.draft(AT.lowercase(), "all") === all)
    }

    @Test
    fun a_switch_never_touched_says_nothing_and_one_turned_off_says_so() {
        val d = Draft()
        d.text = "好"
        assertEquals(Goes("好", "", "", ""), d.goes("all"))
        d.hide = true
        assertEquals("true", d.goes("all").hidden)
        d.hide = false
        assertEquals("victim: a buyer told to turn it off, who cannot", "false", d.goes("all").hidden)
    }

    @Test
    fun words_on_their_way_do_not_come_back_from_a_page_read_before_they_left() {
        val d = Draft()
        d.take("甲", true)
        d.gone()
        d.take("甲", true)
        assertEquals("victim: a buyer who sends the same words twice", "", d.text)
        d.answered()
        d.take("甲", true)
        assertEquals("refused, they are back", "甲", d.text)
        d.take("甲\n乙", true)
        assertEquals("the second press refused after the first joins it", "甲\n乙", d.text)
        assertEquals("甲\n乙", d.goes("all").back)
        d.text = ""
        d.take("甲\n乙", true)
        assertEquals("victim: a buyer who cannot delete words that came back", "", d.text)
        assertFalse(Draft().hiding("all"))
    }

    @Test
    fun open_words_that_come_back_do_not_turn_off_a_switch_the_writer_turned_on() {
        val d = Draft()
        d.hide = true
        d.take("稍等", false)
        assertEquals("稍等", d.text)
        assertEquals("victim: a buyer whose file, chosen to stay from the judge, is sealed to the judge", "true", d.goes("all").hidden)
        assertEquals("the refused words are still let go as they were kept", "false", d.goes("all").backHidden)
        val e = Draft()
        e.take("稍等", false)
        assertEquals("false", e.goes("all").hidden)
    }

    @Test
    fun a_lock_leaves_no_address_and_no_words_on_the_phones_pages() {
        val bare = Class.forName("sun.misc.Unsafe")
        val maker = bare.getDeclaredField("theUnsafe").apply { isAccessible = true }.get(null)
        val page = { bare.getMethod("allocateInstance", Class::class.java).invoke(maker, JSONObject::class.java) as JSONObject }
        val ui = Ui()
        ui.addrbook = page()
        ui.post = page()
        ui.orders = page()
        ui.draft(AT, "all").text = "科苑南路 88 号"
        ui.locked()
        assertNull("victim: a buyer whose locked phone is taken and its memory read", ui.addrbook)
        assertNull(ui.post)
        assertNull(ui.orders)
        assertEquals("", ui.draft(AT, "all").text)
    }
}
