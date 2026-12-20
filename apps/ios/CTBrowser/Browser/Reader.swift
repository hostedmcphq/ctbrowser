import Foundation
import WebKit

/// What Readability found on a page.
struct Article: Equatable {
    let title: String
    let byline: String
    let site: String
    let html: String
    let lang: String
    let rtl: Bool
}

/// Simplified view (Android `Reader.kt`, docs/decisions/2026-12-05-minggu25-26-ios-fitur-halaman.md
/// §3.5): Mozilla Readability 0.6.0 (Apache 2.0), the same files as Android, runs in
/// `.defaultClient` so the page neither sees nor changes it. Each script is wrapped in a function
/// so it leaves no globals behind and a page's own `module` cannot catch its export.
@MainActor
enum Reader {
    private static func bundled(_ name: String) -> String {
        Bundle.main.url(forResource: name, withExtension: "js").flatMap { try? String(contentsOf: $0, encoding: .utf8) } ?? ""
    }

    private static let readerableJs = "var module;" + bundled("Readability-readerable")
        + "\ntry{return isProbablyReaderable(document)}catch(e){return false}"

    private static let parseJs = "var module;" + bundled("Readability")
        // Nothing plays or loads ahead by itself in the article, and each can be started without the page's script.
        + "\ntry{var d=document.cloneNode(true);d.querySelectorAll('video,audio').forEach(function(m){"
        + "m.removeAttribute('autoplay');m.setAttribute('preload','none');m.setAttribute('controls','')});"
        + "var a=new Readability(d).parse();"
        + "return a&&a.content?{title:a.title||'',byline:a.byline||'',site:a.siteName||'',"
        + "content:a.content,lang:a.lang||'',dir:a.dir||''}:null}catch(e){return null}"

    /// Readability's quick check after each page: is there an article worth offering?
    static func check(_ web: WKWebView) async -> Bool {
        (try? await web.callAsyncJavaScript(readerableJs, contentWorld: .defaultClient)) as? Bool ?? false
    }

    /// The article on `web`'s page, or nil when Readability finds none.
    static func parse(_ web: WKWebView) async -> Article? {
        guard let o = (try? await web.callAsyncJavaScript(parseJs, contentWorld: .defaultClient)) as? [String: Any],
              let html = o["content"] as? String, !html.isEmpty else { return nil }
        func s(_ key: String) -> String { o[key] as? String ?? "" }
        return Article(title: s("title"), byline: s("byline"), site: s("site"), html: html, lang: s("lang"),
                       rtl: s("dir").lowercased() == "rtl")
    }

    static func escape(_ s: String) -> String {
        s.replacingOccurrences(of: "&", with: "&amp;").replacingOccurrences(of: "<", with: "&lt;")
            .replacingOccurrences(of: ">", with: "&gt;").replacingOccurrences(of: "\"", with: "&quot;")
            .replacingOccurrences(of: "'", with: "&#39;")
    }

    /// The site's domain as the address bar shows it.
    static func domain(_ url: String) -> String {
        let domain = Browser.domain(of: url)
        return domain.isEmpty ? url : domain
    }

    /// The article as a page of its own (Android `Reader.page`): the app's paper and ink, one
    /// readable column. The CSP lets images and styles in and nothing else; the reader web view
    /// runs no script anyway. Every field but the article's own markup is escaped.
    static func page(_ a: Article, url: String, dark: Bool) -> String {
        func hex(_ t: Theme.Token) -> String { Theme.hex(t, dark: dark) }
        let site = a.site.trimmingCharacters(in: .whitespaces).isEmpty ? domain(url) : a.site
        var meta: [String] = []
        for part in [site, a.byline] where !part.trimmingCharacters(in: .whitespaces).isEmpty && !meta.contains(part) {
            meta.append(part)
        }
        let langOk = a.lang.range(of: "^[A-Za-z]{2,3}(-[A-Za-z0-9]{1,8})*$", options: .regularExpression) != nil
        let lang = langOk ? " lang=\"\(a.lang)\"" : ""
        let metaHtml = meta.isEmpty ? "" : "<div class=\"meta\">\(escape(meta.joined(separator: " · ")))</div>"
        return """
            <!doctype html><html\(lang) dir="\(a.rtl ? "rtl" : "ltr")"><head><meta charset="utf-8">
            <meta name="viewport" content="width=device-width,initial-scale=1">
            <meta http-equiv="Content-Security-Policy" content="default-src 'none'; img-src http: https: data:; media-src http: https:; style-src 'unsafe-inline'">
            <title>\(escape(a.title))</title>
            <style>
            :root{color-scheme:\(dark ? "dark" : "light")}
            body{margin:0;padding:20px 20px 72px;background:\(hex(.paper));color:\(hex(.ink));font:18px/1.55 -apple-system,sans-serif;overflow-wrap:break-word}
            main{max-width:38em;margin:0 auto}
            h1{font-size:1.55em;line-height:1.25;margin:.2em 0 .35em}
            .meta{color:\(hex(.inkMuted));font-size:.85em;margin-bottom:1.8em}
            h2,h3,h4{line-height:1.3;margin:1.6em 0 .5em}
            img,video,svg,figure,iframe{max-width:100%;height:auto}
            figure{margin:1.4em 0}figcaption{color:\(hex(.inkMuted));font-size:.85em;margin-top:.4em}
            a{color:\(hex(.accent))}
            pre{white-space:pre-wrap;font-size:.85em}code{font-size:.9em}
            blockquote{margin:1.2em 0;padding-left:1em;border-left:3px solid \(hex(.line));color:\(hex(.inkMuted))}
            table{border-collapse:collapse;display:block;overflow-x:auto;max-width:100%}td,th{border:1px solid \(hex(.line));padding:.3em .5em}
            hr{border:0;border-top:1px solid \(hex(.line))}
            </style></head><body><main><h1>\(escape(a.title))</h1>\(metaHtml)
            \(a.html)</main></body></html>
            """
    }
}
