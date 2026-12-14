package com.ctbrowser.browser

import android.app.PendingIntent
import android.appwidget.AppWidgetManager
import android.appwidget.AppWidgetProvider
import android.content.Context
import android.content.Intent
import android.speech.RecognizerIntent
import android.view.View
import android.widget.RemoteViews
import com.ctbrowser.R

/**
 * Search widget, 4×1 (docs/09 §11.8): a capsule that opens a new tab ready to type, and a mic for
 * voice search when a recognizer is installed. No updates on a timer: the layout never changes.
 */
class SearchWidget : AppWidgetProvider() {
    override fun onUpdate(context: Context, manager: AppWidgetManager, ids: IntArray) {
        val views = RemoteViews(context.packageName, R.layout.search_widget)
        views.setOnClickPendingIntent(R.id.widget_search, open(context, BrowserActivity.ACTION_NEW_TAB, 1))
        val voice = context.packageManager.queryIntentActivities(Intent(RecognizerIntent.ACTION_RECOGNIZE_SPEECH), 0).isNotEmpty()
        views.setViewVisibility(R.id.widget_voice, if (voice) View.VISIBLE else View.GONE)
        views.setOnClickPendingIntent(R.id.widget_voice, open(context, BrowserActivity.ACTION_VOICE_SEARCH, 2))
        manager.updateAppWidget(ids, views)
    }

    private fun open(context: Context, action: String, code: Int): PendingIntent =
        PendingIntent.getActivity(
            context, code,
            Intent(context, BrowserActivity::class.java).setAction(action).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )
}
