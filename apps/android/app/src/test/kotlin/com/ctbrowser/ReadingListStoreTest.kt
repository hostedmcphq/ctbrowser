package com.ctbrowser

import com.ctbrowser.bookmarks.ReadingListStore
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class ReadingListStoreTest {
    private val fake = FakeCore()
    private var rows = listOf(item(1, true), item(2, false))

    private fun item(id: Long, unread: Boolean) = JSONObject()
        .put("id", id).put("parent_id", 99).put("is_folder", false).put("url", "https://r$id.example/")
        .put("title", "Page $id").put("position", id).put("unread", unread)

    init {
        fake.on("bookmarks.listReadingList") { JSONArray(rows) }
        fake.on("bookmarks.addToReadingList") { a -> item(7, true).put("url", a.getString("url")).put("title", a.getString("title")) }
    }

    @Test
    fun loadsTheCoreOrderWithUnreadMarks() {
        val store = ReadingListStore(fake.core)
        var changes = 0
        store.onChange = { changes++ }
        assertFalse(store.loaded)
        store.load()
        assertTrue(store.loaded)
        assertEquals(1, changes)
        assertEquals(listOf(1L, 2L), store.items.map { it.id })
        assertEquals(listOf(true, false), store.items.map { it.unread })
    }

    @Test
    fun markReadAndDeleteReloadTheList() {
        val store = ReadingListStore(fake.core)
        store.load()
        store.markRead(store.items[0], true)
        assertEquals(1L, fake.called("bookmarks.setRead").single().getLong("id"))
        assertTrue(fake.called("bookmarks.setRead").single().getBoolean("read"))

        rows = listOf(item(1, false))
        store.delete(store.items[1])
        assertEquals(2L, fake.called("bookmarks.deleteBookmark").single().getLong("id"))
        assertEquals("each change loads the list again", 3, fake.called("bookmarks.listReadingList").size)
        assertEquals(listOf(1L), store.items.map { it.id })
    }

    @Test
    fun undoOfADeletedReadPageKeepsItRead() {
        val store = ReadingListStore(fake.core)
        store.load()
        val read = store.items[1]
        store.restore(read)
        val added = fake.called("bookmarks.addToReadingList").single()
        assertEquals("https://r2.example/", added.getString("url"))
        assertEquals("Page 2", added.getString("title"))
        val mark = fake.called("bookmarks.setRead").single()
        assertEquals("the new row, not the deleted one", 7L, mark.getLong("id"))
        assertTrue(mark.getBoolean("read"))

        store.restore(store.items[0])
        assertEquals("an unread page comes back unread", 1, fake.called("bookmarks.setRead").size)
    }
}
