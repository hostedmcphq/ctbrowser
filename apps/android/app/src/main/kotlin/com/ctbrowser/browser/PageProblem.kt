package com.ctbrowser.browser

/**
 * Why a page did not load, from what WebView reported (`Tab.error`): a Chromium `net::ERR_*`
 * description, [http] for an error status whose page was empty, or [CRASH] when the page's
 * renderer died. Each kind has its own words, icon and actions on the status page
 * (docs/decisions/2026-12-05-halaman-status.md).
 */
enum class PageProblem {
    OFFLINE, NOT_FOUND, TIMED_OUT, REFUSED, REDIRECTS, SECURE_DNS, OTHER,
    HTTP_NOT_FOUND, HTTP_SERVER, HTTP_OTHER, CRASHED;

    companion object {
        /** `Tab.error` when the page's renderer died (`onRenderProcessGone`). */
        const val CRASH = "renderer gone"
        private const val HTTP = "HTTP "
        private val NAME = Regex("ERR_[A-Z0-9_]+")

        /** `Tab.error` for an error status the site sent with an empty page. */
        fun http(status: Int) = "$HTTP$status"

        fun of(error: String): PageProblem {
            if (error == CRASH) return CRASHED
            error.removePrefix(HTTP).takeIf { error.startsWith(HTTP) }?.toIntOrNull()?.let { status ->
                return when (status) {
                    404, 410 -> HTTP_NOT_FOUND
                    in 500..599 -> HTTP_SERVER
                    else -> HTTP_OTHER
                }
            }
            return when (NAME.find(error)?.value) {
                "ERR_INTERNET_DISCONNECTED", "ERR_NETWORK_IO_SUSPENDED" -> OFFLINE
                "ERR_NAME_NOT_RESOLVED", "ERR_NAME_RESOLUTION_FAILED" -> NOT_FOUND
                "ERR_TIMED_OUT", "ERR_CONNECTION_TIMED_OUT" -> TIMED_OUT
                "ERR_CONNECTION_REFUSED", "ERR_CONNECTION_RESET", "ERR_CONNECTION_CLOSED", "ERR_CONNECTION_ABORTED",
                "ERR_CONNECTION_FAILED", "ERR_EMPTY_RESPONSE", "ERR_ADDRESS_UNREACHABLE" -> REFUSED
                "ERR_TOO_MANY_REDIRECTS" -> REDIRECTS
                // Only the Secure DNS proxy makes tunnels here: its lookups failed in strict mode.
                "ERR_TUNNEL_CONNECTION_FAILED" -> SECURE_DNS
                else -> OTHER
            }
        }

        /** The technical name under the text, for help and reports: `ERR_…` or `HTTP 404`; none for [CRASH]. */
        fun code(error: String): String? = when {
            error == CRASH -> null
            error.startsWith(HTTP) -> error
            else -> NAME.find(error)?.value ?: error
        }
    }
}
