package com.ctbrowser.settings

import android.app.Activity
import android.content.Intent
import android.net.Uri
import com.ctbrowser.R
import com.ctbrowser.browser.BrowserActivity
import com.ctbrowser.browser.promptSheet
import com.ctbrowser.ui.HapticSwitch
import com.ctbrowser.ui.Sheet
import com.ctbrowser.ui.t
import org.json.JSONObject
import java.io.ByteArrayOutputStream

/**
 * Settings › Backup and restore (docs/09 §11.5): what the person set up, in one file of their own
 * locked with a password. The core makes and opens it (`rust/src/app/backup.rs`).
 */
class BackupRestore(private val browser: BrowserActivity, private val restored: () -> Unit) {
    private val g = browser.graph

    fun show() {
        val sheet = Sheet(browser, browser.palette)
        sheet.title(t(R.string.backup_and_restore))
        sheet.message(t(R.string.backup_summary))
        sheet.row(R.drawable.ic_folder_zip, t(R.string.back_up)) { backUp() }
        sheet.row(R.drawable.ic_restart_alt, t(R.string.restore_a_backup)) { pick() }
        sheet.show()
    }

    private fun backUp() = password(t(R.string.back_up), t(R.string.backup_password_note)) { password ->
        val save = Intent(Intent.ACTION_CREATE_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType("application/octet-stream")
            .putExtra(Intent.EXTRA_TITLE, "ctbrowser-${today()}.ctbackup")
        val started = browser.startForResult(save) { code, data ->
            val uri = data?.data
            if (code != Activity.RESULT_OK || uri == null) return@startForResult
            g.core.executor.run({ write(uri, password) }) { r ->
                browser.snack(t(if (r.isSuccess) R.string.backup_saved else R.string.backup_could_not_be_saved))
            }
        }
        if (!started) browser.snack(t(R.string.no_app_on_this_phone_can))
    }

    private fun pick() {
        val open = Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType("*/*")
        val started = browser.startForResult(open) { code, data ->
            val uri = data?.data
            if (code != Activity.RESULT_OK || uri == null) return@startForResult
            password(t(R.string.restore), null) { password ->
                g.core.executor.run({ restore(uri, password) }) { r ->
                    if (r.isFailure) return@run browser.snack(t(R.string.backup_wrong))
                    g.settings.reload {
                        HapticSwitch.on = g.settings.haptics
                        g.adblock.listsChanged()
                        restored()
                        browser.snack(t(R.string.backup_restored))
                    }
                }
            }
        }
        if (!started) browser.snack(t(R.string.no_app_on_this_phone_can_2))
    }

    private fun password(action: String, message: String?, done: (String) -> Unit) =
        promptSheet(browser, browser.palette, action, t(R.string.password), action, message = message, password = true, onDone = done)

    private fun write(uri: Uri, password: String) {
        val file = g.core.call("backup.create", JSONObject().put("password", password)) as String
        browser.contentResolver.openOutputStream(uri, "wt")!!.use { it.write(file.toByteArray()) }
    }

    private fun restore(uri: Uri, password: String) {
        val out = ByteArrayOutputStream()
        browser.contentResolver.openInputStream(uri)!!.use { input ->
            val buf = ByteArray(64 * 1024)
            while (true) {
                val n = input.read(buf)
                if (n < 0) break
                out.write(buf, 0, n)
                check(out.size() <= MAX_BYTES) { "file too large" }
            }
        }
        g.core.call("backup.restore", JSONObject().put("file", out.toString("UTF-8")).put("password", password))
    }

    private fun today(): String = java.text.SimpleDateFormat("yyyy-MM-dd", java.util.Locale.US).format(java.util.Date())

    private companion object {
        /** Scripts are at most 1 MB each and bookmarks some MB: anything larger is not a backup. */
        const val MAX_BYTES = 64 * 1024 * 1024
    }
}
