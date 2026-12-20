import Foundation

/// Document-start scripts for every frame (docs/decisions/2026-12-07-setelan-via.md §5.4): the
/// Global Privacy Control signal, no WebRTC when the person chose so, and videos that wait while the
/// data saver holds them. Read at each main-frame navigation, so a changed setting holds from the
/// next page on.
@MainActor
enum PrivacyScripts {
    /// `navigator.globalPrivacyControl`, as Android's `GPC_JS`.
    static let gpc = """
        try{Object.defineProperty(Navigator.prototype,'globalPrivacyControl',{get:function(){return true;},configurable:true,enumerable:true});}catch(e){}
        """

    /// `no_webrtc.js`, one source with Android.
    static let noWebrtc: String = Bundle.main.url(forResource: "no_webrtc", withExtension: "js")
        .flatMap { try? String(contentsOf: $0, encoding: .utf8) } ?? ""

    static func current(metered: Bool) -> [String] {
        var out: [String] = []
        if AppSettings.bool("gpc") { out.append(gpc) }
        if AppSettings.bool("block_webrtc"), !noWebrtc.isEmpty { out.append(noWebrtc) }
        if DataSaver.holds(metered: metered) { out.append(DataSaver.videoScript) }
        return out
    }
}
