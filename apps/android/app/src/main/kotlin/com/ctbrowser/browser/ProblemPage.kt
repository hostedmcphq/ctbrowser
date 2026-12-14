package com.ctbrowser.browser

import android.net.Uri
import com.ctbrowser.R
import com.ctbrowser.ui.Palette
import com.ctbrowser.ui.t
import com.ctbrowser.browser.StatusPage.Action
import com.ctbrowser.browser.StatusPage.Spec

/**
 * What the status page says and offers instead of a page (docs/decisions/2026-12-05-halaman-status.md
 * §2): a failure by its [PageProblem], a certificate that failed, a site without https, a page the
 * filters block. The activity hands in what each action does.
 */
object ProblemPage {
    /** What a failed page's actions do. [secureDns] is the Secure DNS offer, when it applies (ADR-20, ADR-22). */
    class Actions(
        val retry: () -> Unit,
        val back: () -> Unit,
        val open: (String) -> Unit,
        val clearCookiesAndRetry: () -> Unit,
        val secureDns: Action?,
    )

    fun failure(p: Palette, url: String?, error: String, offline: Boolean, a: Actions): Spec {
        val host = host(url)
        val code = PageProblem.code(error)
        val retry = Action(t(R.string.try_again), run = a.retry)
        val back = Action(t(R.string.go_back), run = a.back)
        return when (if (offline) PageProblem.OFFLINE else PageProblem.of(error)) {
            PageProblem.OFFLINE -> Spec(R.drawable.ic_wifi_off, p.ink, t(R.string.you_re_offline),
                t(R.string.connect_to_wi_fi_or_mobile_data), code, retry)
            PageProblem.NOT_FOUND -> Spec(R.drawable.ic_travel_explore, p.ink, t(R.string.can_t_find_x, host),
                t(R.string.check_the_address_for_a_typo), code, retry, a.secureDns)
            PageProblem.TIMED_OUT -> Spec(R.drawable.ic_schedule, p.ink, t(R.string.x_took_too_long_to_respond, host),
                t(R.string.the_site_may_be_busy), code, retry, a.secureDns)
            PageProblem.REFUSED -> Spec(R.drawable.ic_dns, p.ink, t(R.string.x_refused_to_connect, host),
                t(R.string.the_site_may_be_down_or_blocked), code, retry, a.secureDns)
            // Trying again alone meets the same loop; the site's cookies are the usual cause.
            PageProblem.REDIRECTS -> Spec(R.drawable.ic_restart_alt, p.ink, t(R.string.x_redirected_you_too_many_times, host),
                t(R.string.clearing_the_site_s_cookies_can_fix_this), code,
                Action(t(R.string.clear_cookies_and_try_again), run = a.clearCookiesAndRetry), back)
            PageProblem.SECURE_DNS -> Spec(R.drawable.ic_dns, p.ink, t(R.string.this_page_did_not_load),
                t(R.string.secure_dns_couldn_t_look_up_this_site), code, retry)
            PageProblem.OTHER -> Spec(R.drawable.ic_warning, p.ink, t(R.string.this_page_did_not_load),
                t(R.string.check_your_connection_and_try_again), code, retry, a.secureDns)
            PageProblem.HTTP_NOT_FOUND -> {
                val home = home(url)
                Spec(R.drawable.ic_find_in_page, p.ink, t(R.string.page_not_found), t(R.string.x_has_no_page_at_this_address, host), code,
                    if (home != null) Action(t(R.string.go_to_x, host)) { a.open(home) } else retry, back)
            }
            PageProblem.HTTP_SERVER -> Spec(R.drawable.ic_dns, p.ink, t(R.string.x_is_having_a_problem, host),
                t(R.string.the_site_s_server_reported_an_error), code, retry)
            PageProblem.HTTP_OTHER -> Spec(R.drawable.ic_warning, p.ink, t(R.string.this_page_did_not_load),
                t(R.string.x_sent_an_error, host), code, retry)
            PageProblem.CRASHED -> Spec(R.drawable.ic_warning, p.ink, t(R.string.this_page_stopped_working),
                t(R.string.it_may_have_used_too_much_memory), code, retry)
        }
    }

    /** Certificate check failed (docs/07 §4.2): continuing is possible once per host per session. */
    fun certificate(p: Palette, host: String, reason: String, back: () -> Unit, proceed: () -> Unit) =
        Spec(R.drawable.ic_gpp_bad, p.alert, t(R.string.your_connection_is_not_private), t(R.string.the_certificate_of_x_x_someone, host, reason),
            primary = Action(t(R.string.go_back), run = back), secondary = Action(t(R.string.continue_to_x_anyway, host), p.alert, proceed))

    /** HTTPS-first (docs/09 §11.4): the site has no working https; going on is the person's choice. */
    fun noHttps(p: Palette, host: String, back: () -> Unit, proceed: () -> Unit) =
        Spec(R.drawable.ic_gpp_maybe, p.alert, t(R.string.this_site_doesn_t_support_a_secure_connection), t(R.string.x_doesn_t_use_https, host),
            primary = Action(t(R.string.go_back), run = back), secondary = Action(t(R.string.continue_to_site), p.alert, proceed))

    /** A filter rule blocks the page itself (docs/09 §3.7): Go back, or open it for this session. */
    fun blocked(p: Palette, host: String, back: () -> Unit, open: () -> Unit) =
        Spec(R.drawable.ic_shield, p.accent, t(R.string.this_page_is_blocked_by_your_filters), t(R.string.a_filter_list_you_use_blocks_x, host),
            primary = Action(t(R.string.go_back), run = back), secondary = Action(t(R.string.open_anyway), p.inkMuted, open))

    /**
     * The page failed because the phone has no network: Chromium then reports a lookup or
     * connection failure as often as `ERR_INTERNET_DISCONNECTED`.
     */
    fun offline(error: String, anyNetwork: Boolean): Boolean = when (PageProblem.of(error)) {
        PageProblem.OFFLINE -> true
        PageProblem.NOT_FOUND, PageProblem.TIMED_OUT, PageProblem.REFUSED, PageProblem.SECURE_DNS, PageProblem.OTHER -> !anyNetwork
        else -> false
    }

    /** The host as people know it: no `www.`; the address itself when it has none. */
    fun host(url: String?): String = url?.let { Uri.parse(it).host?.removePrefix("www.") ?: it }.orEmpty()

    /** The site's home page, or null when [url] is already there. */
    fun home(url: String?): String? {
        val uri = url?.let(Uri::parse) ?: return null
        if (uri.scheme !in setOf("http", "https") || uri.encodedAuthority == null) return null
        if (uri.encodedPath.orEmpty().trimEnd('/').isEmpty() && uri.encodedQuery == null) return null
        return "${uri.scheme}://${uri.encodedAuthority}/"
    }
}
