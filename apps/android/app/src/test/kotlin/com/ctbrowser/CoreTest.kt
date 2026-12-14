package com.ctbrowser

import com.ctbrowser.core.Core
import com.ctbrowser.core.CoreException
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Test

class CoreTest {
    @Test
    fun unwrapsOkErrAndNull() {
        assertEquals(3, (Core.unwrap("""{"ok":[1,2,3]}""") as JSONArray).length())
        assertNull("unit and null answers are null", Core.unwrap("""{"ok":null}"""))
        val e = assertThrows(CoreException::class.java) { Core.unwrap("""{"err":{"kind":"InvalidArgument","message":"bad url"}}""") }
        assertEquals("InvalidArgument", e.kind)
        assertEquals("bad url", e.message)
    }

    @Test
    fun sendsArgsAsJsonAndRefusesTheUiThread() {
        val fake = FakeCore()
        fake.on("history.topSites") { a -> JSONArray().put(a.getInt("limit")) }
        assertEquals(8, (fake.core.call("history.topSites", JSONObject().put("limit", 8)) as JSONArray).getInt(0))

        val onUi = Core(fake.executor, { _, _ -> """{"ok":null}""" }) { true }
        assertThrows(IllegalStateException::class.java) { onUi.call("history.topSites") }
    }
}
