import UIKit

/// Why a page is not shown (docs/decisions/2026-12-05-minggu25-26-ios-fitur-halaman.md §3.1,
/// docs/decisions/2026-12-05-halaman-status.md).
enum PageError: Equatable {
    /// The page did not load. `lookup`: the Secure DNS proxy could not find the site.
    case network(url: String, code: Int, lookup: Bool, domain: String = NSURLErrorDomain)
    /// The certificate did not check out; `reason` finishes "The certificate of <host> …".
    case certificate(url: String, host: String, reason: String)
    /// HTTPS-first: the site has no working https; `url` is the http:// address.
    case noHttps(url: String)
    /// The server answered `status` (400 or more) with an empty page.
    case http(url: String, status: Int)

    var url: String {
        switch self {
        case .network(let url, _, _, _), .certificate(let url, _, _), .noHttps(let url), .http(let url, _): url
        }
    }
}

/// What kind of failure a page is, for the words of its status page (Android `PageProblem`).
enum PageProblem: Equatable {
    case offline, notFound, timedOut, refused, redirects, secureDns, other
    case httpNotFound, httpServer, httpOther

    static func of(_ error: PageError) -> PageProblem {
        switch error {
        case .http(_, let status):
            return status == 404 || status == 410 ? .httpNotFound : (500...599).contains(status) ? .httpServer : .httpOther
        case .network(_, let code, let lookup, let domain):
            if lookup { return .secureDns }
            guard domain == NSURLErrorDomain else { return .other }
            switch code {
            case NSURLErrorNotConnectedToInternet, NSURLErrorDataNotAllowed, NSURLErrorInternationalRoamingOff: return .offline
            case NSURLErrorCannotFindHost, NSURLErrorDNSLookupFailed: return .notFound
            case NSURLErrorTimedOut: return .timedOut
            case NSURLErrorCannotConnectToHost, NSURLErrorNetworkConnectionLost, NSURLErrorZeroByteResource: return .refused
            case NSURLErrorHTTPTooManyRedirects: return .redirects
            default: return .other
            }
        case .certificate, .noHttps:
            return .other
        }
    }

    /// The page failed because the phone has no network: WebKit then reports a lookup or a
    /// connection that failed as often as "not connected to the internet".
    static func offline(_ error: PageError, anyNetwork: Bool) -> Bool {
        guard case .network = error else { return false }
        switch of(error) {
        case .offline: return true
        case .notFound, .timedOut, .refused, .secureDns, .other: return !anyNetwork
        default: return false
        }
    }

    /// The technical line under the words: the error's domain and code, or the HTTP status.
    static func code(_ error: PageError) -> String? {
        switch error {
        case .network(_, let code, _, let domain): "\(domain) \(code)"
        case .http(_, let status): "HTTP \(status)"
        case .certificate, .noHttps: nil
        }
    }
}

/// A page that is not shown, on the status page (Android `ProblemPage`): each failure in its
/// own words, the certificate warning and the HTTPS-first warning.
final class PageErrorView: StatusPageView {
    enum Action: Equatable {
        case retry, back, open(String), clearCookiesAndRetry, secureDns, continueAnyway
    }

    var onAction: ((Action) -> Void)?
    private var actions: (primary: Action, secondary: Action?) = (.retry, nil)

    override init(frame: CGRect) {
        super.init(frame: frame)
        onPrimary = { [weak self] in
            guard let self else { return }
            onAction?(actions.primary)
        }
        onSecondary = { [weak self] in
            guard let self, let second = actions.secondary else { return }
            onAction?(second)
        }
    }

    /// `offerSecureDns`: a lookup the network may have blocked, while Secure DNS is off.
    /// `offline`: the phone has no network (`PageProblem.offline`).
    func show(_ error: PageError, offerSecureDns: Bool, offline: Bool, incognito: Bool) {
        let host = Self.host(error.url)
        let code = PageProblem.code(error)
        let secureDns: (String, Action)? = offerSecureDns ? (L("turn_on_secure_dns"), .secureDns) : nil
        func page(_ symbol: String, _ title: String, _ body: String, _ primary: (String, Action),
                  _ secondary: (String, Action)? = nil, tint: Theme.Token = .ink, risky: Bool = false) {
            actions = (primary.1, secondary?.1)
            show(symbol: symbol, tint: tint, title: title, body: body, code: code, primary: primary.0,
                 secondary: secondary?.0, secondaryTint: risky ? .alert : .ink, incognito: incognito)
        }
        let retry = (L("try_again"), Action.retry), back = (L("go_back"), Action.back)
        switch error {
        case .certificate(_, let host, let reason):
            return page("exclamationmark.shield", L("your_connection_is_not_private"), L("the_certificate_of_x_x_someone", host, reason),
                        back, (L("continue_to_x_anyway", host), .continueAnyway), tint: .alert, risky: true)
        case .noHttps:
            return page("exclamationmark.shield", L("this_site_doesn_t_support_a_secure_connection"), L("x_doesn_t_use_https", host),
                        back, (L("continue_to_site"), .continueAnyway), tint: .alert, risky: true)
        case .network, .http:
            break
        }
        switch offline ? .offline : PageProblem.of(error) {
        case .offline:
            page("wifi.slash", L("you_re_offline"), L("connect_to_wi_fi_or_mobile_data"), retry)
        case .notFound:
            page("magnifyingglass", L("can_t_find_x", host), L("check_the_address_for_a_typo"), retry, secureDns)
        case .timedOut:
            page("clock", L("x_took_too_long_to_respond", host), L("the_site_may_be_busy"), retry, secureDns)
        case .refused:
            page("server.rack", L("x_refused_to_connect", host), L("the_site_may_be_down_or_blocked"), retry, secureDns)
        case .redirects:
            // Trying again alone meets the same loop; the site's cookies are the usual cause.
            page("arrow.triangle.2.circlepath", L("x_redirected_you_too_many_times", host),
                 L("clearing_the_site_s_cookies_can_fix_this"), (L("clear_cookies_and_try_again"), .clearCookiesAndRetry), back)
        case .secureDns:
            page("server.rack", L("this_page_did_not_load"), L("secure_dns_couldn_t_look_up_this_site"), retry)
        case .other:
            page("exclamationmark.triangle", L("this_page_did_not_load"), L("check_your_connection_and_try_again"), retry, secureDns)
        case .httpNotFound:
            let home = Self.home(error.url).map { (L("go_to_x", host), Action.open($0)) }
            page("doc.text.magnifyingglass", L("page_not_found"), L("x_has_no_page_at_this_address", host), home ?? retry, back)
        case .httpServer:
            page("server.rack", L("x_is_having_a_problem", host), L("the_site_s_server_reported_an_error"), retry)
        case .httpOther:
            page("exclamationmark.triangle", L("this_page_did_not_load"), L("x_sent_an_error", host), retry)
        }
    }

    /// The host as people know it: no `www.`; the address itself when it has none.
    static func host(_ url: String) -> String {
        guard let host = URL(string: url)?.host() else { return url }
        return host.hasPrefix("www.") ? String(host.dropFirst(4)) : host
    }

    /// The site's home page, or nil when `url` is already there.
    static func home(_ url: String) -> String? {
        guard let u = URLComponents(string: url), let scheme = u.scheme, ["http", "https"].contains(scheme),
              let host = u.host, !host.isEmpty else { return nil }
        let path = u.percentEncodedPath.trimmingCharacters(in: CharacterSet(charactersIn: "/"))
        if path.isEmpty, u.percentEncodedQuery == nil { return nil }
        return "\(scheme)://\(host)\(u.port.map { ":\($0)" } ?? "")/"
    }
}
