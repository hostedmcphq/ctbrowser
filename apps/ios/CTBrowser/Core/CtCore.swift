import CtCoreFFI
import Foundation

/// An `{"err": {"kind", "message"}}` answer of the core (docs/03 §3).
struct CtError: Error, Equatable {
    let kind: String
    let message: String
}

/// The C ABI of the Rust core (rust/src/platform/apple.rs, ADR-25). The typed functions are the
/// per-navigation path and may run on any thread; `call` is the JSON door to everything else.
enum CtCore {
    /// Reads a string the core returned and gives it back.
    private static func take(_ p: UnsafeMutablePointer<CChar>?) -> String? {
        guard let p else { return nil }
        defer { ct_string_free(p) }
        return String(cString: p)
    }

    /// `ok` of an answer (nil for JSON null), or the `err` as `CtError`.
    private static func unwrap(_ json: String?) throws -> Any? {
        guard let data = json?.data(using: .utf8),
              let answer = try JSONSerialization.jsonObject(with: data) as? [String: Any]
        else { throw CtError(kind: "Bridge", message: "no answer from the core") }
        if let err = answer["err"] as? [String: Any] {
            throw CtError(kind: err["kind"] as? String ?? "", message: err["message"] as? String ?? "")
        }
        let ok = answer["ok"]
        return ok is NSNull ? nil : ok
    }

    static func initCore(_ configJson: String) throws -> Any? {
        try unwrap(take(ct_init(configJson)))
    }

    static func call(_ method: String, _ args: [String: Any] = [:]) throws -> Any? {
        let data = try JSONSerialization.data(withJSONObject: args)
        return try unwrap(take(ct_call(method, String(decoding: data, as: UTF8.self))))
    }

    /// `call` with the `ok` value decoded into `T` (snake_case keys), for values that cross threads.
    static func call<T: Decodable>(_ method: String, _ args: [String: Any] = [:], as type: T.Type) throws -> T {
        let ok = try call(method, args) ?? NSNull()
        let data = try JSONSerialization.data(withJSONObject: ok, options: .fragmentsAllowed)
        let decoder = JSONDecoder()
        decoder.keyDecodingStrategy = .convertFromSnakeCase
        return try decoder.decode(T.self, from: data)
    }

    /// `link` as it is copied or shared: without `utm_…`, `fbclid` and the like.
    static func cleanLink(_ link: String) -> String {
        (try? call("omnibox.cleanLink", ["link": link]) as? String) ?? link
    }

    /// nil to go ahead, "" when a rule blocks the page, else the address without tracking parameters.
    static func checkNavigation(_ url: String) -> String? {
        take(ct_check_navigation(url))
    }

    /// True for a pop-up ad to close (docs/09 §3.7).
    static func checkPopup(_ url: String, opener: String, tab: Int32) -> Bool {
        ct_check_popup(url, opener, tab)
    }

    static func hostScript(_ url: String) -> String? {
        take(ct_host_script(url))
    }

    static func cosmeticJson(_ url: String) -> String? {
        take(ct_cosmetic_json(url))
    }

    static func resetTab(_ tab: Int32) {
        ct_reset_tab(tab)
    }

    static func applyList(id: String, status: Int, body: Data?, etag: String?, lastModified: String?) throws -> Any? {
        let answer = (body ?? Data()).withUnsafeBytes { raw in
            take(ct_apply_list(id, Int32(status), raw.bindMemory(to: UInt8.self).baseAddress, raw.count, etag, lastModified))
        }
        return try unwrap(answer)
    }

    static func applyInclude(id: String, url: String, body: Data?) throws -> Any? {
        let answer = (body ?? Data()).withUnsafeBytes { raw in
            take(ct_apply_include(id, url, raw.bindMemory(to: UInt8.self).baseAddress, raw.count))
        }
        return try unwrap(answer)
    }
}
