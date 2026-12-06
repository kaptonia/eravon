package com.kaptonia.eravon.app

object Words {
    @Volatile
    var lang: String = "zh"

    private val cache = HashMap<String, String>()

    fun t(key: String): String {
        val l = lang
        return synchronized(cache) { cache.getOrPut("$l:$key") { uniffi.eravon_mobile.word(l, key) } }
    }

    fun named(name: String): String {
        val l = lang
        return synchronized(cache) { cache.getOrPut("$l:@$name") { uniffi.eravon_mobile.wordNamed(l, name) } }
    }

    fun fill(key: String, vararg args: String): String {
        var s = t(key)
        args.forEachIndexed { i, a -> s = s.replace("{$i}", a) }
        return s
    }
}

fun w(key: String): String = Words.t(key)
