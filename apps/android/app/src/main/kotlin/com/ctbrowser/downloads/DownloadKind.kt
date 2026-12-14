package com.ctbrowser.downloads

import java.text.DateFormat
import java.util.Calendar
import java.util.Locale
import java.util.TimeZone

/**
 * What kind of file a download is, for the downloads screen's tabs
 * (docs/decisions/2026-12-06-halaman-unduhan.md): the MIME type decides, then the file name's
 * extension when the server sent none or a generic one.
 */
enum class DownloadKind {
    IMAGE, VIDEO, AUDIO, DOCUMENT, APK, ARCHIVE, PAGE, OTHER;

    companion object {
        private const val APK_MIME = "application/vnd.android.package-archive"
        private val GENERIC = setOf("", "application/octet-stream", "binary/octet-stream", "application/force-download", "application/unknown")
        private val DOCUMENT_MIMES = setOf("application/pdf", "application/msword", "application/rtf", "application/epub+zip", "text/csv", "text/plain")
        private val ARCHIVE_MIMES = setOf("application/zip", "application/x-zip-compressed", "application/x-rar-compressed", "application/vnd.rar",
            "application/x-7z-compressed", "application/x-tar", "application/gzip", "application/x-gzip", "application/x-bzip2", "application/x-xz")
        private val PAGE_MIMES = setOf("multipart/related", "message/rfc822", "application/x-mimearchive")

        private val BY_EXTENSION: Map<String, DownloadKind> = buildMap {
            listOf("jpg", "jpeg", "png", "gif", "webp", "heic", "heif", "bmp", "svg", "avif").forEach { put(it, IMAGE) }
            listOf("mp4", "m4v", "mkv", "webm", "mov", "avi", "3gp", "ts").forEach { put(it, VIDEO) }
            listOf("mp3", "m4a", "aac", "ogg", "oga", "opus", "wav", "flac", "amr").forEach { put(it, AUDIO) }
            listOf("pdf", "doc", "docx", "xls", "xlsx", "ppt", "pptx", "odt", "ods", "odp", "txt", "csv", "rtf", "epub").forEach { put(it, DOCUMENT) }
            listOf("apk", "xapk", "apks", "apkm").forEach { put(it, APK) }
            listOf("zip", "rar", "7z", "tar", "gz", "tgz", "bz2", "xz").forEach { put(it, ARCHIVE) }
            listOf("mht", "mhtml", "webarchive").forEach { put(it, PAGE) }
        }

        fun of(mime: String?, fileName: String): DownloadKind {
            val m = mime?.substringBefore(';')?.trim()?.lowercase().orEmpty()
            if (m !in GENERIC) {
                when {
                    m.startsWith("image/") -> return IMAGE
                    m.startsWith("video/") -> return VIDEO
                    m.startsWith("audio/") -> return AUDIO
                    m == APK_MIME -> return APK
                    m in DOCUMENT_MIMES || m.startsWith("application/vnd.openxmlformats-officedocument") ||
                        m.startsWith("application/vnd.ms-") || m.startsWith("application/vnd.oasis.opendocument") -> return DOCUMENT
                    m in ARCHIVE_MIMES -> return ARCHIVE
                    m in PAGE_MIMES -> return PAGE
                }
            }
            val ext = fileName.substringAfterLast('.', "").lowercase()
            return BY_EXTENSION[ext] ?: OTHER
        }

        /** The day [ms] falls on where the phone is, as yyyymmdd (java.time needs API 26). */
        fun day(ms: Long, zone: TimeZone = TimeZone.getDefault()): Int =
            Calendar.getInstance(zone).apply { timeInMillis = ms }.let { it[Calendar.YEAR] * 10000 + (it[Calendar.MONTH] + 1) * 100 + it[Calendar.DAY_OF_MONTH] }

        /** The day of [ms] as a heading: "4 Des 2026" in Indonesian, "Dec 4, 2026" in English. */
        fun dayLabel(ms: Long, locale: Locale, zone: TimeZone = TimeZone.getDefault()): String =
            DateFormat.getDateInstance(DateFormat.MEDIUM, locale).apply { timeZone = zone }.format(ms)
    }
}
