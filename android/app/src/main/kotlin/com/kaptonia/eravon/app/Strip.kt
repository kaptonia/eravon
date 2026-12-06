package com.kaptonia.eravon.app

enum class StripTone { OK, BAD, NOTE }

data class StripShown(val text: String, val tone: StripTone, val id: Int, val at: Long)

data class StripState(val waiting: Boolean = false, val shown: StripShown? = null, val next: Int = 0)

object Strips {
    const val OK_MS = 1500L

    fun tone(word: String): StripTone = when (word) {
        "ok" -> StripTone.OK
        "bad" -> StripTone.BAD
        else -> StripTone.NOTE
    }

    fun ttl(tone: StripTone): Long? = if (tone == StripTone.OK) OK_MS else null

    fun asked(s: StripState): StripState = s.copy(waiting = true, shown = null)

    fun dropped(s: StripState): StripState = s.copy(waiting = false, shown = null)

    fun seen(s: StripState, unlocked: Boolean, settled: Boolean, detail: String?, tone: String?, now: Long): StripState {
        if (!unlocked) return dropped(s)
        if (!s.waiting || !settled) return s
        if (detail.isNullOrEmpty()) return dropped(s)
        return StripState(waiting = false, shown = StripShown(detail, tone(tone.orEmpty()), s.next, now), next = s.next + 1)
    }

    fun visible(s: StripState, now: Long): StripShown? {
        val shown = s.shown ?: return null
        val ttl = ttl(shown.tone) ?: return shown
        return shown.takeIf { now < shown.at + ttl }
    }

    fun expired(s: StripState, id: Int): StripState = if (s.shown?.id == id) s.copy(shown = null) else s
}
