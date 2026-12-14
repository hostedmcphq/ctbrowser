import WebKit
import XCTest
@testable import CTBrowser

/// Page loads with Secure DNS off and on, against live sites (docs/09 §10.4). Skipped unless the
/// run sets `TEST_RUNNER_BI_MEASURE=1`; needs the internet.
@MainActor
final class MeasureTests: XCTestCase {
    private let sites = ["https://example.com/", "https://www.wikipedia.org/", "https://www.kompas.com/",
                         "https://github.com/", "https://duckduckgo.com/"]
    private let dns = SecureDns.shared

    override func setUp() async throws {
        try XCTSkipUnless(ProcessInfo.processInfo.environment["CT_MEASURE"] == "1", "set TEST_RUNNER_BI_MEASURE=1")
        try TestCore.start()
        try Harness.useList("! nothing\n")
    }

    override func tearDown() async throws {
        AppSettings.set("secure_dns", "off")
        AppSettings.set("https_first", true)
        dns.apply(choice: "off", strict: false)
    }

    /// Seconds until the page stopped loading, in a fresh incognito store (cold HTTP cache); nil
    /// when it failed (a network that blocks the site by DNS: DuckDuckGo in Indonesia, 01 ADR).
    private func load(_ url: String) async throws -> Double? {
        let browser = try await Harness.browser(rules: false)
        let start = Date()
        let tab = browser.newTab(url: url, incognito: true)
        try await waitUntil(15) { tab.web != nil }
        let web = try XCTUnwrap(tab.web)
        try await Task.sleep(for: .milliseconds(100))
        try await waitUntil(45) { tab.error != nil || (!web.isLoading && web.url != nil) }
        let seconds = Date().timeIntervalSince(start)
        defer { _ = browser.close(tab) }
        if let error = tab.error {
            print("MEASURE failed \(url): \(error)")
            return nil
        }
        return seconds
    }

    private func median(_ values: [Double]) -> Double? { values.isEmpty ? nil : values.sorted()[values.count / 2] }

    private func text(_ value: Double?) -> String { value.map { String(format: "%.2f s", $0) } ?? "failed" }

    func testSecureDnsTiming() async throws {
        var results: [String: [String: Double]] = [:]
        for choice in ["off", "cloudflare"] {
            dns.apply(choice: choice, strict: false)
            if choice != "off" { try await waitUntil(15) { self.dns.ready && self.dns.active } }
            for site in sites {
                var times: [Double?] = []
                for _ in 0..<3 { times.append(try await load(site)) }
                let middle = median(times.compactMap { $0 })
                results[site, default: [:]][choice] = middle
                print("MEASURE \(choice) \(site) median \(text(middle)) (\(times.map(text).joined(separator: ", ")))")
            }
        }
        for site in sites {
            if let off = results[site]?["off"], let on = results[site]?["cloudflare"] {
                print(String(format: "MEASURE delta %@ %+.2f s", site, on - off))
            }
        }
        XCTAssertTrue(sites.allSatisfy { results[$0]?["cloudflare"] != nil }, "every site loads through Secure DNS")
    }

    /// A live http-only site through the Secure DNS proxy (Task 1 ruling: the spike's http failure
    /// did not reproduce locally).
    func testHttpSiteThroughSecureDns() async throws {
        AppSettings.set("https_first", false)
        dns.apply(choice: "cloudflare", strict: true)
        try await waitUntil(15) { self.dns.ready && self.dns.active }
        let seconds = try await load("http://httpforever.com/")
        print("MEASURE http httpforever.com through Secure DNS (only) \(text(seconds))")
        XCTAssertNotNil(seconds)
    }
}
