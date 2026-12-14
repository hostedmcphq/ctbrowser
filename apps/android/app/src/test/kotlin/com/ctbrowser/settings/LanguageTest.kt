package com.ctbrowser.settings

import org.junit.Assert.assertEquals
import org.junit.Test

/** The 13 UI languages of the store listing (docs/06 §11). */
class LanguageTest {
    @Test
    fun offersTheListingLanguages() {
        assertEquals(
            listOf("en", "id", "es-419", "pt-BR", "de", "fr", "ru", "tr", "ja", "ko", "hi", "vi", "ar"),
            Language.SUPPORTED.map { it.first },
        )
        assertEquals("Español (Latinoamérica)", Language.SUPPORTED.first { it.first == "es-419" }.second)
        assertEquals("العربية", Language.SUPPORTED.first { it.first == "ar" }.second)
    }

    @Test
    fun matchesTheTagThenTheLanguage() {
        assertEquals("pt-BR", Language.supported("pt-BR"))
        assertEquals("es-419", Language.supported("es-419"))
        // One Spanish and one Portuguese: every region gets them.
        assertEquals("es-419", Language.supported("es-ES"))
        assertEquals("pt-BR", Language.supported("pt-PT"))
        assertEquals("de", Language.supported("de-AT"))
        assertEquals("ar", Language.supported("ar-EG"))
        // Android's old code for Indonesian.
        assertEquals("id", Language.supported("in-ID"))
        assertEquals("id", Language.supported("id"))
        assertEquals("", Language.supported("sw"))
        assertEquals("", Language.supported(""))
    }
}
