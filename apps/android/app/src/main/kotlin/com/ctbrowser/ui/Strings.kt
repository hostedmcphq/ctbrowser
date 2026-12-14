package com.ctbrowser.ui

import android.content.res.Resources
import androidx.annotation.PluralsRes
import androidx.annotation.StringRes

/**
 * UI text in the language the person uses (docs/06 §11): English source in `values`, Indonesian
 * in `values-id`. [res] follows the visible Activity, so a language change shows at once and
 * code without a Context (stores, models) can still say things.
 */
object Strings {
    @Volatile
    lateinit var res: Resources
}

fun t(@StringRes id: Int): String = Strings.res.getString(id)

fun t(@StringRes id: Int, vararg args: Any?): String = Strings.res.getString(id, *args)

/** A count in words: "1 tab", "3 tabs". */
fun tp(@PluralsRes id: Int, count: Int, vararg args: Any?): String =
    Strings.res.getQuantityString(id, count, *(if (args.isEmpty()) arrayOf<Any?>(count) else args))
