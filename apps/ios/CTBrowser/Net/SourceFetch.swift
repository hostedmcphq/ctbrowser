import Foundation
import WebKit

/// The page fetched again for view source (docs/decisions/2026-12-05-laporan-privasi.md §5.4,
/// Android `Http.fetchText`): through the app's Secure DNS path, with the tab's own cookies (its
/// store, so incognito sends incognito cookies), its User-Agent and the phone's languages. Cut at
/// `limit` bytes, keeping what arrived.
enum SourceFetch {
    struct Result {
        let status: Int
        let body: String
        let truncated: Bool
        /// Text the viewer can show; false for images, video and other bytes.
        let textual: Bool
    }

    @MainActor
    static func text(url: URL, tab: Tab, limit: Int = 2 << 20) async -> Result {
        let store = tab.web?.configuration.websiteDataStore ?? (tab.incognito ? .nonPersistent() : Profiles.shared.store)
        let cookies = await store.httpCookieStore.allCookies()
        var agent = tab.web?.customUserAgent ?? ""
        if agent.isEmpty, let web = tab.web {
            agent = (try? await web.callAsyncJavaScript("return navigator.userAgent", contentWorld: .defaultClient) as? String) ?? ""
        }
        var request = URLRequest(url: url, timeoutInterval: 20)
        // Cookies come from the tab's store only, and the app's session keeps none of the answer's.
        request.httpShouldHandleCookies = false
        request.setValue(cookieHeader(cookies, for: url), forHTTPHeaderField: "Cookie")
        if !agent.isEmpty { request.setValue(agent, forHTTPHeaderField: "User-Agent") }
        request.setValue(languages(), forHTTPHeaderField: "Accept-Language")
        request.setValue("text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8", forHTTPHeaderField: "Accept")
        return await read(request, cookies: cookies, limit: limit, session: SecureDns.shared.appSession)
    }

    private static func read(_ request: URLRequest, cookies: [HTTPCookie], limit: Int, session: URLSession) async -> Result {
        do {
            let (bytes, response) = try await session.bytes(for: request, delegate: Redirects(cookies: cookies))
            let http = response as? HTTPURLResponse
            let status = http?.statusCode ?? 0
            let mime = response.mimeType?.lowercased()
            if let mime, !textual(mime) { return Result(status: status, body: "", truncated: false, textual: false) }
            var data = Data()
            data.reserveCapacity(min(Int(max(response.expectedContentLength, 0)), limit))
            var truncated = false
            for try await byte in bytes {
                if data.count == limit { truncated = true; break }
                data.append(byte)
            }
            // No Content-Type: text unless the first bytes hold a NUL.
            if mime == nil, data.prefix(1024).contains(0) { return Result(status: status, body: "", truncated: false, textual: false) }
            return Result(status: status, body: decode(data, charset: response.textEncodingName), truncated: truncated, textual: true)
        } catch {
            return Result(status: 0, body: "", truncated: false, textual: false)
        }
    }

    /// Each hop of a redirect gets the cookies of its own address, never the first one's.
    private final class Redirects: NSObject, URLSessionTaskDelegate, @unchecked Sendable {
        let cookies: [HTTPCookie]
        init(cookies: [HTTPCookie]) { self.cookies = cookies }

        func urlSession(_ session: URLSession, task: URLSessionTask, willPerformHTTPRedirection response: HTTPURLResponse,
                        newRequest request: URLRequest) async -> URLRequest? {
            var next = request
            next.setValue(request.url.flatMap { SourceFetch.cookieHeader(cookies, for: $0) }, forHTTPHeaderField: "Cookie")
            return next
        }
    }

    /// The `Cookie` header WebKit would send to `url` from `cookies`: domain, path, Secure, expiry.
    static func cookieHeader(_ cookies: [HTTPCookie], for url: URL) -> String? {
        guard let host = url.host()?.lowercased() else { return nil }
        let path = url.path.isEmpty ? "/" : url.path
        let https = url.scheme?.lowercased() == "https"
        let now = Date()
        let sent = cookies.filter { c in
            let domain = c.domain.lowercased()
            let hostMatch = domain.hasPrefix(".")
                ? host == domain.dropFirst() || host.hasSuffix(domain)
                : host == domain
            let p = c.path.isEmpty ? "/" : c.path
            let pathMatch = path == p || path.hasPrefix(p.hasSuffix("/") ? p : p + "/")
            return hostMatch && pathMatch && (!c.isSecure || https) && (c.expiresDate.map { $0 > now } ?? true)
        }
        // Longer paths first, as browsers send them.
        .sorted { $0.path.count > $1.path.count }
        return HTTPCookie.requestHeaderFields(with: sent)["Cookie"]
    }

    private static func textual(_ mime: String) -> Bool {
        mime.hasPrefix("text/") || mime.hasSuffix("+xml") || mime.hasSuffix("+json") || [
            "application/xhtml+xml", "application/xml", "application/json", "application/javascript",
            "application/x-javascript", "application/ecmascript",
        ].contains(mime)
    }

    private static func languages() -> String {
        Locale.preferredLanguages.prefix(4).enumerated().map { i, tag in
            i == 0 ? tag : "\(tag);q=\(String(format: "%.1f", 1 - Double(i) * 0.1))"
        }.joined(separator: ",")
    }

    /// The header's charset, else `<meta charset>` in the first 1 KB, else UTF-8 (bad bytes as U+FFFD).
    static func decode(_ data: Data, charset: String?) -> String {
        let name = charset ?? metaCharset(data)
        if let name {
            let cf = CFStringConvertIANACharSetNameToEncoding(name as CFString)
            if cf != kCFStringEncodingInvalidId {
                let encoding = String.Encoding(rawValue: CFStringConvertEncodingToNSStringEncoding(cf))
                if encoding != .utf8, let text = String(data: data, encoding: encoding) { return text }
            }
        }
        return String(decoding: data, as: UTF8.self)
    }

    private static func metaCharset(_ data: Data) -> String? {
        let head = String(decoding: data.prefix(1024), as: UTF8.self).lowercased()
        guard let at = head.range(of: "charset=") else { return nil }
        let rest = head[at.upperBound...].drop { $0 == "\"" || $0 == "'" }
        let name = rest.prefix { $0.isLetter || $0.isNumber || $0 == "-" || $0 == "_" }
        return name.isEmpty ? nil : String(name)
    }
}
