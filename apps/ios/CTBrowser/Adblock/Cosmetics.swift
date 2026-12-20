import Foundation
import WebKit

/// Cosmetic filtering (docs/06 §8.3, docs/09 §3.8): the same scripts as Android's HostScripts.kt.
/// Before each main-frame navigation the user scripts are rebuilt: the `ctGeneric` shim and
/// `generic_hide.js` (class and id names → `adblock.hiddenSelectors`), the host script of the
/// target, kept to its host, and a fallback that asks for the payload when no host script ran
/// (a server redirect to another host).
@MainActor
final class Cosmetics: NSObject, WKScriptMessageHandlerWithReply {
    private let genericSource: String
    /// Other document-start scripts of the main frame (the shield counter), kept with these.
    private let extra: [String]
    /// Scripts for every frame on a network that is metered or not, read at each navigation (`PrivacyScripts`).
    private let frameScripts: @MainActor (Bool) -> [String]

    init(genericSource: String, extra: [String] = [],
         frameScripts: @escaping @MainActor (Bool) -> [String] = PrivacyScripts.current(metered:)) {
        self.genericSource = genericSource
        self.extra = extra
        self.frameScripts = frameScripts
    }

    /// With `generic_hide.js` from the app bundle (one source, shared with Android).
    static func bundled(extra: [String] = []) -> Cosmetics {
        let url = Bundle.main.url(forResource: "generic_hide", withExtension: "js")
        return Cosmetics(genericSource: url.flatMap { try? String(contentsOf: $0, encoding: .utf8) } ?? "", extra: extra)
    }

    func attach(_ controller: WKUserContentController, metered: Bool = false) {
        controller.addScriptMessageHandler(self, contentWorld: .page, name: "ctGeneric")
        controller.addScriptMessageHandler(self, contentWorld: .page, name: "ctCosmetic")
        install(controller, hostScript: nil, metered: metered)
    }

    /// Prepares a main-frame navigation to `url`. My scripts for its origin come too, each a script
    /// of its own behind its own address guard, never in an incognito tab (docs/superpowers/specs/2026-12-19-five-features-design.md §5).
    func prepare(_ controller: WKUserContentController, for url: URL, incognito: Bool, metered: Bool) {
        guard let scheme = url.scheme?.lowercased(), scheme == "http" || scheme == "https",
              let host = url.host() else { return }
        let source = CtCore.hostScript(url.absoluteString)
        let hostPort = url.port.map { "\(host):\($0)" } ?? host
        let guarded = source.map { "if(location.host===\(Self.jsString(hostPort))){\n\($0)\n}" }
        let users = incognito ? [] : (try? CtCore.call("scripts.forUrl", ["url": url.absoluteString])) as? [String] ?? []
        install(controller, hostScript: guarded, users: users, metered: metered)
    }

    private func install(_ controller: WKUserContentController, hostScript: String?, users: [String] = [], metered: Bool) {
        controller.removeAllUserScripts()
        var sources = extra + [Self.shim, genericSource]
        if let hostScript { sources.append(hostScript) }
        sources.append(Self.fallback)
        sources += users
        // Before the page's own scripts in every frame, so none of them sees the API first.
        for source in frameScripts(metered) {
            controller.addUserScript(WKUserScript(source: source, injectionTime: .atDocumentStart,
                                                  forMainFrameOnly: false, in: .page))
        }
        for source in sources where !source.isEmpty {
            controller.addUserScript(WKUserScript(source: source, injectionTime: .atDocumentStart,
                                                  forMainFrameOnly: true, in: .page))
        }
        // The browser's own record of the element under the finger, out of the page's reach (§3.2).
        controller.addUserScript(WKUserScript(source: PageActions.touchScript, injectionTime: .atDocumentStart,
                                              forMainFrameOnly: true, in: .defaultClient))
    }

    func userContentController(
        _ userContentController: WKUserContentController,
        didReceive message: WKScriptMessage,
        replyHandler: @escaping @MainActor @Sendable (Any?, String?) -> Void
    ) {
        guard message.frameInfo.isMainFrame else { return replyHandler(nil, nil) }
        switch message.name {
        case "ctGeneric":
            guard let body = message.body as? String, let data = body.data(using: .utf8),
                  let req = try? JSONSerialization.jsonObject(with: data) as? [String: Any],
                  let href = req["href"] as? String, href.count <= 2048
            else { return replyHandler(nil, nil) }
            let css = try? CtCore.call("adblock.hiddenSelectors", [
                "url": href, "classes": Self.names(req["classes"]), "ids": Self.names(req["ids"]),
            ]) as? String
            replyHandler(css?.isEmpty == false ? css : nil, nil)
        case "ctCosmetic":
            guard let href = message.body as? String, href.count <= 2048,
                  let json = CtCore.cosmeticJson(href)?.data(using: .utf8)
            else { return replyHandler(nil, nil) }
            replyHandler(try? JSONSerialization.jsonObject(with: json), nil)
        default:
            replyHandler(nil, nil)
        }
    }

    /// At most 500 names of at most 256 characters (docs/07 §4.1).
    private static func names(_ value: Any?) -> [String] {
        ((value as? [Any]) ?? []).compactMap { $0 as? String }
            .filter { !$0.isEmpty && $0.count <= 256 }.prefix(500).map { $0 }
    }

    private static func jsString(_ s: String) -> String {
        let data = (try? JSONSerialization.data(withJSONObject: s, options: .fragmentsAllowed)) ?? Data("\"\"".utf8)
        return String(decoding: data, as: UTF8.self)
    }

    /// `ctGeneric` as generic_hide.js expects it on Android (postMessage, then onmessage with the CSS).
    private static let shim = """
        window.ctGeneric={onmessage:null,postMessage:function(m){webkit.messageHandlers.ctGeneric.postMessage(m)\
        .then(function(r){if(r&&window.ctGeneric.onmessage)window.ctGeneric.onmessage({data:r})})}};
        """

    /// Android's HostScripts.FALLBACK with an asynchronous answer (WebKit has no synchronous bridge),
    /// with the core's procedural runner for the payload's `procedural` rules. Built once, after
    /// the core started.
    private static let fallback = fallbackTemplate.replacingOccurrences(
        of: "__CT_RUNNER__", with: (try? CtCore.call("adblock.proceduralRunner")) as? String ?? "function(){}")

    private static let fallbackTemplate = #"""
        (function(){if(window.top!==window||window.__ctHost)return;window.__ctHost=1;
        var h=window.webkit&&webkit.messageHandlers&&webkit.messageHandlers.ctCosmetic;if(!h)return;
        var run=__CT_RUNNER__;
        h.postMessage(location.href).then(function(p){if(!p)return;if(p.generichide)window.__ctGenericHide=true;
        if(p.css){var s=document.createElement('style');s.textContent=p.css;(document.head||document.documentElement).appendChild(s)}
        if(p.procedural&&p.procedural.length)run(p.procedural);
        if(p.script){try{(0,eval)('(function(){\nconst scriptletGlobals = {};\n'+p.script+'\n})();')}catch(e){}}});})();
        """#
}
