package com.kaptonia.eravon.app

object Reminders {
    const val BACKUP = "backup"

    fun listed(kinds: List<String?>): List<Int> = kinds.indices.filter { kinds[it] != BACKUP }
}
