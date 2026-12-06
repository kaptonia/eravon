package com.kaptonia.eravon.app

import org.junit.Assert.assertEquals
import org.junit.Test

class RemindersTest {
    @Test
    fun backup_reminders_stay_off_the_lists_and_the_badge() {
        assertEquals(listOf(0, 2), Reminders.listed(listOf("deliver", "backup", "pay")))
        assertEquals(emptyList<Int>(), Reminders.listed(listOf("backup")))
    }

    @Test
    fun a_row_without_a_kind_stays_listed() {
        assertEquals(listOf(0, 1), Reminders.listed(listOf(null, "")))
    }

    @Test
    fun the_badge_counts_what_is_listed() {
        assertEquals(3, Reminders.listed(listOf("deposit", "backup", "todo", "unread", "backup")).size)
    }
}
