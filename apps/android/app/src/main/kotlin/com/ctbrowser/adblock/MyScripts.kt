package com.ctbrowser.adblock

import android.app.Activity
import android.content.Intent
import android.graphics.Typeface
import android.net.Uri
import android.text.InputType
import android.view.Gravity
import android.view.View
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.widget.EditText
import android.widget.LinearLayout
import com.ctbrowser.R
import com.ctbrowser.browser.BrowserActivity
import com.ctbrowser.browser.primaryButton
import com.ctbrowser.browser.textButton
import com.ctbrowser.browser.themedSwitch
import com.ctbrowser.core.CoreException
import com.ctbrowser.ui.ListScreen
import com.ctbrowser.ui.dp
import com.ctbrowser.ui.dpf
import com.ctbrowser.ui.rounded
import com.ctbrowser.ui.style
import com.ctbrowser.ui.t
import com.ctbrowser.ui.text
import com.ctbrowser.ui.whenTapped
import org.json.JSONArray
import org.json.JSONObject

/**
 * Settings → Ad blocking → My scripts (docs/superpowers/specs/2026-12-19-five-features-design.md
 * §5): the user's scripts with a switch each; a tap edits. Stored and matched in the core.
 */
class MyScriptsScreen(private val browser: BrowserActivity) :
    ListScreen(browser, browser.palette, t(R.string.my_scripts), { browser.navigator.pop() }) {
    private val core = browser.graph.core
    private val list = LinearLayout(activity).apply { orientation = LinearLayout.VERTICAL }

    init {
        action(R.drawable.ic_description, t(R.string.import_user_js)) { import() }
        action(R.drawable.ic_add, t(R.string.add_script)) { browser.navigator.push(ScriptEditorScreen(browser, null, TEMPLATE)) }
        note(t(R.string.scripts_note))
        body.addView(list)
        load()
    }

    override fun onResume() = load()

    private fun load() {
        core.executor.run({ core.call("scripts.list") as JSONArray }) { r ->
            val scripts = r.getOrNull() ?: return@run
            list.removeAllViews()
            if (scripts.length() == 0) {
                list.addView(text(activity, t(R.string.no_scripts_yet), 15f, p.inkMuted).apply {
                    gravity = Gravity.CENTER
                    setPadding(activity.dp(32), activity.dp(48), activity.dp(32), 0)
                    tag = "no_scripts"
                })
            }
            for (i in 0 until scripts.length()) list.addView(row(scripts.getJSONObject(i)))
        }
    }

    /** Name and sites open the editor; the switch turns the script on or off. */
    private fun row(script: JSONObject): View {
        val id = script.getLong("id")
        val sites = script.optJSONArray("matches")?.let { a -> (0 until a.length()).joinToString(", ") { a.getString(it) } }.orEmpty()
        return LinearLayout(activity).apply {
            gravity = Gravity.CENTER_VERTICAL
            minimumHeight = activity.dp(60)
            setPadding(activity.dp(16), activity.dp(10), activity.dp(12), activity.dp(10))
            tag = "script_row"
            addView(LinearLayout(activity).apply {
                orientation = LinearLayout.VERTICAL
                addView(text(activity, script.optString("name"), 16f, p.ink, bold = true))
                addView(text(activity, sites, 13f, p.inkMuted).apply { maxLines = 2; setPadding(0, activity.dp(2), 0, 0) })
                isClickable = true
                whenTapped { browser.navigator.push(ScriptEditorScreen(browser, id, script.optString("source"))) }
                contentDescription = "${t(R.string.edit_script)}. ${script.optString("name")}"
            }, LinearLayout.LayoutParams(0, WRAP_CONTENT, 1f))
            addView(themedSwitch(activity, p).apply {
                isChecked = script.optBoolean("enabled", true)
                contentDescription = script.optString("name")
                tag = "script_switch"
                setOnCheckedChangeListener { _, on ->
                    core.executor.run({ core.call("scripts.setEnabled", JSONObject().put("id", id).put("enabled", on)) }) {
                        browser.userScriptsChanged()
                    }
                }
            }, LinearLayout.LayoutParams(WRAP_CONTENT, WRAP_CONTENT).apply { marginStart = activity.dp(8) })
        }
    }

    /** A `.user.js` from the system picker opens in the editor; nothing is saved before Save. */
    private fun import() {
        val pick = Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType("*/*")
        browser.startForResult(pick) { code, data ->
            val uri = data?.data
            if (code != Activity.RESULT_OK || uri == null) return@startForResult
            core.executor.run({ read(uri) }) { r ->
                val source = r.getOrNull()
                when {
                    source == null -> browser.snack(t(R.string.could_not_read_the_file))
                    source.length > MAX_CHARS -> browser.snack(t(R.string.script_too_large))
                    else -> browser.navigator.push(ScriptEditorScreen(browser, null, source))
                }
            }
        }
    }

    /** At most 1 MB plus one byte is read, so a larger file is caught without loading it all. */
    private fun read(uri: Uri): String? = browser.contentResolver.openInputStream(uri)?.use { input ->
        val out = java.io.ByteArrayOutputStream()
        val buffer = ByteArray(16 * 1024)
        while (out.size() <= MAX_CHARS) {
            val n = input.read(buffer)
            if (n < 0) break
            out.write(buffer, 0, n)
        }
        out.toString(Charsets.UTF_8.name())
    }

    companion object {
        const val MAX_CHARS = 1_048_576

        const val TEMPLATE = "// ==UserScript==\n// @name        New script\n// @match       https://example.com/*\n" +
            "// @run-at      document-end\n// ==/UserScript==\n\n"
    }
}

/** One script's source; Save checks the header in the core, Delete offers Undo. */
class ScriptEditorScreen(private val browser: BrowserActivity, private var id: Long?, source: String) :
    ListScreen(browser, browser.palette, t(if (id == null) R.string.add_script else R.string.edit_script), { browser.navigator.pop() }) {
    private val core = browser.graph.core
    private val editor = EditText(activity).apply {
        typeface = Typeface.MONOSPACE
        style(13f, p.ink)
        inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_MULTI_LINE or InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS
        gravity = Gravity.TOP or Gravity.START
        minLines = 14
        setHorizontallyScrolling(false)
        background = rounded(p.field, activity.dpf(12f))
        setPadding(activity.dp(12), activity.dp(12), activity.dp(12), activity.dp(12))
        setText(source)
        contentDescription = t(R.string.edit_script)
        tag = "script_text"
    }

    init {
        body.addView(editor, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT).apply {
            marginStart = activity.dp(16); marginEnd = activity.dp(16)
        })
        body.addView(LinearLayout(activity).apply {
            gravity = Gravity.CENTER_VERTICAL or Gravity.END
            setPadding(activity.dp(16), activity.dp(12), activity.dp(16), 0)
            if (id != null) addView(textButton(activity, p, t(R.string.delete), p.alert) { delete() }.apply { tag = "script_delete" })
            addView(View(activity), LinearLayout.LayoutParams(0, 1, 1f))
            addView(primaryButton(activity, p, t(R.string.save)) { save() }.apply { tag = "script_save" })
        })
    }

    private fun save() {
        val args = JSONObject().put("source", editor.text.toString())
        id?.let { args.put("id", it) }
        core.executor.run({ core.call("scripts.save", args) as JSONObject }) { r ->
            val e = r.exceptionOrNull()
            if (e is CoreException && e.kind == "InvalidInput") {
                browser.snack(t(if ("1 MB" in e.message.orEmpty()) R.string.script_too_large else R.string.script_needs_match))
                return@run
            }
            val saved = r.getOrNull() ?: return@run
            id = saved.getLong("id")
            browser.userScriptsChanged()
            browser.snack(t(R.string.saved))
            browser.navigator.pop()
        }
    }

    private fun delete() {
        val gone = id ?: return
        val source = editor.text.toString()
        core.executor.run({ core.call("scripts.delete", JSONObject().put("id", gone)) }) { r ->
            if (r.isFailure) return@run
            browser.userScriptsChanged()
            browser.navigator.pop()
            browser.snack(t(R.string.script_deleted), t(R.string.undo)) {
                core.executor.run({ core.call("scripts.save", JSONObject().put("source", source)) }) {
                    browser.userScriptsChanged()
                    browser.navigator.top?.onResume()
                }
            }
        }
    }
}
