import UIKit

/// "0.1.0 (1)": the version and the build.
var appBuild: String {
    let build = Bundle.main.infoDictionary?["CFBundleVersion"] as? String ?? "1"
    return "\(appVersion) (\(build))"
}

/// About CTBrowser (Android `AboutScreen`, spec §3.7). Rate CTBrowser stays hidden until the
/// app has an App Store page.
@MainActor
final class AboutScreen: ListScreen {
    private weak var host: ScreenHost?

    init(host: ScreenHost) {
        self.host = host
        super.init(title: L("about_ctbrowser"))
    }

    override func build() {
        add(wordmarkRow())
        add(Tile(icon: "info.circle", title: L("version"), value: appBuild) { [weak self] in
            UIPasteboard.general.string = "CTBrowser \(appBuild)"
            self?.showSnack(L("copied"))
        })
        section(L("feedback"))
        add(Tile(icon: "ladybug", title: L("share_diagnostics"), subtitle: L("share_diagnostics_explained")) { [weak self] in
            self?.host?.show(.diagnostics)
        })
        section(L("open_source"))
        add(Tile(icon: "chevron.left.forwardslash.chevron.right", title: L("open_source_licences"),
                 subtitle: L("open_source_licences_explained")) { [weak self] in
            self?.host?.show(.licences)
        })
        add(Tile(icon: "checklist", title: L("filter_list_authors"), subtitle: L("filter_list_authors_explained")) { [weak self] in
            self?.host?.show(.listAuthors)
        })
    }
}

/// `licenses.json` from `tool/make_licenses.py --ios`: groups of parts, filter lists, and the
/// licence texts they share.
@MainActor
enum Licences {
    struct Part {
        let name: String
        let version: String
        let license: String
        let url: String
        let texts: [String]
    }

    struct Group {
        let id: String
        let parts: [Part]
    }

    private static var cached: [String: Any]?

    private static var data: [String: Any] {
        if let cached { return cached }
        let url = Bundle.main.url(forResource: "licenses", withExtension: "json")
        let value = url.flatMap { try? Data(contentsOf: $0) }.flatMap { try? JSONSerialization.jsonObject(with: $0) } as? [String: Any]
        cached = value ?? [:]
        return cached ?? [:]
    }

    static var groups: [Group] {
        let paragraphs = data["paragraphs"] as? [String] ?? []
        let texts = (data["texts"] as? [[Int]] ?? []).map { $0.map { paragraphs[$0] }.joined(separator: "\n\n") }
        return (data["groups"] as? [[String: Any]] ?? []).map { g in
            Group(id: g["id"] as? String ?? "", parts: (g["components"] as? [[String: Any]] ?? []).map { c in
                Part(name: c["name"] as? String ?? "", version: c["version"] as? String ?? "",
                     license: c["license"] as? String ?? "", url: c["url"] as? String ?? "",
                     texts: (c["texts"] as? [Int] ?? []).map { texts[$0] })
            })
        }
    }

    static var lists: [(title: String, url: String, license: String)] {
        (data["lists"] as? [[String: Any]] ?? []).map {
            ($0["title"] as? String ?? "", $0["url"] as? String ?? "", $0["license"] as? String ?? "")
        }
    }
}

/// Opens `url` in a new tab in front, from a screen.
@MainActor
private func openFromScreen(_ screen: UIViewController, _ host: ScreenHost?, _ url: String) {
    screen.navigationController?.popToRootViewController(animated: true)
    host?.browser.newTab(url: url, incognito: false)
}

@MainActor
final class LicencesScreen: ListScreen {
    private weak var host: ScreenHost?

    init(host: ScreenHost) {
        self.host = host
        super.init(title: L("open_source_licences"))
    }

    override func build() {
        for (g, group) in Licences.groups.enumerated() {
            let heading = switch group.id {
            case "rust": L("licences_rust")
            case "web": L("licences_web")
            default: L("licences_design")
            }
            section(heading)
            for (i, part) in group.parts.enumerated() {
                add(Tile(icon: "", title: part.name, subtitle: part.license, value: part.version.isEmpty ? nil : part.version) {
                    [weak self] in self?.host?.show(.licence(group: g, index: i))
                })
            }
        }
    }
}

/// One part: version, licence, where its source is, and the whole licence text.
@MainActor
final class LicenceScreen: ListScreen {
    private weak var host: ScreenHost?
    private let part: Licences.Part?

    /// The licence texts shown (tests).
    var texts: [String] { part?.texts ?? [] }

    init(host: ScreenHost, group: Int, index: Int) {
        self.host = host
        let groups = Licences.groups
        part = groups.indices.contains(group) && groups[group].parts.indices.contains(index) ? groups[group].parts[index] : nil
        super.init(title: part?.name ?? "")
    }

    override func build() {
        guard let part else { return }
        note(part.version.isEmpty ? L("licence_x", part.license) : L("version_x_licence_y", part.version, part.license))
        add(Tile(icon: "arrow.up.right.square", title: L("source"), value: URL(string: part.url)?.host() ?? part.url) {
            [weak self] in
            guard let self else { return }
            openFromScreen(self, self.host, part.url)
        })
        for text in part.texts { add(textBlock(text, mono: false)) }
    }
}

/// The filter lists and who writes them: each keeps its own licence.
@MainActor
final class ListCreditsScreen: ListScreen {
    private weak var host: ScreenHost?

    init(host: ScreenHost) {
        self.host = host
        super.init(title: L("filter_list_authors"))
    }

    override func build() {
        note(L("list_credits_note"))
        for list in Licences.lists {
            add(Tile(icon: "", title: list.title, subtitle: list.license) { [weak self] in
                guard let self else { return }
                openFromScreen(self, self.host, list.url)
            })
        }
        note(L("starter_list_credit"))
    }
}

/// The wordmark at the top of About, on the rows' 16 pt margins.
@MainActor
private func wordmarkRow() -> UIView {
    let mark = Theme.wordmark()
    let box = UIView()
    box.accessibilityLabel = "CTBrowser"
    box.addSubview(mark)
    NSLayoutConstraint.activate([
        mark.topAnchor.constraint(equalTo: box.topAnchor, constant: 12),
        mark.bottomAnchor.constraint(equalTo: box.bottomAnchor, constant: -16),
        mark.leadingAnchor.constraint(equalTo: box.layoutMarginsGuide.leadingAnchor),
        mark.trailingAnchor.constraint(lessThanOrEqualTo: box.layoutMarginsGuide.trailingAnchor),
    ])
    box.directionalLayoutMargins = NSDirectionalEdgeInsets(top: 0, leading: 16, bottom: 0, trailing: 16)
    return box
}

/// Selectable text in a field-coloured box: a licence, or the diagnostics report.
@MainActor
private func textBlock(_ text: String, mono: Bool) -> UIView {
    let view = UITextView()
    view.text = text
    view.font = mono ? .monospacedSystemFont(ofSize: 12, weight: .regular) : Theme.font(.label)
    view.textColor = Theme.color(.ink)
    view.backgroundColor = mono ? Theme.color(.field) : .clear
    view.layer.cornerRadius = mono ? 12 : 0
    view.isEditable = false
    view.isScrollEnabled = false
    view.textContainerInset = mono ? UIEdgeInsets(top: 12, left: 10, bottom: 12, right: 10) : UIEdgeInsets(top: 12, left: 0, bottom: 12, right: 0)
    view.translatesAutoresizingMaskIntoConstraints = false
    // The rows' 16 pt margins.
    let box = UIView()
    box.accessibilityLabel = ""
    box.addSubview(view)
    NSLayoutConstraint.activate([
        view.topAnchor.constraint(equalTo: box.topAnchor, constant: 4),
        view.bottomAnchor.constraint(equalTo: box.bottomAnchor, constant: -4),
        view.leadingAnchor.constraint(equalTo: box.leadingAnchor, constant: 16),
        view.trailingAnchor.constraint(equalTo: box.trailingAnchor, constant: -16),
    ])
    return box
}

/// "Share diagnostics": the whole report first, then the share sheet. With a page it is "Report a
/// broken site": the page's lines stand on top, and a switch puts the whole address there.
@MainActor
final class DiagnosticsScreen: ListScreen {
    private weak var host: ScreenHost?
    private let page: Diagnostics.Page?
    private let rest: String
    /// The whole address is in the report; off each time the screen opens.
    private var full = false

    /// What is on the screen, and so what is shared.
    var report: String { page.map { $0.lines(full: full) + "\n\n" + rest } ?? rest }

    init(host: ScreenHost, page: Diagnostics.Page? = nil) {
        self.host = host
        self.page = page
        rest = Diagnostics.report(tabs: host.browser.store.tabs.filter { !$0.incognito }.count)
        super.init(title: L(page == nil ? "share_diagnostics" : "report_a_broken_site"))
    }

    override func build() {
        note(L(page == nil ? "diagnostics_note" : "report_note"))
        if page != nil {
            add(Tile(icon: "link", title: L("include_the_full_address"), isOn: full, onSwitch: { [weak self] on in
                self?.full = on
                self?.reload()
            }))
        }
        add(textBlock(report, mono: true))
        var config = UIButton.Configuration.filled()
        config.title = L("share")
        config.baseBackgroundColor = Theme.color(.accent)
        config.baseForegroundColor = Theme.color(.onAccent)
        config.cornerStyle = .capsule
        config.contentInsets = NSDirectionalEdgeInsets(top: 14, leading: 24, bottom: 14, trailing: 24)
        let button = UIButton(configuration: config, primaryAction: UIAction { [weak self] _ in self?.share() })
        button.accessibilityLabel = L("share")
        let box = UIView()
        box.accessibilityLabel = L("share")
        button.translatesAutoresizingMaskIntoConstraints = false
        box.addSubview(button)
        NSLayoutConstraint.activate([
            button.topAnchor.constraint(equalTo: box.topAnchor, constant: 8),
            button.bottomAnchor.constraint(equalTo: box.bottomAnchor, constant: -8),
            button.leadingAnchor.constraint(equalTo: box.leadingAnchor, constant: 16),
            button.trailingAnchor.constraint(equalTo: box.trailingAnchor, constant: -16),
        ])
        add(box)
    }

    private func share() {
        let sheet = UIActivityViewController(activityItems: [ReportItem(report)], applicationActivities: nil)
        sheet.popoverPresentationController?.sourceView = view
        present(sheet, animated: true)
    }
}

/// The report as text, with a subject for Mail.
private final class ReportItem: NSObject, UIActivityItemSource {
    let text: String
    let subject = L("diagnostics_subject")

    @MainActor init(_ text: String) {
        self.text = text
    }

    func activityViewControllerPlaceholderItem(_ controller: UIActivityViewController) -> Any { text }

    func activityViewController(_ controller: UIActivityViewController, itemForActivityType type: UIActivity.ActivityType?) -> Any? {
        text
    }

    func activityViewController(_ controller: UIActivityViewController, subjectForActivityType type: UIActivity.ActivityType?) -> String {
        subject
    }
}

/// The report behind "Share diagnostics" (docs/07 §6, ADR-27, Android `Diagnostics`): versions,
/// the settings that change how pages load, the health of each filter list and the core's error
/// log. No web address, history, bookmark or anything typed; addresses inside errors keep their
/// host only.
@MainActor
enum Diagnostics {
    private static let urlRest = try! NSRegularExpression(pattern: #"([A-Za-z][A-Za-z0-9+.\-]*://[^/\s?#"'<>]+)[/?#][^\s"'<>]*"#)

    static func withoutPaths(_ text: String) -> String {
        urlRest.stringByReplacingMatches(in: text, range: NSRange(text.startIndex..., in: text), withTemplate: "$1/…")
    }

    /// The page a report is about: its address, its blocked requests, and what holds on it.
    struct Page {
        var url: String
        var blocked: Int
        var adblock: Bool
        var dataSaver: Bool

        /// The site alone, or the `full` address; never a name or password in it.
        func lines(full: Bool) -> String {
            let start = url.range(of: "://")?.upperBound ?? url.startIndex
            let end = url[start...].firstIndex { "/?#".contains($0) } ?? url.endIndex
            let host = url[start..<end].split(separator: "@", omittingEmptySubsequences: false).last ?? ""
            func on(_ value: Bool) -> String { value ? "on" : "off" }
            return """
            Page \(url[..<start])\(host)\(full ? String(url[end...]) : "/…")
              blocked \(blocked), ad blocking here \(on(adblock)), data saver here \(on(dataSaver))
            """
        }
    }

    static func report(tabs: Int) -> String {
        head(tabs: tabs) + "\n\n" + rest()
    }

    private static func head(tabs: Int) -> String {
        let s = AppSettings.all
        func on(_ key: String) -> String { (s[key] as? Bool ?? false) ? "on" : "off" }
        let flavor = (Bundle.main.bundleIdentifier ?? "").hasSuffix(".dev") ? "dev" : "prod"
        var machine = utsname()
        uname(&machine)
        let model = withUnsafeBytes(of: &machine.machine) { String(decoding: $0.prefix { $0 != 0 }, as: UTF8.self) }
        let ram = ProcessInfo.processInfo.physicalMemory / 1_048_576
        let live = s["max_live_tabs"] as? Int ?? 0
        let dns = (s["secure_dns"] as? String ?? "off").hasPrefix("https://") ? "custom" : s["secure_dns"] as? String ?? "off"
        let only = dns != "off" && s["secure_dns_strict"] as? Bool == true ? " (only)" : ""
        return """
        CTBrowser \(appBuild), \(flavor)
        iOS \(UIDevice.current.systemVersion), \(model), \(ram) MB RAM
        Language \(Locale.current.identifier(.bcp47))

        Settings
          ad blocking \(on("adblock")), hide empty ad spaces \(on("cosmetic")), level \(s["filter_preset"] as? String ?? "?")
          secure DNS \(dns)\(only), https-first \(on("https_first")), do not track \(on("do_not_track"))
          javascript \(on("javascript")), pop-ups \(on("popups")), desktop sites \(on("desktop_mode_default"))
          theme \(s["theme"] as? String ?? "?"), text size \(s["text_zoom"] as? Int ?? 100)%, tabs kept in memory \(live == 0 ? "automatic" : "\(live)"), tabs open \(tabs)
        """
    }

    private static func rest() -> String {
        let lists = (try? CtCore.call("filters.listFilters") as? [[String: Any]]) ?? []
        let on = lists.filter { $0["enabled"] as? Bool ?? false }
        let day = DateFormatter()
        day.locale = Locale(identifier: "en_US_POSIX")
        day.timeZone = TimeZone(identifier: "UTC")
        day.dateFormat = "yyyy-MM-dd"
        var out = ["Filter lists (\(on.count) of \(lists.count) on)"]
        for l in on {
            let rules = (l["rule_count"] as? Int).map { "\($0) rules" } ?? "no rules yet"
            let updated = (l["last_updated_at"] as? NSNumber).map {
                "updated " + day.string(from: Date(timeIntervalSince1970: $0.doubleValue / 1000))
            } ?? "never updated"
            let error = (l["last_error"] as? String).map { ", error: " + withoutPaths($0) } ?? ""
            out.append("  \(l["id"] as? String ?? "?"): \(rules), \(updated)\(error)")
        }
        out.append("")
        out.append("Error log")
        let log = panicLog((Core.current ?? Core.dataDir).appending(path: "logs", directoryHint: .isDirectory))
        let lines = log.split(separator: "\n").filter { !$0.trimmingCharacters(in: .whitespaces).isEmpty }
        out += lines.isEmpty ? ["  (empty)"] : lines.map { "  " + withoutPaths(String($0)) }
        return out.joined(separator: "\n")
    }

    /// The last 100 lines of `panic.log` and the file it moved aside (rust infra::panic_log).
    static func panicLog(_ dir: URL) -> String {
        let lines = ["panic.log.1", "panic.log"].flatMap { name -> [Substring] in
            guard let text = try? String(contentsOf: dir.appending(path: name), encoding: .utf8) else { return [] }
            return text.split(separator: "\n", omittingEmptySubsequences: false)
        }
        return lines.suffix(100).joined(separator: "\n")
    }
}
