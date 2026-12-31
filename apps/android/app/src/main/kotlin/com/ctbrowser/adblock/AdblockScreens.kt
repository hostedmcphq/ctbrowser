package com.ctbrowser.adblock

import android.graphics.Color
import android.view.Gravity
import android.view.View
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.ProgressBar
import android.widget.TextView
import com.ctbrowser.R
import com.ctbrowser.browser.BrowserActivity
import com.ctbrowser.browser.themedSwitch
import com.ctbrowser.core.Format
import com.ctbrowser.ui.Haptic
import com.ctbrowser.ui.ListScreen
import com.ctbrowser.ui.dp
import com.ctbrowser.ui.dpf
import com.ctbrowser.ui.haptic
import com.ctbrowser.ui.icon
import com.ctbrowser.ui.iconButton
import com.ctbrowser.ui.whenTapped
import com.ctbrowser.ui.ripple
import com.ctbrowser.ui.rounded
import com.ctbrowser.ui.style
import com.ctbrowser.ui.text
import org.json.JSONArray
import org.json.JSONObject
import com.ctbrowser.ui.t

/** Settings → Ad blocking (docs/09 §3.7): this week's count, engine state, switches, level, lists. */
class AdblockSettingsScreen(private val browser: BrowserActivity) :
    ListScreen(browser, browser.palette, t(R.string.ad_blocking), { browser.navigator.pop() }) {
    private val g = browser.graph
    private val week = text(activity, "", 16f, p.inkMuted)
    private val weekCount = text(activity, "", 44f, p.accent, bold = true).apply { fontFeatureSettings = "tnum" }
    private val held = text(activity, "", 13f, p.inkMuted).apply { visibility = View.GONE }
    private val statusTitle = text(activity, "", 16f, p.ink, bold = true)
    private val statusDetail = text(activity, "", 13f, p.inkMuted)
    private val updateBtn = iconButton(activity, p, R.drawable.ic_refresh, t(R.string.update_lists_now), color = p.accent) { g.adblock.update(force = true) }
    private val spinner = ProgressBar(activity).apply { indeterminateTintList = android.content.res.ColorStateList.valueOf(p.accent) }
    private val onStatus = { status() }
    private var listsRow: com.ctbrowser.ui.SettingsTile? = null
    private val level = LinearLayout(activity)

    init {
        body.addView(LinearLayout(activity).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(activity.dp(16), activity.dp(8), activity.dp(8), activity.dp(8))
            addView(LinearLayout(activity).apply {
                gravity = Gravity.BOTTOM
                addView(week, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f))
                addView(weekCount, LinearLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT).apply { marginStart = activity.dp(12); marginEnd = activity.dp(8) })
            })
            addView(held.apply { setPadding(0, activity.dp(4), activity.dp(8), 0) })
            addView(View(activity).apply { setBackgroundColor(p.line) }, LinearLayout.LayoutParams(MATCH_PARENT, 1).apply { topMargin = activity.dp(14); bottomMargin = activity.dp(4) })
            addView(LinearLayout(activity).apply {
                gravity = Gravity.CENTER_VERTICAL
                addView(LinearLayout(activity).apply {
                    orientation = LinearLayout.VERTICAL
                    addView(statusTitle)
                    addView(statusDetail.apply { setPadding(0, activity.dp(2), 0, 0) })
                }, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f))
                addView(updateBtn)
                addView(spinner, LinearLayout.LayoutParams(activity.dp(48), activity.dp(24)))
            })
        })
        val s = g.settings
        tile(R.drawable.ic_shield, t(R.string.block_ads_and_trackers), checked = s.adblock, accent = true, onSwitch = { on -> s.set("adblock", on) { build() } })
        divider()
        tile(R.drawable.ic_visibility_off, t(R.string.hide_empty_ad_spaces), t(R.string.applies_from_the_next_page_you), checked = s.cosmetic, enabled = s.adblock,
            onSwitch = { on -> s.set("cosmetic", on) })
        section(t(R.string.blocking_level))
        body.addView(levelPicker())
        body.addView(text(activity, "", 13f, p.inkMuted).apply { tag = "level_note"; setPadding(activity.dp(16), activity.dp(10), activity.dp(16), activity.dp(12)) })
        listsRow = tile(R.drawable.ic_checklist, t(R.string.filter_lists), t(R.string.reading_lists)) { browser.openScreen("filters") }
        divider()
        tile(R.drawable.ic_edit, t(R.string.my_filters), t(R.string.my_filters_about)) { browser.openScreen("my_filters") }
        divider()
        tile(R.drawable.ic_code, t(R.string.my_scripts), t(R.string.my_scripts_about)) { browser.openScreen("my_scripts") }
        g.adblock.addListener(onStatus)
        build()
    }

    override fun onClosed() {
        g.adblock.removeListener(onStatus)
    }

    override fun onResume() = build()

    private fun build() {
        status()
        val note = body.findViewWithTag<TextView>("level_note")
        note.text = when (g.settings.filterPreset) {
            "maksimal" -> t(R.string.also_hides_social_widgets_pop_ups)
            "standar" -> t(R.string.ads_trackers_cookie_notices_and_app)
            else -> t(R.string.you_changed_single_lists_so_neither)
        }
        levelRender()
        g.core.executor.run({
            val week = (g.core.call("adblock.statsSummary", JSONObject().put("days", 7)) as? JSONArray ?: JSONArray()).let { a ->
                (0 until a.length()).map { a.getJSONObject(it) }
            }
            val lists = g.core.call("filters.listFilters") as? JSONArray ?: JSONArray()
            Triple(week.sumOf { it.optInt("requests_blocked") }, week.sumOf { it.optInt("held") }, lists)
        }) { r ->
            val (n, waiting, lists) = r.getOrNull() ?: return@run
            held.visibility = if (waiting == 0) View.GONE else View.VISIBLE
            held.text = t(R.string.images_and_videos_held_this_week, Format.digits(waiting))
            week.text = if (n == 0) t(R.string.nothing_blocked_yet_this_week) else t(R.string.ads_and_trackers_blocked_this_week)
            weekCount.visibility = if (n == 0) View.GONE else View.VISIBLE
            weekCount.text = Format.digits(n)
            val all = (0 until lists.length()).map { lists.getJSONObject(it) }
            val on = all.count { it.optBoolean("enabled") }
            val failed = all.count { it.optBoolean("enabled") && !it.isNull("last_error") }
            listsRow?.setSubtitle(if (failed > 0) t(R.string.x_on_x_did_not_update, on, failed) else t(R.string.x_on_from_ublock_origin_easylist, on))
        }
    }

    private fun status() {
        val a = g.adblock
        statusTitle.text = a.engine.title
        statusDetail.text = if (a.updating) t(R.string.updating_lists) else a.lastError ?: a.engine.detail
        updateBtn.visibility = if (a.updating) View.GONE else View.VISIBLE
        spinner.visibility = if (a.updating) View.VISIBLE else View.GONE
    }

    /** Two-way choice drawn like the tab-type switch (DESIGN.md). */
    private fun levelPicker(): View {
        level.orientation = LinearLayout.HORIZONTAL
        level.setPadding(activity.dp(3), activity.dp(3), activity.dp(3), activity.dp(3))
        level.background = rounded(p.field, activity.dpf(12f))
        return LinearLayout(activity).apply {
            setPadding(activity.dp(16), activity.dp(8), activity.dp(16), 0)
            addView(level, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT))
        }
    }

    private fun levelRender() {
        level.removeAllViews()
        val enabled = g.settings.adblock
        for ((id, label) in listOf("standar" to t(R.string.standard), "maksimal" to t(R.string.maximum))) {
            val on = g.settings.filterPreset == id
            level.addView(TextView(activity).apply {
                text = label
                style(15f, if (on) p.ink else p.inkMuted, bold = true)
                gravity = Gravity.CENTER
                isSelected = on
                background = if (on) rounded(if (p.dark) p.paper else Color.WHITE, activity.dpf(9f)) else ripple(p, null, rounded(Color.WHITE, activity.dpf(9f)))
                isEnabled = enabled && !on
                whenTapped(Haptic.SELECT) {
                    g.core.executor.run({ g.core.call("filters.setPreset", JSONObject().put("preset", if (id == "maksimal") "Maksimal" else "Standar")) }) {
                        g.settings.reload { build(); g.adblock.listsChanged() }
                    }
                }
            }, LinearLayout.LayoutParams(0, activity.dp(44), 1f))
        }
    }
}

/**
 * Settings → Ad blocking → Filter lists (docs/09 §3.2): the catalog by group, folded so the
 * screen stays short; changes apply once, when leaving.
 */
class FilterListsScreen(private val browser: BrowserActivity) :
    ListScreen(browser, browser.palette, t(R.string.filter_lists), { browser.navigator.pop() }) {
    private val g = browser.graph
    private var dirty = false
    private val open = HashSet<String>().apply { add("ads") }

    private val groups = listOf(
        Triple("ads", t(R.string.ads), t(R.string.banners_video_ads_and_ad_scripts)),
        Triple("privacy", t(R.string.trackers), t(R.string.analytics_tracking_pixels_and_link_tracking)),
        Triple("annoyances_light", t(R.string.cookie_notices_and_app_banners), t(R.string.consent_pop_ups_and_open_in)),
        Triple("annoyances", t(R.string.other_annoyances), t(R.string.social_widgets_pop_ups_newsletters_chat)),
        Triple("fixes", t(R.string.site_fixes), t(R.string.keeps_pages_working_when_other_lists)),
        Triple("regional", t(R.string.regional), t(R.string.ads_on_sites_in_one_language)),
        Triple("security", t(R.string.malware_and_phishing), "Large lists; Safe Browsing already covers most of this"),
        Triple("custom", t(R.string.your_lists), t(R.string.lists_you_added)),
    )

    init {
        note(t(R.string.downloaded_straight_from_their_open_source))
        load()
    }

    override fun onClosed() {
        // Apply the new selection once, when leaving, instead of rebuilding per switch.
        if (dirty) {
            g.settings.reload()
            g.adblock.listsChanged()
        }
    }

    private fun load() {
        g.core.executor.run({ g.core.call("filters.listFilters") as JSONArray }) { r ->
            val a = r.getOrNull() ?: return@run
            render((0 until a.length()).map { a.getJSONObject(it) })
        }
    }

    private fun render(lists: List<JSONObject>) {
        body.removeViews(2, body.childCount - 2)
        for ((id, title, about) in groups) {
            val items = lists.filter { it.optString("group") == id }
            if (items.isEmpty()) continue
            divider(0)
            val on = items.count { it.optBoolean("enabled") }
            val expanded = id in open
            body.addView(LinearLayout(activity).apply {
                orientation = LinearLayout.HORIZONTAL
                gravity = Gravity.CENTER_VERTICAL
                setPadding(activity.dp(16), activity.dp(14), activity.dp(12), activity.dp(14))
                background = ripple(p, null, android.graphics.drawable.ColorDrawable(Color.WHITE))
                addView(LinearLayout(activity).apply {
                    orientation = LinearLayout.VERTICAL
                    addView(text(activity, title, 16f, p.ink, bold = true))
                    addView(text(activity, about, 13f, p.inkMuted).apply { setPadding(0, activity.dp(2), 0, 0) })
                }, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f))
                addView(text(activity, "$on/${items.size}", 15f, if (on > 0) p.accent else p.inkMuted, bold = true).apply { fontFeatureSettings = "tnum" },
                    LinearLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT).apply { marginStart = activity.dp(12) })
                addView(ImageView(activity).apply {
                    setImageDrawable(icon(activity, R.drawable.ic_expand_more, p.inkMuted))
                    rotation = if (expanded) 180f else 0f
                }, LinearLayout.LayoutParams(activity.dp(24), activity.dp(24)).apply { marginStart = activity.dp(4) })
                contentDescription = t(R.string.x_x_of_x_on, title, on, items.size)
                whenTapped {
                    if (!open.add(id)) open.remove(id)
                    render(lists)
                }
            })
            if (expanded) {
                for (l in items.sortedWith(compareBy({ !it.optBoolean("enabled") }, { it.optString("title") }))) {
                    divider(16)
                    body.addView(listRow(l, lists))
                }
            }
        }
        divider(0)
    }

    private fun listRow(l: JSONObject, all: List<JSONObject>): View {
        val enabled = l.optBoolean("enabled")
        val failed = enabled && !l.isNull("last_error")
        val detail = when {
            failed -> t(R.string.last_update_failed_x, l.optString("last_error"))
            l.isNull("rule_count") -> if (enabled) t(R.string.downloads_with_the_next_update) else t(R.string.off)
            l.isNull("last_updated_at") -> t(R.string.x_rules, Format.digits(l.getInt("rule_count")))
            else -> t(R.string.x_rules_updated_x, Format.digits(l.getInt("rule_count")), Format.ago(l.getLong("last_updated_at")))
        }
        val sw = themedSwitch(activity, p).apply { isChecked = enabled; isClickable = false; isFocusable = false }
        return LinearLayout(activity).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            setPadding(activity.dp(16), activity.dp(8), activity.dp(12), activity.dp(8))
            background = ripple(p, null, android.graphics.drawable.ColorDrawable(Color.WHITE))
            addView(LinearLayout(activity).apply {
                orientation = LinearLayout.VERTICAL
                addView(text(activity, l.optString("title"), 15f, p.ink))
                addView(text(activity, detail, 13f, if (failed) p.alert else p.inkMuted).apply { setPadding(0, activity.dp(2), 0, 0) })
            }, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f))
            addView(sw, LinearLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT).apply { marginStart = activity.dp(8) })
            whenTapped(null) {
                val on = !sw.isChecked
                sw.isChecked = on
                haptic(Haptic.toggle(on))
                g.core.executor.run({ g.core.call("filters.setListEnabled", JSONObject().put("id", l.getString("id")).put("enabled", on)) }) {
                    dirty = true
                    l.put("enabled", on)
                }
            }
        }
    }
}
