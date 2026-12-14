package com.ctbrowser

import com.ctbrowser.history.HistoryStore
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class HistoryStoreTest {
    private val fake = FakeCore()

    private fun visits(vararg v: Pair<Long, Long>) = JSONArray().apply {
        for ((id, at) in v) put(JSONObject().put("id", id).put("url", "https://s$id.example/").put("title", "S$id").put("visited_at", at))
    }

    @Test
    fun pagesOlderVisitsFromTheLastOne() {
        fake.on("history.listHistory") { a -> if (a.isNull("before_ms")) visits(1L to 300, 2L to 200) else visits(3L to 100) }
        val store = HistoryStore(fake.core, pageSize = 2)
        store.load()
        assertEquals(listOf(1L, 2L), store.entries.map { it.id })
        assertTrue("a full page may have more", store.hasMore)

        store.more()
        assertEquals(200L, fake.called("history.listHistory").last().getLong("before_ms"))
        assertEquals(listOf(1L, 2L, 3L), store.entries.map { it.id })
        assertFalse("a short page is the last", store.hasMore)
        store.more()
        assertEquals("no request past the end", 2, fake.called("history.listHistory").size)
    }

    @Test
    fun searchReplacesTheListAndEmptySearchLoadsAgain() {
        fake.on("history.listHistory") { visits(1L to 300) }
        fake.on("history.searchHistory") { a -> if (a.getString("query") == "kompas") visits(7L to 50) else JSONArray() }
        val store = HistoryStore(fake.core)
        store.search("  kompas ")
        assertEquals("kompas", store.query)
        assertEquals(listOf(7L), store.entries.map { it.id })
        store.more()
        assertTrue("search results do not page", fake.called("history.listHistory").isEmpty())

        store.search("")
        assertEquals("", store.query)
        assertEquals(listOf(1L), store.entries.map { it.id })
    }

    @Test
    fun removingAPageTakesAllItsRowsAndReloadsOnFailure() {
        var fail = false
        fake.on("history.listHistory") { visits(1L to 300, 2L to 200, 1L to 100) }
        fake.on("history.deleteHistory") { if (fail) error("disk full") else null }
        val store = HistoryStore(fake.core)
        store.load()
        store.remove(store.entries[0])
        assertEquals("every row of page 1 goes", listOf(2L), store.entries.map { it.id })
        assertEquals(1L, fake.called("history.deleteHistory").single().getJSONArray("ids").getLong(0))

        fail = true
        store.remove(store.entries[0])
        assertEquals("the list comes back from the core", listOf(1L, 2L, 1L), store.entries.map { it.id })
    }

    @Test
    fun anErrorIsKeptForTheScreen() {
        fake.on("history.listHistory") { error("database is locked") }
        val store = HistoryStore(fake.core)
        store.load()
        assertTrue(store.loaded)
        assertEquals("database is locked", store.error)
    }
}
