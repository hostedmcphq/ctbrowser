@testable import CTBrowser
import WebKit
import XCTest

/// Profiles as in Chrome (docs/superpowers/specs/2026-12-19-profiles-design.md): web data, tabs
/// and lists of their own, one open at a time.
@MainActor
final class ProfilesTests: XCTestCase {
    private var window: UIWindow!
    private var vc: BrowserViewController!
    private let profiles = Profiles.shared

    override func setUp() async throws {
        try TestCore.start()
        profiles.refresh()
        vc = BrowserViewController(autoUpdate: false, restoreSession: false)
        let scene = try XCTUnwrap(UIApplication.shared.connectedScenes.first as? UIWindowScene)
        window = UIWindow(windowScene: scene)
        window.rootViewController = AppNavigationController(rootViewController: vc)
        window.makeKeyAndVisible()
        vc.loadViewIfNeeded()
    }

    override func tearDown() async throws {
        if profiles.active.id != Profiles.main {
            vc.browser.closeAll(incognito: true)
            vc.switchProfile(Profiles.main)
        }
        for p in profiles.all where !p.isMain { await (try? profiles.delete(p.id))?.value }
        AppSettings.set("restore_tabs", true)
        window.isHidden = true
        window = nil
        vc = nil
    }

    private func sheet() async throws -> Sheet {
        try await waitUntil(5) { (self.vc.navigationController?.presentedViewController as? Sheet)?.isBeingPresented == false }
        return try XCTUnwrap(vc.navigationController?.presentedViewController as? Sheet)
    }

    private func cookies(_ id: String) async -> [String] {
        await profiles.store(id).httpCookieStore.allCookies().map(\.name)
    }

    private func setCookie(_ name: String, in id: String) async throws {
        let cookie = try XCTUnwrap(HTTPCookie(properties: [
            .name: name, .value: "1", .domain: "profile.example", .path: "/", .expires: Date().addingTimeInterval(3600),
        ]))
        await profiles.store(id).httpCookieStore.setCookie(cookie)
    }

    // MARK: Data

    func testMainIsTodaysData() {
        XCTAssertEqual(profiles.active.id, Profiles.main)
        XCTAssertTrue(profiles.store === WKWebsiteDataStore.default())
        XCTAssertEqual(profiles.dir(Profiles.main), TestCore.dataDir)
        XCTAssertEqual(profiles.active.label, L("profile_main"))
    }

    func testLoginsStayInTheirProfile() async throws {
        let work = try profiles.create("Work", color: 2)
        try await setCookie("work", in: work.id)
        let inWork = await cookies(work.id), inMain = await cookies(Profiles.main)
        XCTAssertTrue(inWork.contains("work"))
        XCTAssertFalse(inMain.contains("work"))
        vc.switchProfile(work.id)
        XCTAssertTrue(vc.webView.configuration.websiteDataStore === profiles.store(work.id), "new web views use the open profile")
    }

    /// Review focus: Secure DNS covers every profile, and a change reaches a store that exists.
    func testSecureDnsReachesEveryStore() async throws {
        let dns = SecureDns.shared
        AppSettings.set("secure_dns", "off")  // on by default
        dns.apply(choice: "off", strict: false)
        let work = try profiles.create("Work", color: 2)
        let store = profiles.store(work.id)
        XCTAssertTrue(store.proxyConfigurations.isEmpty)
        dns.makeResolver = { _ in FakeResolver([:]) }
        dns.apply(choice: "cloudflare", strict: false)
        try await waitUntil(10) { dns.ready && dns.active }
        XCTAssertEqual(store.proxyConfigurations.count, 1)
        let late = try profiles.create("Late", color: 3)
        XCTAssertEqual(profiles.store(late.id).proxyConfigurations.count, 1)
        dns.apply(choice: "off", strict: false)
        XCTAssertTrue(store.proxyConfigurations.isEmpty)
        dns.makeResolver = { DohClient(urls: $0) }
    }

    /// The core's rows, the folder and WebKit's store go together.
    func testDeleteTakesEverything() async throws {
        let work = try profiles.create("Work", color: 2)
        try await setCookie("work", in: work.id)
        vc.switchProfile(work.id)
        _ = vc.webView
        vc.switchProfile(Profiles.main)
        await (try profiles.delete(work.id)).value
        XCTAssertEqual(profiles.all.map(\.id), [Profiles.main])
        XCTAssertFalse(FileManager.default.fileExists(atPath: profiles.dir(work.id).path(percentEncoded: false)))
        let left = await WKWebsiteDataStore.allDataStoreIdentifiers
        XCTAssertFalse(left.contains(try XCTUnwrap(UUID(uuidString: work.id))))
    }

    /// Review focus: a store whose removal failed goes at the next start.
    func testSweepRemovesStoresNoProfileOwns() async throws {
        let work = try profiles.create("Work", color: 2)
        try await setCookie("work", in: work.id)
        let orphan = UUID()
        do {
            let store = WKWebsiteDataStore(forIdentifier: orphan)
            _ = await store.httpCookieStore.allCookies()
        }
        // As after a failed removal: it is on the disk, where WebKit puts it a moment later.
        for _ in 0..<100 {
            if await WKWebsiteDataStore.allDataStoreIdentifiers.contains(orphan) { break }
            try await Task.sleep(for: .milliseconds(50))
        }
        await profiles.sweep()
        let left = await WKWebsiteDataStore.allDataStoreIdentifiers
        XCTAssertFalse(left.contains(orphan))
        let kept = await cookies(work.id)
        XCTAssertTrue(kept.contains("work"), "a profile that has a row stays")
    }

    // MARK: Switching

    func testTabsAndListsFollowTheProfile() throws {
        let main = vc.browser.newTab(url: "https://main.example/", incognito: false)
        let group = vc.browser.store.newGroup(for: main)
        vc.browser.store.update(group, title: "Trip")
        _ = try CtCore.call("history.recordVisit", ["url": "https://main.example/", "title": "Main",
                                                         "transition": "Typed", "incognito": false])
        let work = try profiles.create("Work", color: 2)

        vc.switchProfile(work.id)
        XCTAssertEqual(profiles.active.id, work.id)
        XCTAssertEqual(vc.browser.store.tabs.map(\.url), [""], "a new profile opens on a new tab page")
        XCTAssertTrue(vc.browser.store.groups.isEmpty)
        XCTAssertNil(main.web, "no page of the old profile goes on")
        let visits = try CtCore.call("history.listHistory", ["limit": 20]) as? [[String: Any]]
        XCTAssertEqual(visits?.count, 0)
        vc.browser.newTab(url: "https://work.example/", incognito: false)

        var ran = 0
        vc.switchProfile(Profiles.main) { ran += 1 }
        XCTAssertEqual(ran, 1)
        XCTAssertTrue(vc.browser.store.tabs.contains { $0.url == "https://main.example/" })
        XCTAssertEqual(vc.browser.store.groups.map(\.title), ["Trip"])
        XCTAssertFalse(vc.browser.store.tabs.contains { $0.url == "https://work.example/" })
        vc.switchProfile(work.id)
        XCTAssertEqual(vc.browser.active?.url, "https://work.example/")
    }

    /// "Reopen tabs on start" off: tabs left in this run come back all the same.
    func testASwitchBringsBackTabsLeftInThisRun() throws {
        AppSettings.set("restore_tabs", false)
        let work = try profiles.create("Work", color: 2)
        vc.browser.newTab(url: "https://main.example/", incognito: false)
        vc.switchProfile(work.id)
        vc.browser.newTab(url: "https://work.example/", incognito: false)
        vc.switchProfile(Profiles.main)
        XCTAssertEqual(vc.browser.active?.url, "https://main.example/")
        vc.switchProfile(work.id)
        XCTAssertEqual(vc.browser.active?.url, "https://work.example/")
    }

    func testIncognitoTabsAreAskedAboutThenClose() async throws {
        let work = try profiles.create("Work", color: 2)
        vc.browser.newTab(url: "https://secret.example/", incognito: true)
        vc.switchProfile(work.id)
        XCTAssertEqual(profiles.active.id, Profiles.main, "nothing before the answer")
        var ask = try await sheet()
        XCTAssertEqual(ask.messages, [L("switching_closes_incognito")])
        ask.press(L("cancel"))
        try await waitUntil(5) { self.vc.navigationController?.presentedViewController == nil }
        XCTAssertFalse(vc.browser.store.tabs(incognito: true).isEmpty)

        vc.switchProfile(work.id)
        ask = try await sheet()
        ask.press(L("switch_profile"))
        try await waitUntil(5) { self.profiles.active.id == work.id }
        XCTAssertTrue(vc.browser.store.tabs(incognito: true).isEmpty)
        XCTAssertNil(vc.browser.webViews.incognitoStore)
    }

    /// A switch the core refuses leaves the tabs as they are.
    func testAFailedSwitchStays() {
        vc.browser.newTab(url: "https://main.example/", incognito: false)
        vc.switchProfile(UUID().uuidString.lowercased())
        XCTAssertEqual(profiles.active.id, Profiles.main)
        XCTAssertEqual(vc.browser.active?.url, "https://main.example/")
        XCTAssertEqual(vc.snackText, L("could_not_change_profile"))
    }

    /// A download belongs to the profile it started in: ids of two profiles may be equal.
    func testDownloadsKeepTheirProfile() throws {
        func add(_ name: String) throws {
            _ = try CtCore.call("downloads.createDownload", ["url": "https://a.example/\(name)", "file_name": name, "mime": NSNull(),
                                                             "system_id": NSNull(), "incognito": false])
        }
        try add("main.pdf")
        let work = try profiles.create("Work", color: 2)
        vc.switchProfile(work.id)
        XCTAssertTrue(vc.browser.downloads.all().isEmpty)
        try add("work.pdf")
        XCTAssertEqual(vc.browser.downloads.all().map(\.fileName), ["work.pdf"])
        XCTAssertTrue(vc.browser.downloads.all(of: Profiles.main).contains { $0.fileName == "main.pdf" })
        vc.switchProfile(Profiles.main)
        for item in vc.browser.downloads.all() where item.fileName == "main.pdf" {
            vc.browser.downloads.remove(item, withFile: false)
        }
    }

    /// The simplified view loads the article's pictures with the open profile's cookies.
    func testSimplifiedViewUsesTheProfile() throws {
        let work = try profiles.create("Work", color: 2)
        vc.switchProfile(work.id)
        let reader = ReaderScreen(article: Article(title: "T", byline: "", site: "", html: "<p>x</p>", lang: "", rtl: false),
                                  url: "https://work.example/", incognito: false) { _ in }
        XCTAssertTrue(reader.web.configuration.websiteDataStore === profiles.store(work.id))
    }

    /// The incognito tabs go with a switch, and their lock with them.
    func testASwitchLeavesNoLockBehind() async throws {
        AppSettings.set("incognito_lock", true)
        defer { AppSettings.set("incognito_lock", false) }
        vc.incognitoLock = IncognitoLock(authenticator: FakeAuthenticator())
        let work = try profiles.create("Work", color: 2)
        vc.browser.newTab(url: "https://main.example/", incognito: false)
        vc.browser.newTab(url: "https://secret.example/", incognito: true, activate: false)
        vc.incognitoLock.appDidEnterBackground(hasIncognito: true)
        XCTAssertTrue(vc.incognitoLock.locked)
        vc.handle(.incognito)
        XCTAssertEqual(vc.heldLinks.count, 1)
        vc.switchProfile(work.id)
        let ask = try await sheet()
        ask.press(L("switch_profile"))
        try await waitUntil(5) { self.profiles.active.id == work.id }
        XCTAssertFalse(vc.incognitoLock.locked)
        XCTAssertTrue(vc.heldLinks.isEmpty)
        vc.handle(.incognito)
        try await waitUntil(5) { self.vc.browser.active?.incognito == true }
        XCTAssertTrue(vc.lockView.isHidden)
    }

    /// Coming back shows the page used last, also when the person left from a new tab page.
    func testTheTabUsedLastComesBack() throws {
        let mail = vc.browser.newTab(url: "https://mail.example/", incognito: false)
        for name in ["shop", "news"] { vc.browser.newTab(url: "https://\(name).example/", incognito: false) }
        vc.browser.activate(mail)
        vc.browser.newTab(incognito: false)
        let work = try profiles.create("Work", color: 2)
        vc.switchProfile(work.id)
        vc.switchProfile(Profiles.main)
        XCTAssertEqual(vc.browser.active?.url, "https://mail.example/")
    }

    /// Deleting a profile stops its download and takes the part of the file along.
    func testDeletingAProfileStopsItsDownload() async throws {
        var slow = LocalServer.Response(type: "application/zip", body: Data(repeating: 7, count: 4096))
        slow.promised = 1_000_000
        let server = try LocalServer(routes: ["/slow.zip": slow])
        defer { server.stop() }
        let ask = AppSettings.bool("download_ask")
        AppSettings.set("download_ask", false)
        defer { AppSettings.set("download_ask", ask) }
        let work = try profiles.create("Work", color: 2)
        vc.switchProfile(work.id)
        vc.browser.open("http://localhost:\(server.port)/slow.zip")
        let downloads = vc.browser.downloads
        try await waitUntil(15) { downloads.all().first?.status == "Running" }
        let file = try XCTUnwrap(downloads.all().first.flatMap(downloads.file))
        try await waitUntil(5) { FileManager.default.fileExists(atPath: file.path) }
        ProfileEditor.delete(profiles.active, on: vc)
        XCTAssertEqual(profiles.active.id, Profiles.main)
        try await waitUntil(5) { !FileManager.default.fileExists(atPath: file.path) }
    }

    /// Return twice on "Add" makes one profile.
    func testAddingTwiceMakesOne() {
        let new = ProfileEditor(host: vc, profile: nil)
        vc.present(new, animated: false)
        new.fields.first?.text = "Work"
        new.save()
        new.save()
        XCTAssertEqual(profiles.all.count, 2)
    }

    /// Clear data on exit with "Tabs": the page pictures of every profile go too.
    func testClearOnExitTakesThePictures() throws {
        let work = try profiles.create("Work", color: 2)
        let files = [Profiles.main, work.id].map { profiles.dir($0).appending(path: "thumbs/x.jpg") }
        for f in files {
            try FileManager.default.createDirectory(at: f.deletingLastPathComponent(), withIntermediateDirectories: true)
            try Data([1]).write(to: f)
        }
        ClearOnExit.clearStored(["history"])
        XCTAssertTrue(files.allSatisfy { FileManager.default.fileExists(atPath: $0.path) })
        ClearOnExit.clearStored(["tabs"])
        XCTAssertFalse(files.contains { FileManager.default.fileExists(atPath: $0.path) })
    }

    // MARK: Screens

    func testAvatarShowsTheOpenProfile() throws {
        let avatar = vc.newTabView.avatar
        XCTAssertFalse(avatar.isHidden)
        XCTAssertEqual(avatar.accessibilityLabel, L("profile_x", L("profile_main")))
        let work = try profiles.create("work", color: 2)
        vc.switchProfile(work.id)
        XCTAssertEqual(avatar.accessibilityLabel, L("profile_x", "work"))
        XCTAssertEqual(avatar.shown?.id, work.id)
        XCTAssertEqual(avatar.shown?.color, 2)
        XCTAssertEqual(avatar.shown?.letter, "W")
        vc.browser.newTab(incognito: true)
        vc.newTabView.reload(incognito: true)
        XCTAssertTrue(avatar.isHidden, "incognito belongs to no profile")
    }

    func testSheetListsProfilesAndAdds() async throws {
        let work = try profiles.create("Work", color: 2)
        vc.showProfiles()
        let shown = try await sheet()
        let first = try XCTUnwrap(shown as? ProfileSheet)
        XCTAssertEqual(first.choices, [L("profile_main"), "Work", L("add_profile"), L("manage_profiles")])
        XCTAssertEqual(first.cells.filter { $0.accessibilityTraits.contains(.selected) }.count, 1)
        XCTAssertTrue(first.cells[0].accessibilityTraits.contains(.selected))
        first.press("Work")
        try await waitUntil(5) { self.profiles.active.id == work.id && self.vc.navigationController?.presentedViewController == nil }
        while !profiles.full { _ = try profiles.create("P\(profiles.all.count)", color: profiles.freeColor()) }
        vc.showProfiles()
        let full = try await sheet()
        XCTAssertFalse(full.choices.contains(L("add_profile")), "no sixth profile")
        full.close()
        try await waitUntil(5) { self.vc.navigationController?.presentedViewController == nil }
    }

    /// Five profiles on the narrowest screen: no avatar's ring reaches into the next one.
    func testFiveFitANarrowScreen() throws {
        for i in 1..<profiles.max { _ = try profiles.create("Profile \(i)", color: i) }
        window.frame = CGRect(x: 0, y: 0, width: 320, height: 568)
        window.layoutIfNeeded()
        XCTAssertEqual(vc.view.bounds.width, 320)
        let sheet = ProfileSheet(host: vc)
        sheet.loadViewIfNeeded()
        sheet.view.frame = CGRect(x: 0, y: 0, width: 320, height: 400)
        sheet.view.layoutIfNeeded()
        XCTAssertEqual(sheet.cells.count, 5)
        for cell in sheet.cells {
            let ring = try XCTUnwrap(cell.subviews.first?.subviews.first)
            XCTAssertGreaterThan(ring.bounds.width, 40)
            XCTAssertLessThanOrEqual(ring.bounds.width, cell.bounds.width)
            XCTAssertEqual(ring.layer.cornerRadius, ring.bounds.width / 2, accuracy: 0.5)
        }
    }

    func testEditSheet() throws {
        let new = ProfileEditor(host: vc, profile: nil)
        XCTAssertFalse(new.choices.contains(L("delete_profile")))
        XCTAssertFalse(new.save(), "a new profile needs a name")
        new.fields.first?.text = "  Work  "
        XCTAssertTrue(new.save())
        XCTAssertEqual(profiles.active.name, "Work", "a new profile opens")

        let main = try XCTUnwrap(profiles.all.first(where: \.isMain))
        XCTAssertFalse(ProfileEditor(host: vc, profile: main).choices.contains(L("delete_profile")), "Main stays")
        let edit = ProfileEditor(host: vc, profile: profiles.active)
        XCTAssertTrue(edit.choices.contains(L("delete_profile")))
        edit.fields.first?.text = "Office"
        edit.pickColor(4)
        XCTAssertTrue(edit.save())
        XCTAssertEqual(profiles.active.name, "Office")
        XCTAssertEqual(profiles.active.color, 4)
        XCTAssertEqual(vc.newTabView.avatar.accessibilityLabel, L("profile_x", "Office"))

        let id = profiles.active.id
        ProfileEditor.delete(profiles.active, on: vc)
        XCTAssertEqual(profiles.active.id, Profiles.main, "Main opens first")
        XCTAssertFalse(profiles.all.contains { $0.id == id })
        XCTAssertEqual(vc.snackText, L("deleted_x", "Office"))
    }

    /// In the dark too, the dot a person picks has the colour the avatar gets.
    func testPickedColourIsTheAvatars() throws {
        let editor = ProfileEditor(host: vc, profile: nil)
        editor.overrideUserInterfaceStyle = .dark
        vc.present(editor, animated: false)
        editor.view.layoutIfNeeded()
        func dots(_ v: UIView) -> [UIView] { (v.layer.cornerRadius == 14 && v.bounds.width == 28 ? [v] : []) + v.subviews.flatMap(dots) }
        let colors = dots(editor.view).compactMap { d in d.backgroundColor?.resolvedColor(with: d.traitCollection) }
        XCTAssertEqual(colors, TabGroup.colors.indices.map { TabGroup.color($0, dark: false) })
    }

    func testSettingsScreen() throws {
        _ = try profiles.create("Work", color: 2)
        let screen = ProfilesScreen(host: vc)
        screen.loadViewIfNeeded()
        XCTAssertEqual(screen.titles, [L("profiles_explained"), L("profile_main"), "Work", L("add_profile")])
        while !profiles.full { _ = try profiles.create("P\(profiles.all.count)", color: 0) }
        screen.reload()
        XCTAssertFalse(screen.titles.contains(L("add_profile")))
        XCTAssertEqual(screen.titles.last, L("profile_limit", 5))
        let settings = SettingsScreen(host: vc)
        settings.loadViewIfNeeded()
        XCTAssertTrue(settings.titles.contains(L("profiles")))
    }

    /// A change of profile, with a dozen tabs on each side, stays below what a person sees as a stop.
    func testAChangeIsQuick() async throws {
        let server = try LocalServer(routes: [:])
        defer { server.stop() }
        let work = try profiles.create("Work", color: 2)
        func fill(_ name: String) {
            for i in 0..<12 { vc.browser.newTab(url: "http://localhost:\(server.port)/\(name)\(i)", incognito: false) }
        }
        fill("main")
        // Per direction: what the person waits, and what the main thread itself works.
        var took: [String: [(wall: Double, cpu: Double)]] = [:]
        for round in 0..<4 {
            for id in [work.id, Profiles.main] {
                vc.browser.newTab(incognito: false)  // the avatar is on the new tab page
                try await Task.sleep(for: .milliseconds(300))
                let start = CACurrentMediaTime(), worked = clock_gettime_nsec_np(CLOCK_THREAD_CPUTIME_ID)
                vc.switchProfile(id)
                let cpu = Double(clock_gettime_nsec_np(CLOCK_THREAD_CPUTIME_ID) - worked) / 1_000_000
                took[id, default: []].append(((CACurrentMediaTime() - start) * 1000, cpu))
                if round == 0, id == work.id { fill("work") }
                try await Task.sleep(for: .milliseconds(300))
            }
        }
        for (id, all) in took {
            print("CT_SMOOTH to \(id == Profiles.main ? "Main" : "Work") ms (cpu):",
                  all.map { String(format: "%.0f (%.0f)", $0.wall, $0.cpu) }.joined(separator: " "))
            // A busy Mac holds single changes up, at a different step each time. A change that is
            // slow by itself is slow every time, so the quickest one tells; the work never waits.
            XCTAssertLessThan(try XCTUnwrap(all.map(\.wall).min()), 60)
            XCTAssertLessThan(all.map(\.cpu).sorted()[all.count / 2], 60)
        }
    }
}
