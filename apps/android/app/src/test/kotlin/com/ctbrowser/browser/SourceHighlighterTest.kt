package com.ctbrowser.browser

import com.ctbrowser.browser.SourceHighlighter.Kind.ATTR
import com.ctbrowser.browser.SourceHighlighter.Kind.COMMENT
import com.ctbrowser.browser.SourceHighlighter.Kind.STRING
import com.ctbrowser.browser.SourceHighlighter.Kind.TAG
import org.junit.Assert.assertEquals
import org.junit.Test

/** The view source colours (docs/decisions/2026-12-05-laporan-privasi.md §5.4). */
class SourceHighlighterTest {
    private fun shown(source: String): List<List<Pair<String, SourceHighlighter.Kind>>> {
        val lines = source.split('\n')
        return SourceHighlighter.lines(source).mapIndexed { i, spans -> spans.map { lines[i].substring(it.start, it.end) to it.kind } }
    }

    @Test
    fun tagsAttributesAndStrings() {
        assertEquals(listOf(listOf("<a" to TAG, "href" to ATTR, "\"x\"" to STRING, ">" to TAG, "</a>" to TAG)), shown("<a href=\"x\">t</a>"))
    }

    @Test
    fun singleQuotedStrings() {
        assertEquals(listOf(listOf("<img" to TAG, "alt" to ATTR, "'single'" to STRING, "/>" to TAG)), shown("<img alt='single'/>"))
    }

    @Test
    fun aCommentRunsOverLines() {
        assertEquals(
            listOf(listOf("<!-- one" to COMMENT), listOf("two" to COMMENT), listOf("three -->" to COMMENT), listOf("<p>" to TAG)),
            shown("<!-- one\ntwo\nthree -->\n<p>"),
        )
    }

    @Test
    fun aTagRunsOverLines() {
        assertEquals(
            listOf(listOf("<div" to TAG), listOf("class" to ATTR, "\"a" to STRING), listOf("b\"" to STRING, ">" to TAG)),
            shown("<div\n  class=\"a\nb\">"),
        )
    }

    @Test
    fun scriptsAndStylesAreNotTags() {
        assertEquals(listOf(listOf("<script>" to TAG, "</script>" to TAG)), shown("<script>if (a<b) x='<p>'</script>"))
        assertEquals(listOf(listOf("<style>" to TAG, "</STYLE>" to TAG)), shown("<style>a>b{}</STYLE>"))
    }

    @Test
    fun theDoctypeIsATag() {
        assertEquals(listOf(listOf("<!doctype html>" to TAG), emptyList()), shown("<!doctype html>\n"))
    }
}
