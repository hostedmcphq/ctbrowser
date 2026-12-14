import Foundation
import WebKit

/// The shield count on iOS (docs/decisions/2026-12-04-minggu23-24-ios-browser.md §2). WebKit
/// does not say which requests its rule lists blocked, so a page script collects the addresses
/// the page asks for and Rust checks them with the same filters (`adblock.checkRequest`), which
/// also counts them for the tab and for `stats_daily`. An estimate: requests made by CSS, fonts
/// and other frames are not seen.
enum Shield {
    /// Main frame, document start, page world (to see `fetch`, XHR and beacons).
    static let script = #"""
        (function(){if(window.top!==window||window.__ctRes)return;window.__ctRes=1;
        var h=window.webkit&&webkit.messageHandlers&&webkit.messageHandlers.ctRes;if(!h)return;
        var seen=new Set(),q=[],t=0;
        function add(u,k){if(!u)return;try{var a=new URL(u,document.baseURI);if(a.protocol!=='http:'&&a.protocol!=='https:')return;u=a.href}catch(e){return}
        if(seen.has(u)||seen.size>3000)return;seen.add(u);q.push([u,k]);if(!t)t=setTimeout(flush,500)}
        function flush(){t=0;if(!q.length)return;h.postMessage({h:location.href,r:q.splice(0,500)});if(q.length)t=setTimeout(flush,500)}
        var K={IMG:'img',SCRIPT:'script',IFRAME:'frame',LINK:'css',SOURCE:'img',VIDEO:'img',AUDIO:'img',EMBED:'frame',OBJECT:'frame'};
        function el(n){var k=K[n.tagName];if(!k)return;if(n.tagName==='LINK'){if(/stylesheet/i.test(n.rel||''))add(n.href,k)}else add(n.src||n.data,k)}
        function scan(r){if(r.nodeType!==1)return;el(r);var l=r.querySelectorAll('img,script[src],iframe[src],link[rel~=stylesheet],source[src],video[src],audio[src],embed,object');for(var i=0;i<l.length;i++)el(l[i])}
        new MutationObserver(function(m){for(var i=0;i<m.length;i++){var x=m[i];if(x.type==='attributes')el(x.target);else for(var j=0;j<x.addedNodes.length;j++)scan(x.addedNodes[j])}})
        .observe(document,{childList:true,subtree:true,attributes:true,attributeFilter:['src','href']});
        var f=window.fetch;if(f)window.fetch=function(i){try{add(typeof i==='string'?i:(i&&i.url),'xhr')}catch(e){}return f.apply(this,arguments)};
        var o=XMLHttpRequest.prototype.open;XMLHttpRequest.prototype.open=function(m,u){try{add(String(u),'xhr')}catch(e){}return o.apply(this,arguments)};
        var b=navigator.sendBeacon;if(b)navigator.sendBeacon=function(u){try{add(String(u),'beacon')}catch(e){}return b.apply(navigator,arguments)};
        })();
        """#

    /// The `Accept` that makes Rust guess the element's type (docs/09 §3.3).
    static func accept(_ kind: String) -> String {
        switch kind {
        case "img": "image/*"
        case "css": "text/css"
        case "frame": "text/html"
        case "xhr": "application/json"
        default: "*/*"
        }
    }

    /// Checks one batch of `tab`, then reads its counters. A batch of an older page (another
    /// `generation`) counts nothing.
    @MainActor
    static func count(_ requests: [(url: String, kind: String)], source: String, tab: Tab, generation: Int) async {
        guard generation == tab.generation, !requests.isEmpty else { return }
        let id = tab.runtimeId
        let batch = requests.map { [$0.url, $0.kind] }
        let stats = await Task.detached(priority: .utility) { () -> (Int, Int)? in
            for r in batch {
                _ = try? CtCore.call("adblock.checkRequest", ["req": [
                    "url": r[0], "source_url": source, "is_main_frame": false, "accept": accept(r[1]), "tab_id": id,
                ]])
            }
            guard let s = try? CtCore.call("adblock.tabStats", ["tab_id": id]) as? [String: Any] else { return nil }
            return (s["blocked"] as? Int ?? 0, s["trackers"] as? Int ?? 0)
        }.value
        guard generation == tab.generation, let stats else { return }
        tab.blocked = stats.0
        tab.trackers = stats.1
    }
}

/// `ctRes` of one tab.
@MainActor
final class ShieldHandler: NSObject, WKScriptMessageHandler {
    private weak var tab: Tab?
    private let changed: (Tab) -> Void

    init(tab: Tab, changed: @escaping (Tab) -> Void) {
        self.tab = tab
        self.changed = changed
    }

    func userContentController(_ userContentController: WKUserContentController, didReceive message: WKScriptMessage) {
        guard message.frameInfo.isMainFrame, let tab, let body = message.body as? [String: Any],
              let source = body["h"] as? String, let rows = body["r"] as? [[String]] else { return }
        let requests = rows.prefix(500).compactMap { row in
            row.count == 2 && row[0].count <= 4096 ? (url: row[0], kind: row[1]) : nil
        }
        let generation = tab.generation
        Task { [changed] in
            await Shield.count(requests, source: source, tab: tab, generation: generation)
            changed(tab)
        }
    }
}
