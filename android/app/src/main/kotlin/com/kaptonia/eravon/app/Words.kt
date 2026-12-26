package com.kaptonia.eravon.app

object Words {
    @Volatile
    var lang: String = "en"

    val offered = listOf("zh" to "中文", "en" to "English", "es" to "Español", "ar" to "العربية", "fr" to "Français", "id" to "Bahasa Indonesia")

    fun rightToLeft(lang: String): Boolean = lang == "ar"

    fun system(): String = android.content.res.Resources.getSystem().configuration.locales[0].toLanguageTag()

    fun locale(lang: String): java.util.Locale = java.util.Locale.forLanguageTag("$lang-u-nu-latn")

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
        args.forEachIndexed { i, a -> s = s.replace("{$i}", apart(lang, a)) }
        return s
    }

    fun apart(lang: String, value: String): String =
        if (rightToLeft(lang) && !value.all { it in '0'..'9' || it in ".,:/%، " }) "\u2068$value\u2069" else value
}

fun w(key: String): String = Words.t(key)
