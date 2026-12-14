package com.ctbrowser.settings

import android.app.Activity
import android.app.LocaleManager
import android.content.Context
import android.content.res.Configuration
import android.os.Build
import android.os.LocaleList
import java.util.Locale

/**
 * The app's language (docs/06 §11): the device's, or one the person picks. Android 13+ keeps the
 * pick itself (`LocaleManager`, also shown in system settings through `locales_config.xml`);
 * older versions keep it here and apply it to every Context the app creates.
 */
object Language {
    /**
     * Written languages, each named in itself: the 13 of the store listing (tool/locales.json).
     * Latin American Spanish and Brazilian Portuguese sit in `values-es` and `values-pt`, so every
     * Spanish or Portuguese device gets them.
     */
    val SUPPORTED = listOf(
        "en" to "English",
        "id" to "Bahasa Indonesia",
        "es-419" to "Español (Latinoamérica)",
        "pt-BR" to "Português (Brasil)",
        "de" to "Deutsch",
        "fr" to "Français",
        "ru" to "Русский",
        "tr" to "Türkçe",
        "ja" to "日本語",
        "ko" to "한국어",
        "hi" to "हिन्दी",
        "vi" to "Tiếng Việt",
        "ar" to "العربية",
    )

    /** The [SUPPORTED] tag for a BCP 47 `tag`: itself, else the one of its language; "" when none. */
    fun supported(tag: String): String {
        if (tag.isEmpty()) return ""
        SUPPORTED.firstOrNull { it.first.equals(tag, ignoreCase = true) }?.let { return it.first }
        // "in" is Android's old code for Indonesian.
        val language = tag.substringBefore('-').lowercase().let { if (it == "in") "id" else it }
        return SUPPORTED.firstOrNull { it.first.substringBefore('-') == language }?.first.orEmpty()
    }

    private const val PREFS = "ct_ui"
    private const val KEY = "language"

    /** The picked language tag, or "" for the device's language. */
    fun current(context: Context): String =
        if (Build.VERSION.SDK_INT >= 33) {
            supported(context.getSystemService(LocaleManager::class.java).applicationLocales.get(0)?.toLanguageTag().orEmpty())
        } else {
            context.getSharedPreferences(PREFS, Context.MODE_PRIVATE).getString(KEY, "").orEmpty()
        }

    /** Android 7–12: a Context in the picked language (`attachBaseContext`). */
    fun wrap(base: Context): Context {
        if (Build.VERSION.SDK_INT >= 33) return base
        val tag = base.getSharedPreferences(PREFS, Context.MODE_PRIVATE).getString(KEY, "").orEmpty()
        if (tag.isEmpty()) return base
        val locale = Locale.forLanguageTag(tag)
        Locale.setDefault(locale)
        val config = Configuration(base.resources.configuration).apply { setLocales(LocaleList(locale)) }
        return base.createConfigurationContext(config)
    }

    /** Switches language; the browser is drawn again in it (tabs reload). */
    fun set(activity: Activity, tag: String) {
        if (tag == current(activity)) return
        if (Build.VERSION.SDK_INT >= 33) {
            // The system recreates the Activity with the new configuration.
            activity.getSystemService(LocaleManager::class.java).applicationLocales =
                if (tag.isEmpty()) LocaleList.getEmptyLocaleList() else LocaleList.forLanguageTags(tag)
        } else {
            activity.getSharedPreferences(PREFS, Context.MODE_PRIVATE).edit().putString(KEY, tag).apply()
            if (tag.isEmpty()) Locale.setDefault(android.content.res.Resources.getSystem().configuration.locales[0])
            activity.recreate()
        }
    }
}
