package com.ctbrowser.downloads

import org.junit.Assert.assertEquals
import org.junit.Test
import java.util.Calendar
import java.util.Locale
import java.util.TimeZone

class DownloadKindTest {
    @Test
    fun theMimeTypeDecidesFirst() {
        assertEquals(DownloadKind.IMAGE, DownloadKind.of("image/jpeg", "a.bin"))
        assertEquals(DownloadKind.VIDEO, DownloadKind.of("video/mp4", "clip"))
        assertEquals(DownloadKind.AUDIO, DownloadKind.of("audio/mpeg", "song"))
        assertEquals(DownloadKind.APK, DownloadKind.of("application/vnd.android.package-archive", "x"))
        assertEquals(DownloadKind.DOCUMENT, DownloadKind.of("application/pdf", "x"))
        assertEquals(DownloadKind.ARCHIVE, DownloadKind.of("application/zip", "x"))
        assertEquals(DownloadKind.PAGE, DownloadKind.of("multipart/related", "x"))
    }

    @Test
    fun theFileNameDecidesWhenTheMimeTypeSaysLittle() {
        for (mime in listOf(null, "", "application/octet-stream", "binary/octet-stream")) {
            assertEquals(DownloadKind.APK, DownloadKind.of(mime, "godownload.apk"))
            assertEquals(DownloadKind.APK, DownloadKind.of(mime, "Game.XAPK"))
            assertEquals(DownloadKind.ARCHIVE, DownloadKind.of(mime, "canvas-design.zip"))
            assertEquals(DownloadKind.ARCHIVE, DownloadKind.of(mime, "logs.tar.gz"))
            assertEquals(DownloadKind.VIDEO, DownloadKind.of(mime, "salted_egg.mp4"))
            assertEquals(DownloadKind.IMAGE, DownloadKind.of(mime, "photo.webp"))
            assertEquals(DownloadKind.AUDIO, DownloadKind.of(mime, "voice.m4a"))
            assertEquals(DownloadKind.DOCUMENT, DownloadKind.of(mime, "report.docx"))
            assertEquals(DownloadKind.DOCUMENT, DownloadKind.of(mime, "notes.txt"))
            assertEquals(DownloadKind.PAGE, DownloadKind.of(mime, "Article.mht"))
            assertEquals(DownloadKind.OTHER, DownloadKind.of(mime, "data.bin"))
            assertEquals(DownloadKind.OTHER, DownloadKind.of(mime, "noextension"))
        }
    }

    @Test
    fun aDownloadBelongsToItsLocalDay() {
        val zone = TimeZone.getTimeZone("Asia/Jakarta")
        // 4 Dec 2026, 23:30 in Jakarta is 16:30 UTC.
        val ms = Calendar.getInstance(zone).apply { clear(); set(2026, Calendar.DECEMBER, 4, 23, 30) }.timeInMillis
        assertEquals(20261204, DownloadKind.day(ms, zone))
        assertEquals("4 Des 2026", DownloadKind.dayLabel(ms, Locale.forLanguageTag("id"), zone))
        assertEquals("Dec 4, 2026", DownloadKind.dayLabel(ms, Locale.US, zone))
    }
}
