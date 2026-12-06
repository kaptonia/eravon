package com.kaptonia.eravon.app

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Test

class StripTest {
    private fun asked() = Strips.asked(StripState())

    @Test
    fun a_result_already_there_when_the_page_opens_or_on_unlock_shows_nothing() {
        val s = Strips.seen(StripState(), unlocked = true, settled = true, detail = "This seat has no current key yet", tone = "bad", now = 0)
        assertNull(s.shown)
        assertNull(Strips.visible(s, 0))
    }

    @Test
    fun a_result_waits_until_the_asked_setting_has_settled() {
        val s = Strips.seen(asked(), unlocked = true, settled = false, detail = "Saved", tone = "ok", now = 0)
        assertNull(s.shown)
        assertEquals("Saved", Strips.seen(s, unlocked = true, settled = true, detail = "Saved", tone = "ok", now = 0).shown?.text)
    }

    @Test
    fun a_success_shows_its_detail_and_goes_by_itself() {
        val s = Strips.seen(asked(), unlocked = true, settled = true, detail = "Saved", tone = "ok", now = 1000)
        assertEquals(StripTone.OK, s.shown?.tone)
        assertEquals("Saved", Strips.visible(s, 1000 + Strips.OK_MS - 1)?.text)
        assertNull(Strips.visible(s, 1000 + Strips.OK_MS))
        assertEquals(Strips.OK_MS, Strips.ttl(StripTone.OK))
    }

    @Test
    fun a_refusal_stays_until_the_next_setting_or_the_lock() {
        val s = Strips.seen(asked(), unlocked = true, settled = true, detail = "Not a contract address", tone = "bad", now = 0)
        assertEquals(StripTone.BAD, s.shown?.tone)
        assertNull(Strips.ttl(StripTone.BAD))
        assertEquals("Not a contract address", Strips.visible(s, Long.MAX_VALUE)?.text)
        assertNull(Strips.asked(s).shown)
        assertNull(Strips.dropped(s).shown)
        assertNull(Strips.seen(s, unlocked = false, settled = false, detail = null, tone = null, now = 0).shown)
    }

    @Test
    fun a_note_stays_like_a_refusal_and_a_tone_outside_the_three_reads_as_a_note() {
        assertNull(Strips.ttl(StripTone.NOTE))
        assertEquals(StripTone.NOTE, Strips.tone("note"))
        assertEquals(StripTone.NOTE, Strips.tone("warn"))
        assertEquals(StripTone.NOTE, Strips.tone(""))
        assertEquals(StripTone.NOTE, Strips.seen(asked(), unlocked = true, settled = true, detail = "Enter the decimals", tone = null, now = 0).shown?.tone)
    }

    @Test
    fun an_empty_detail_draws_nothing() {
        val s = Strips.seen(asked(), unlocked = true, settled = true, detail = "", tone = "ok", now = 0)
        assertNull(s.shown)
        assertFalse(s.waiting)
        assertNull(Strips.seen(asked(), unlocked = true, settled = true, detail = null, tone = "bad", now = 0).shown)
    }

    @Test
    fun a_strip_gone_does_not_come_back_on_a_redraw() {
        val s = Strips.seen(asked(), unlocked = true, settled = true, detail = "Saved", tone = "ok", now = 0)
        val gone = Strips.expired(s, s.shown!!.id)
        assertNull(gone.shown)
        assertNull(Strips.seen(gone, unlocked = true, settled = true, detail = "Saved", tone = "ok", now = 10).shown)
        assertEquals(s, Strips.expired(s, s.shown!!.id + 1))
    }

    @Test
    fun the_same_result_again_after_a_new_setting_shows_again() {
        val first = Strips.seen(asked(), unlocked = true, settled = true, detail = "Not a contract address", tone = "bad", now = 0)
        val again = Strips.seen(Strips.asked(first), unlocked = true, settled = true, detail = "Not a contract address", tone = "bad", now = 5)
        assertEquals("Not a contract address", again.shown?.text)
        assertEquals(first.shown!!.id + 1, again.shown!!.id)
    }

    @Test
    fun locking_while_waiting_forgets_the_setting() {
        val s = Strips.seen(asked(), unlocked = false, settled = false, detail = null, tone = null, now = 0)
        assertFalse(s.waiting)
        assertNull(Strips.seen(s, unlocked = true, settled = true, detail = "This seat has no current key yet", tone = "bad", now = 0).shown)
    }
}
