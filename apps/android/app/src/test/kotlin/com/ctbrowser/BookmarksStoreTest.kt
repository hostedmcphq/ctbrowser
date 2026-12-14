package com.ctbrowser

import com.ctbrowser.bookmarks.BookmarksStore
import com.ctbrowser.bookmarks.Node
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class BookmarksStoreTest {
    private val fake = FakeCore()

    private fun node(id: Long, parent: Long?, folder: Boolean, position: Long, title: String = "n$id") = JSONObject()
        .put("id", id).put("parent_id", parent ?: JSONObject.NULL).put("is_folder", folder)
        .put("url", if (folder) JSONObject.NULL else "https://n$id.example/").put("title", title).put("position", position)

    init {
        fake.on("bookmarks.listChildren") { a ->
            if (a.isNull("parent_id")) JSONArray().put(node(10, 1, false, 0)).put(node(11, 1, true, 1)).put(node(12, 1, false, 2))
            else JSONArray().put(node(20, 11, false, 0))
        }
    }

    @Test
    fun foldersFirstAndBackOneFolderAtATime() {
        val store = BookmarksStore(fake.core)
        store.load()
        assertEquals(listOf(11L, 10L, 12L), store.items.map { it.id })

        store.openFolder(store.items[0])
        assertEquals(11L, store.folderId)
        assertEquals(11L, fake.called("bookmarks.listChildren").last().getLong("parent_id"))
        assertEquals(listOf(20L), store.items.map { it.id })

        assertTrue(store.up())
        assertEquals(null, store.folderId)
        assertFalse("at the root, back leaves the screen", store.up())
    }

    @Test
    fun undoPutsTheBookmarkBackAtItsSavedPlace() {
        fake.on("bookmarks.addBookmark") { a -> node(99, 1, false, 9, a.getString("title")) }
        val store = BookmarksStore(fake.core)
        store.load()
        val deleted = Node.of(node(12, 1, false, 2, "Kompas"))
        store.delete(deleted)
        store.restore(deleted)
        val add = fake.called("bookmarks.addBookmark").single()
        assertEquals("https://n12.example/", add.getString("url"))
        assertEquals("Kompas", add.getString("title"))
        val move = fake.called("bookmarks.moveBookmark").single()
        assertEquals(99L, move.getLong("id"))
        assertEquals("its saved position, not its row on screen", 2L, move.getLong("new_index"))
    }

    @Test
    fun editKeepsAnEmptyNameAndMovesToTheEndOfAnotherFolder() {
        val n = Node.of(node(10, 1, false, 0, "Old"))
        BookmarksStore.applyEdit(fake.core, n, "  ", " https://new.example/ ", 11)
        val update = fake.called("bookmarks.updateBookmark").single()
        assertEquals("Old", update.getString("title"))
        assertEquals("https://new.example/", update.getString("url"))
        val move = fake.called("bookmarks.moveBookmark").single()
        assertEquals(11L, move.getLong("new_parent"))
        assertTrue(move.getLong("new_index") > 1000)

        BookmarksStore.applyEdit(fake.core, n, "New", "", 1)
        assertEquals("an empty address keeps the old one", "https://n10.example/", fake.called("bookmarks.updateBookmark").last().getString("url"))
        assertEquals("same folder: no move", 1, fake.called("bookmarks.moveBookmark").size)
    }

    @Test
    fun aBlankFolderNameIsIgnored() {
        val store = BookmarksStore(fake.core)
        store.addFolder("   ")
        assertTrue(fake.called("bookmarks.addFolder").isEmpty())
        store.addFolder(" Berita ")
        assertEquals("Berita", fake.called("bookmarks.addFolder").single().getString("title"))
    }
}
