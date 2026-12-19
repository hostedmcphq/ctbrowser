package com.ctbrowser.adblock

import com.ctbrowser.R
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** My scripts (docs/superpowers/specs/2026-12-19-five-features-design.md §5). */
class MyScriptsTest {
    @Test fun theLimitCountsBytesAsTheCoreDoes() {
        assertFalse(scriptTooLarge("a".repeat(1_048_576)))
        assertTrue(scriptTooLarge("a".repeat(1_048_577)))
        // 600,000 characters but 1.2 MB in UTF-8: the core refuses it, so the import does too.
        assertTrue(scriptTooLarge("é".repeat(600_000)))
    }

    @Test fun anInvalidMatchGetsItsOwnMessage() {
        assertEquals(R.string.script_bad_match, scriptRefusal("invalid input: @match is not a valid pattern: example.com"))
        assertEquals(R.string.script_too_large, scriptRefusal("invalid input: script over 1 MB"))
        assertEquals(R.string.script_needs_match, scriptRefusal("invalid input: no @match or @include in the ==UserScript== header"))
    }

    @Test fun undoPutsBackTheStoredScriptWithItsSwitch() {
        val args = undoArgs("// stored", enabled = false)
        assertEquals("// stored", args.getString("source"))
        assertFalse(args.getBoolean("enabled"))
    }
}
