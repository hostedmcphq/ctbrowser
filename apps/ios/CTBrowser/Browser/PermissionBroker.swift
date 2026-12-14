import WebKit

/// Camera and microphone for sites (Android `PermissionBroker`, docs/decisions/2026-12-05-minggu25-26-ios-fitur-halaman.md
/// §3.9): a stored Block denies, a stored Allow grants, anything else asks with an Allow/Block sheet
/// and remembers the answer. Incognito keeps a site's Block, asks again where a normal tab allowed,
/// and saves nothing. iOS asks for the camera or microphone itself once a site is granted.
@MainActor
final class PermissionBroker {
    /// The Allow/Block sheet: true or false, nil when it closed without an answer.
    var ask: ((_ site: String, _ permissions: [String], _ incognito: Bool) async -> Bool?)?

    /// `permissions`: the core's names, "Camera" and/or "Microphone". `canAsk`: false for a tab
    /// that is not on screen, which is denied instead of asked.
    func decide(url: String, permissions: [String], incognito: Bool, canAsk: Bool = true) async -> WKPermissionDecision {
        guard !permissions.isEmpty else { return .deny }
        let states = permissions.map { p -> String in
            let state = (try? CtCore.call("sites.sitePermission", ["url": url, "permission": p]) as? String) ?? "Default"
            return incognito && state == "Allow" ? "Default" : state
        }
        if states.contains("Block") { return .deny }
        if states.allSatisfy({ $0 == "Allow" }) { return .grant }
        guard canAsk, let ask, let answer = await ask(Browser.domain(of: url), permissions, incognito) else { return .deny }
        if !incognito {
            for (p, state) in zip(permissions, states) where state == "Default" {
                _ = try? CtCore.call("sites.setSitePermission",
                                     ["url_or_host": url, "permission": p, "state": answer ? "Allow" : "Block"])
            }
        }
        return answer ? .grant : .deny
    }

    /// "your camera", "your microphone" or "your camera and microphone".
    static func label(_ permissions: [String]) -> String {
        switch (permissions.contains("Camera"), permissions.contains("Microphone")) {
        case (true, true): L("your_camera_and_microphone")
        case (true, false): L("your_camera")
        default: L("your_microphone")
        }
    }

    /// WebKit's capture type in the core's names.
    static func permissions(for type: WKMediaCaptureType) -> [String] {
        switch type {
        case .camera: ["Camera"]
        case .microphone: ["Microphone"]
        case .cameraAndMicrophone: ["Camera", "Microphone"]
        @unknown default: []
        }
    }
}
