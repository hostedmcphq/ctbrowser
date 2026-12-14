# iOS page features (weeks 25–26 part B) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Bring the iOS app's page features to parity with docs/09 §11.3–§11.4 (column iOS "B"), plus the page error view they need.

**Architecture:** WebKit delegate work in `TabWebViews`, chrome and menus in `BrowserViewController`, new focused files per feature. Secure DNS is a Swift port of Android `net/SecureDns.kt`: a loopback CONNECT proxy that WebKit reaches through `WKWebsiteDataStore.proxyConfigurations`.

**Tech Stack:** Swift 6, UIKit, WebKit, Network.framework, XCTest and one XCUITest target. No new dependencies; Readability 0.6.0 is the Android asset file.

**Spec:** docs/decisions/2026-12-05-minggu25-26-ios-fitur-halaman.md

## Global Constraints

- iOS deployment target stays `17.0`; APIs newer than 17 only behind `if #available` (`SecCertificateCopyNotValidAfterDate`: iOS 18).
- Simulator only: iPhone 17, iOS 27.2 (UDID 0368629D-72C1-4C91-9255-FF0E0F90AE33). No device, no Apple account.
- Test command: `zsh /private/tmp/claude-501/s/804976838262/scratchpad/ios-test.sh <Class[/method]>...`. It prints failures, `passed: N`, `exit=`. If the scratchpad is gone: `cd apps/ios && xcodegen generate --quiet && xcodebuild test -project BIBrowser.xcodeproj -scheme BIBrowser -destination "platform=iOS Simulator,name=iPhone 17,OS=27.2" -only-testing:BIBrowserTests/<Class>`.
- Tests never need the internet: `LocalServer` plus the fake `Resolver`. Only the measurement in Task 13 is manual and online.
- UI text only through `L("key")`. Keys missing from `Localizable.xcstrings` are added to `apps/ios/strings/values/strings.xml` and `values-in/strings.xml` (Android's wording if Android has the key), then `python3 -I tool/make_ios_strings.py`.
- Incognito saves nothing: no history, no site permission answers, a separate DoH cache.
- Owner rules: no agents; no adb; no commits to main. One local commit on `native-apps` at the end (Task 13), as in part A.
- Docs stay Indonesian prose with English code terms.

## Review Focus

1. An HTTPS-first try that redirects back to `http://` on the same host: the warning page shows, with no redirect loop. Test: Task 4 `testHttpsTryRedirectingBackWarns`.
2. A long press after an earlier touch on another element: the menu uses `linkURL` only, and no other link's text is copied. Test: Task 5 `testStaleTouchIgnored`.
3. An article whose title contains markup: the reader shows it as text. Test: Task 7 `testReaderEscapesMarkup`.
4. A page title with `/`, `:` or nothing at all: the offline file name is cleaned, or falls back to the domain. Test: Task 8 `testOfflineNameFromAwkwardTitle`.
5. An auth challenge from a background tab: it is cancelled and no sheet covers the active tab. Test: Task 10 `testBackgroundChallengeCancelled`.

---

### Task 1: Secure DNS engine (DNS messages, DoH client, CONNECT proxy) and the `http://` question

**Files:**
- Create: `apps/ios/BIBrowser/Net/DnsMessage.swift`, `Net/DohClient.swift`, `Net/SecureDnsProxy.swift`
- Create: `apps/ios/BIBrowserTests/SecureDnsTests.swift`, `BIBrowserTests/FakeResolver.swift`
- Create: `apps/ios/BIBrowserTests/Fixtures/localhost.p12`, a self-signed cert for CN/SAN `localhost`, password `bi-test`. It is test-only, not a secret. Record the `openssl req -x509 … && openssl pkcs12 -export …` command in a comment in `LocalServer.swift`.
- Modify: `apps/ios/BIBrowserTests/LocalServer.swift`: `init(routes:tls:)`. With `tls: true`, `NWParameters(tls:)` uses the p12 identity (`SecPKCS12Import`, `sec_identity_create`).
- Modify: `apps/ios/project.yml`: `Fixtures` are test resources.

**Interfaces:**
- Produces:
  - `enum DnsMessage { static func query(host: String, type: UInt16) -> Data; static func answers(_ message: Data, type: UInt16) -> (addresses: [String], ttl: Int)? }`. Type 1 = A, 28 = AAAA. Addresses are literal IP strings. The ID is 0, as RFC 8484 asks.
  - `protocol Resolver: AnyObject, Sendable { func lookup(_ host: String, incognito: Bool) async -> [String]; func clearIncognito() }`.
  - `final class DohClient: Resolver`, `init(urls: [URL], session: URLSession = DohClient.session)`. The session is ephemeral, has no proxy and no cache, and times out after 5 s. The cache TTL is clamped to 30 s–3600 s and holds at most 2000 names; normal and incognito caches are separate. A resolver that failed is skipped for 30 s. Results are IPv4 first, then IPv6.
  - `let dohResolvers: [(id: String, label: String, urls: [String])]`, copied from Android `DOH_RESOLVERS`.
  - `final class SecureDnsProxy: @unchecked Sendable`, `init(token: String)`, with:
    - `var resolver: Resolver?` and `var strict: Bool`;
    - `func start() async throws -> UInt16`, which returns the port once the listener is `.ready`;
    - `func stop()` and `var isRunning: Bool`;
    - `static let realm = "BI Browser Secure DNS"`, `static let userNormal = "tab"`, `static let userIncognito = "incognito"`;
    - `static func target(_ authority: String) -> (host: String, port: UInt16)?`.
- Behaviour follows Android `SecureDnsProxy.handle`:
  - only `CONNECT` is accepted, anything else gets 405;
  - the request head is at most 8 KB;
  - a missing or wrong credential gets 407 with `Proxy-Authenticate: Basic realm="…"`, at most 2 times on the same connection, then 407 and close;
  - a bad target gets 400;
  - an IP literal is connected directly;
  - no addresses with `strict` gets 502; without `strict`, the proxy connects to `NWEndpoint.Host.name(host)`, so the system DNS answers;
  - the proxy tries at most 4 addresses, IPv4 first, 8 s each; if none connects, 504;
  - on success it sends `200 Connection Established` and copies bytes both ways.
- `FakeResolver(map: [String: [String]])` records `(host, incognito)` calls.

- [ ] **Step 1: Write the failing tests** in `SecureDnsTests`:
  - `testDnsQueryBytes`: `DnsMessage.query(host: "example.com", type: 1)` equals the 29 fixed bytes. These are a 12-byte header (ID 0, flags `0x0100`, one question), `07 example 03 com 00`, then `00 01 00 01`.
  - `testDnsAnswerWithCompressionPointer`: an answer built in the test, with the name pointer `c0 0c`, TTL 300 and `93.184.215.14`. Type 1 parses to `(["93.184.215.14"], 300)`; type 28 parses to `([], _)`.
  - `testDohCachesPerProfile`: a `LocalServer` route `/dns-query` returns that answer. Two normal lookups make 2 requests in all (A, AAAA). An incognito lookup makes 2 more. After `clearIncognito()`, it makes 2 more again.
  - `testProxyAsksThenTunnels`: a raw `NWConnection` sends CONNECT `site.test:<port>` without a credential and gets `407`. With `Basic tab:<token>` it gets `200 Connection Established`. `GET /page.html` through the tunnel returns `page`. `FakeResolver` saw `("site.test", false)`.
  - `testWrongTokenClosesAfterTwoTries`: a wrong token gets 407 three times, then the connection closes.
  - `testStrictWithoutAnswerIs502` and `testNotStrictFallsBackToSystemDns`: the resolver is empty and the target is `localhost:<port>`. The first gets `502`, the second gets `200`.
  - `testWebKitThroughProxy`: a `WKWebView` uses a `nonPersistent()` store with `proxyConfigurations = [ProxyConfiguration(httpCONNECTProxy: 127.0.0.1:port)]` and `applyCredential("tab", token)`. It loads `http://site.test:<port>/page.html` and gets title `Page`. It then loads `https://site.test:<tlsPort>/page.html` from the TLS server; the test's navigation delegate accepts the server trust. The title is `Page`.
- [ ] **Step 2: Run** `ios-test.sh SecureDnsTests`. Expected: build fails (types missing).
- [ ] **Step 3: Implement** the three files to the interfaces above.
- [ ] **Step 4: Run** `ios-test.sh SecureDnsTests`. Expected: `exit=0`.
  - If `http://` in `testWebKitThroughProxy` hangs as in the spike, use superpowers:systematic-debugging. Log what WebKit sends after the 200, try a tunnel without auth, and try `Connection: keep-alive`.
  - Record the cause as a ledger Ruling.
  - If plain http cannot go through the proxy at all, **stop and ask the owner** (spec §3.15).

### Task 2: Secure DNS in the app (stores, settings, app requests, lifecycle)

**Files:**
- Create: `apps/ios/BIBrowser/Net/SecureDns.swift`
- Modify:
  - `Browser/TabWebViews.swift` (`incognitoDataStore`, `endIncognito`);
  - `Browser/Browser.swift` (loads wait for `whenReady`; settings observer);
  - `Browser/BrowserViewController.swift` (apply at start; foreground restart);
  - `Screens/SettingsScreen.swift` (Privacy rows);
  - `UI/SuggestionsView.swift` and `Adblock/FilterUpdater.swift` (session per request from `SecureDns.shared.appSession`).
- Test: `apps/ios/BIBrowserTests/SecureDnsAppTests.swift`

**Interfaces:**
- Consumes: Task 1 `SecureDnsProxy`, `DohClient`, `dohResolvers`, `Resolver`.
- Produces: `@MainActor final class SecureDns`, with:
  - `static let shared`;
  - `var makeResolver: ([URL]) -> Resolver`, which tests replace;
  - `private(set) var active: Bool` and `var ready: Bool`;
  - `func apply(choice: String, strict: Bool)`, where choice is `off`, a resolver id, or an `https://` URL;
  - `func whenReady(_ then: @escaping @MainActor () -> Void)`;
  - `func configure(_ store: WKWebsiteDataStore, incognito: Bool)`;
  - `var appSession: URLSession`, rebuilt whenever the proxy or the choice changes;
  - `func clearIncognito()`;
  - `func restartIfNeeded()`.
- `excludedDomains = ["localhost", "127.0.0.1", "::1"]`. The token is 18 random bytes, base64url, one per process.

- [ ] **Step 1: Write the failing tests:**
  - `testOffLeavesStoresDirect`: after `apply(choice: "off", strict: false)`, `WKWebsiteDataStore.default().proxyConfigurations` is empty and `active` is false.
  - `testOnConfiguresBothStoresAndAppSession`: `apply("cloudflare", false)` makes `whenReady` fire. Afterwards the default store has 1 configuration, the incognito store from `TabWebViews` has 1, `appSession.configuration.proxyConfigurations.count == 1`, and `active` is true.
  - `testBrowserPageThroughSecureDns`: `makeResolver` returns `FakeResolver(["bi-dns.example": ["127.0.0.1"]])` and Secure DNS is on. `Harness.load(browser, "http://bi-dns.example:<port>/page.html")` gets title `Page`.
  - `testRestartAfterListenerDies`: after the proxy's `stop()`, `restartIfNeeded()` gives a new port. The stores are reconfigured and the next load succeeds.
  - `testSettingsPrivacyRows`: Privacy shows `[clear_browsing_data, site_settings, secure_dns]`. Choosing `cloudflare` adds `only_secure_dns`.
  - `testCustomAddressRejected`: choosing Custom and entering `http://x` (through the screen's test helper `setCustomDns(_:)`) leaves `secure_dns` unchanged and shows the snack `secure_dns_address_must_start`.
  - tearDown sets `secure_dns` back to `off`.
- [ ] **Step 2: Run** `ios-test.sh SecureDnsAppTests`. Expected: FAIL.
- [ ] **Step 3: Implement.**
  - `BrowserViewController.viewDidLoad` applies settings before `restoreSession`.
  - `.biSettingsChanged` with key `secure_dns` or `secure_dns_strict` calls apply again.
  - `UIScene.willEnterForegroundNotification` calls `restartIfNeeded()`.
  - `Browser.endIncognito` also calls `clearIncognito()`.
  - The Privacy row values are Off / Cloudflare / Quad9 / AdGuard / Google / `custom_address`.
- [ ] **Step 4: Run** `ios-test.sh SecureDnsAppTests SecureDnsTests SettingsTests`. Expected: `exit=0`.

### Task 3: Page error view and certificate warning

**Files:**
- Create: `apps/ios/BIBrowser/UI/PageErrorView.swift`
- Modify:
  - `Tabs/Tab.swift`: `var error: PageError?` and `var certificateBypassed = false`;
  - `Browser/TabWebViews.swift`: `didFailProvisionalNavigation`, `didFail`, server-trust challenge, `allowCertificate(host:)`;
  - `Browser/Browser.swift`: `retry(_:)`, `continueDespiteCertificate(_:)`;
  - `Browser/BrowserViewController.swift`: show the view like `blockedView`;
  - `UI/TopBar.swift`: `showAddress(_:incognito:certificateBypassed:)`, where a bypassed certificate shows as not secure.
- Test: `apps/ios/BIBrowserTests/PageErrorTests.swift`

**Interfaces:**
- Produces:
  - `enum PageError: Equatable { case network(url: String, code: Int, lookup: Bool); case certificate(url: String, host: String, reason: String); case noHttps(url: String) }`. `lookup` is true when Secure DNS was active and the error is a connect-level failure: the codes `testStrictLookupFailure` observes, recorded in a Ruling.
  - `PageErrorView` has `onPrimary`, `onSecondary`, `show(_ error: PageError, secureDnsOff: Bool, incognito: Bool)`, and the test reads `titleText` and `buttonTitles`.
- Copy:
  - network: `check_your_connection_then_try_again`, button `try_again`; plus `turn_on_secure_dns` when the page is https, Secure DNS is off, and the code is `NSURLErrorCannotFindHost`, `NSURLErrorDNSLookupFailed` or `NSURLErrorCannotConnectToHost`;
  - lookup: `secure_dns_could_not_look_up`;
  - certificate: `your_connection_is_not_private` and `the_certificate_of_x_x_someone`(host, reason), with buttons `go_back` and `continue_to_x_anyway`(host);
  - noHttps: `x_doesn_t_use_https`(host), with buttons `go_back` and `continue_to_site`.
- Reasons, from the `SecTrustEvaluateWithError` error code:
  - expired → `has_expired`;
  - host mismatch → `belongs_to_a_different_site`;
  - untrusted root → `is_not_from_a_trusted_authority`;
  - anything else → `could_not_be_verified`.
- Errors that are ignored: `NSURLErrorCancelled`, and WebKit's "frame load interrupted" (102), which a download causes.

- [ ] **Step 1: Write the failing tests:**
  - `testClosedPortOffersTryAgain`: `http://localhost:1/` gives `tab.error` as `.network`, the view is shown, and `buttonTitles == [L("try_again")]`.
  - `testSelfSignedCertificateWarnsThenContinues`: TLS `LocalServer` at `https://localhost:<p>/page.html` gives `.certificate(reason: L("is_not_from_a_trusted_authority"))`. `continueDespiteCertificate` then loads title `Page`, sets `tab.certificateBypassed`, and the top bar label becomes `connection_is_not_secure`.
  - `testDnsFailureOffersSecureDns`: Secure DNS is off and `https://bi-missing.invalid/` fails. The view shows `turn_on_secure_dns`; tapping it sets `secure_dns` to `cloudflare`.
  - `testStrictLookupFailure`: Secure DNS is on, strict, with an empty `FakeResolver`. `https://bi-dns.example/` gives `.network(lookup: true)` and the text `secure_dns_could_not_look_up`.
- [ ] **Step 2: Run** `ios-test.sh PageErrorTests`. Expected: FAIL.
- [ ] **Step 3: Implement.** The bypass list is per `TabWebViews`, kept while the app runs, and covers every tab (Android `certBypass`). A new navigation clears `tab.error`.
- [ ] **Step 4: Run** `ios-test.sh PageErrorTests BlockedPageTests NavigationTests ChromeTests`. Expected: `exit=0`.

### Task 4: HTTPS-first and Do Not Track

**Files:**
- Modify:
  - `Browser/TabWebViews.swift`: `upgrade(_:)`, `httpAllowed`, http-try failure checks;
  - `Tabs/Tab.swift`: `var httpsTry: String?`;
  - `Browser/Browser.swift`: `request(for:)`, `loadTryingHttps(original:https:in:)`, `continueToHttp(_:)`, `thaw` and `load` use `request(for:)`;
  - `Screens/SettingsScreen.swift`: two Privacy rows.
- Test: `apps/ios/BIBrowserTests/HttpsFirstTests.swift`

**Interfaces:**
- Consumes: Task 3 `PageError.noHttps`, `PageErrorView`.
- Produces:
  - `TabWebViews.upgrade(_ url: URL) -> URL`. It applies Android `upgrade()` rules: `https_first` is on; the scheme is http; there is no explicit port; the host has a dot, is not all digits and dots, has no `:`, and does not end in `.local`, `.localhost`, `.internal`, `.lan`, `.home.arpa` or `.test`; and the registrable domain is not in `httpAllowed`.
  - `Browser.request(for url: URL) -> URLRequest`, which adds the header `DNT: 1` when `do_not_track` is on.
  - `Browser.loadTryingHttps(original: URL, https: URL, in tab: Tab)`.
  - `Browser.continueToHttp(_ tab: Tab)`.
- A link to an upgradable http URL is caught in `decidePolicyFor` (main frame, GET, not back/forward): cancel it, then `loadTryingHttps`.
- The try fails when any of these hit the try's host:
  - a provisional failure;
  - an untrusted server trust (not bypassed);
  - a main-frame redirect to `http://` on the same host.

  Each of these gives `tab.error = .noHttps(url: original)`.

- [ ] **Step 1: Write the failing tests:**
  - `testUpgradeRules`, as a table:
    - `http://example.com/a` becomes `https://example.com/a`;
    - these stay as they are: `http://example.com:8080/`, `http://192.168.1.1/`, `http://printer.local/`, `http://intranet/`, `http://a.test/`, `https://x.com/`;
    - with `https_first` off, `http://example.com/` stays.
  - `testHttpsTryFailsToWarningThenHttp`: a plain `LocalServer` serves the page. `loadTryingHttps(original: http://localhost:<p>/page.html, https: https://localhost:<p>/page.html)` gives `.noHttps`. `continueToHttp` then loads title `Page`, and `upgrade` leaves that site's URLs alone.
  - `testHttpsTryRedirectingBackWarns`: `allowCertificate(host: "localhost")` first. The TLS server route `/r` answers 302 to `http://localhost:<plain>/page.html`. The result is `.noHttps` and exactly one request to `/r`.
  - `testDntOnTypedNotOnLinks`: with `do_not_track` on, `browser.open(base + "/link.html")` sends a request head containing `DNT: 1`. A click on the link to `/page.html` sends a request without it. With the setting off, no request carries `DNT`.
  - `testPrivacyRowsOrder`: `[clear_browsing_data, site_settings, always_use_secure_connections, secure_dns, send_do_not_track]`.
- [ ] **Step 2: Run** `ios-test.sh HttpsFirstTests`. Expected: FAIL.
- [ ] **Step 3: Implement** to the interfaces.
- [ ] **Step 4: Run** `ios-test.sh HttpsFirstTests PageErrorTests SecureDnsAppTests NavigationTests`. Expected: `exit=0`.

### Task 5: Long-press menus for links and images

**Files:**
- Create: `apps/ios/BIBrowser/Browser/PageActions.swift`
- Modify:
  - `Browser/TabWebViews.swift`: `contextMenuConfigurationForElement`, and the `ElementAtTouch` user script in `.defaultClient`;
  - `Browser/BrowserViewController.swift`: owns `PageActions`;
  - `project.yml`: new `BIBrowserUITests` target (`bundle.ui-testing`, sources `BIBrowserUITests` plus `BIBrowserTests/LocalServer.swift`), added to the scheme's test targets.
- Test: `apps/ios/BIBrowserTests/PageActionsTests.swift`, `apps/ios/BIBrowserUITests/LongPressUITests.swift`

**Interfaces:**
- Consumes: Part A `DownloadManager`. Downloads go through `web.startDownload(using:)` → `Browser.tab(_:didStart:)`.
- Produces:
  - `struct TouchedElement { var href: String?; var text: String?; var src: String? }`;
  - `@MainActor final class PageActions`, with:
    - `init(browser: Browser, snack: @escaping (String, String?, (() -> Void)?) -> Void, present: @escaping (UIViewController) -> Void)`;
    - `func touched(in web: WKWebView) async -> TouchedElement?`;
    - `func menu(for tab: Tab, link: URL?, touched: TouchedElement?) -> UIMenu`;
    - `static func imageSearch(_ src: String, engine: String) -> (label: String, url: String)?`.
  - Image search URLs:
    - google: `https://lens.google.com/uploadbyurl?url=<q>`;
    - bing: `https://www.bing.com/images/search?view=detailv2&iss=sbi&q=imgurl:<q>`;
    - other engines: nil.
- The touch record is used only when its `href` equals `link`, or, for an image without a link, when `link` is nil.

- [ ] **Step 1: Write the failing tests.** Each test fires a synthetic `TouchEvent('touchstart')` on the element from the page world, then reads `touched(in:)`.
  - `testLinkMenuNormalTab`: titles are `[open_in_new_tab, read_later, open_in_incognito_tab, copy_link_address, copy_link_text, download_link, share_link]`.
  - `testLinkMenuIncognitoTab`: titles are `[open_in_new_incognito_tab, copy_link_address, copy_link_text, download_link, share_link]`.
  - `testImageMenu`: with the default engine (DuckDuckGo), titles are `[open_image_in_new_tab, download_image, copy_image, share_image]`. With `search_engine = google`, `search_image_with_x`("Google") is added.
  - `testLinkedImageMenuHasBoth`: there are two inline groups, and `copy_link_text` is absent.
  - `testCopyLinkTextAndAddress`: the pasteboard gets `Next page`; for `mailto:a@b.c`, Copy link address gives `a@b.c`.
  - `testOpenInNewTabBehind`: the tab count is +1, the active tab is unchanged, and the snack is `opened_in_new_tab`.
  - `testDownloadLinkRecords`: a `downloads.listDownloads` record appears.
  - `testStaleTouchIgnored`: touch link A, then build the menu for link B. `copy_link_text` is absent, and Copy link address copies B.
- [ ] **Step 2: Write the UI test** `LongPressUITests.testImageWithoutLinkGetsOurMenu`. It launches the app with `-open http://localhost:<p>/img.html`, long-presses the image for 1.5 s, and checks for a button titled "Open image in new tab". Also `testLinkGetsOurMenu`.
- [ ] **Step 3: Run** `ios-test.sh PageActionsTests`. Expected: FAIL.
- [ ] **Step 4: Implement.**
  - Copy image and Share image fetch the bytes with an ephemeral session built from `SecureDns.shared.appSession.configuration`, with the cookies from the tab's store for that URL. The limit is 10 MB, and the type is checked from the bytes.
  - On failure, the snack `the_image_could_not_be_loaded`.
- [ ] **Step 5: Run** `ios-test.sh PageActionsTests`, then the UI test: `xcodebuild test … -only-testing:BIBrowserUITests`. Expected: `exit=0`.
  - If the image UI test fails because WebKit never calls the delegate for an unlinked image, keep WebKit's own menu for those images.
  - In that case, mark that UI test `XCTExpectFailure` with the reason, add a ledger Ruling, and add a note to docs/09 in Task 13.

### Task 6: Find in page and Print

**Files:**
- Modify:
  - `Browser/TabWebViews.swift`: `isFindInteractionEnabled = true` in `make`;
  - `Browser/BrowserViewController.swift`: `findInPage()`, `printController(for:)`, `printPage()`, menu items;
  - `BIBrowserTests/ChromeTests.swift`: menu expectation.
- Test: `apps/ios/BIBrowserTests/FindPrintTests.swift`

**Interfaces:**
- Produces:
  - `BrowserViewController.findInPage()`;
  - `func printController(for tab: Tab) -> UIPrintInteractionController?`. It is configured with `printInfo.jobName = title` (or the host), `printFormatter = web.viewPrintFormatter()`, and output type `.general`;
  - `printPage()` presents it. On failure, the snack `this_page_could_not_be_printed`.
- The menu's page group becomes `[find_in_page, add_to_reading_list, print, desktop_site]`, without `add_to_reading_list` in incognito. `find_in_page` and `print` are disabled when there is no page.

- [ ] **Step 1: Write the failing tests:**
  - `testFindEnabledAndShown`: in a window, after a page loads, `web.isFindInteractionEnabled` is true. After `findInPage()`, `web.findInteraction?.isFindNavigatorVisible == true`.
  - `testPrintController`: `printInfo.jobName == "Page"` and the formatter is a `UIViewPrintFormatter`.
  - In `ChromeTests`, the full menu titles match the new order.
- [ ] **Step 2: Run** `ios-test.sh FindPrintTests ChromeTests`. Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** the same. Expected: `exit=0`.

### Task 7: Reader mode

**Files:**
- Create: `apps/ios/BIBrowser/Browser/Reader.swift`, `apps/ios/BIBrowser/Screens/ReaderScreen.swift`
- Modify:
  - `project.yml`: resources `../android/app/src/main/assets/js/readability/Readability.js` and `Readability-readerable.js`;
  - `Tabs/Tab.swift`: `var readerable = false`;
  - `Browser/TabWebViews.swift`: check after `didFinish`, reset on commit;
  - `UI/TopBar.swift`: `readerButton` and `setReaderVisible(_:)`;
  - `UI/Screens.swift`: `case reader(Article, url: String, incognito: Bool)`;
  - `Browser/BrowserViewController.swift`: `showReader()`, menu item `simplified_view` after `add_to_reading_list`;
  - `ChromeTests`.
- Test: `apps/ios/BIBrowserTests/ReaderTests.swift`

**Interfaces:**
- Produces:
  - `struct Article { let title, byline, site, html, lang: String; let rtl: Bool }`;
  - `enum Reader { static func check(_ web: WKWebView) async -> Bool; static func parse(_ web: WKWebView) async -> Article?; static func page(_ a: Article, url: String, dark: Bool) -> String }`. Scripts are wrapped as in Android `Reader.kt` and run in `WKContentWorld.defaultClient`. `page` ports Android `Reader.page`: the same CSP and the DESIGN.md paper/ink colours. Every field is HTML-escaped except `html`.
  - `final class ReaderScreen: UIViewController`, with:
    - `init(article: Article, url: String, incognito: Bool, open: @escaping (URL) -> Void)`;
    - `let web: WKWebView`, whose `defaultWebpagePreferences.allowsContentJavaScript == false`;
    - `private(set) var zoom: Int`, with `smaller()` and `larger()` (steps and limits from Android `Reader.kt`: 50–300, starting at the `text_zoom` setting);
    - a tapped link pops the screen and calls `open`.

- [ ] **Step 1: Write the failing tests:**
  - `testArticleIsReaderable`: a local article page (title, 8 paragraphs of ≥ 300 characters) gives `tab.readerable == true` and makes the top bar reader button visible. `/page.html` gives false.
  - `testSimplifiedViewOpensReader`: after `showReader()`, `ReaderScreen` is on top, its web title equals the article title, and JavaScript is off.
  - `testNoArticleSnack`: on `/page.html`, `showReader()` shows the snack `this_page_can_t_be_simplified`.
  - `testReaderZoomSteps`: `larger()` raises `zoom` and `web.pageZoom`; it is clamped at 300.
  - `testReaderEscapesMarkup`: `Reader.page` with title `<script>x</script>` contains `&lt;script&gt;` and no `<script>`.
  - In `AboutTests`, the licences list contains `Readability` (run `python3 -I tool/make_licenses.py --ios` if it does not).
- [ ] **Step 2: Run** `ios-test.sh ReaderTests AboutTests ChromeTests`. Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** the same. Expected: `exit=0`.

### Task 8: Save page offline

**Files:**
- Modify:
  - `Downloads/DownloadManager.swift`: `savePage(_:)`, `maxPageFile`, and `open` routes `.webarchive` to `onOpenOffline`;
  - `Tabs/Tab.swift`: `var offlineCopy = false`;
  - `Browser/Browser.swift`: `openOffline(file:original:)`;
  - `Browser/TabWebViews.swift`: an offline copy runs no page JavaScript;
  - `UI/TopBar.swift`: `offline_copy` as the address;
  - `Browser/BrowserViewController.swift`: menu item `download_page` after `simplified_view`;
  - `ChromeTests`.
- Test: `apps/ios/BIBrowserTests/OfflineTests.swift`

**Interfaces:**
- Consumes: Part A `DownloadManager.clean(_:fallback:)`, `unique(_:taken:)`, `directory`, and core `downloads.createDownload` / `updateDownloadStatus`.
- Produces:
  - `DownloadManager.savePage(_ tab: Tab) async -> DownloadItem?`. The name is `clean(String(title.prefix(100)), fallback: domain)` plus `.webarchive`. The size limit is 50 × 1 048 576 bytes. The mime is `application/x-webarchive`. The status goes to `Done` with `total` and `local_uri`. The result snacks are `x_could_not_be_saved`(name) on failure and Android `DownloadFlow`'s success snack.
  - `var onOpenOffline: ((DownloadItem) -> Void)?`.
  - `Browser.openOffline(file: URL, original: String) -> Tab`. It makes a new tab whose web view runs `load(data, mimeType: "application/x-webarchive", characterEncodingName: "utf-8", baseURL: original)`, and sets `offlineCopy = true`.

- [ ] **Step 1: Write the failing tests:**
  - `testSavePageMakesWebarchive`: the file exists and is non-empty, the record is `Done` with mime `application/x-webarchive`, and the Downloads list shows it.
  - `testOfflineNameFromAwkwardTitle`: title `Q3: plan/final` gives a name without `/` or `:` that ends in `.webarchive`. An empty title gives `localhost.webarchive`.
  - `testOpenOfflineCopy`: opening from `DownloadsScreen` gives a new tab with `offlineCopy`. The top bar shows `offline_copy`. The body text is `hello`, and page JavaScript is off: the page's script that would change the body did not run.
  - `testSaveNeedsAWebPage`: on the new tab page the menu item is disabled.
- [ ] **Step 2: Run** `ios-test.sh OfflineTests DownloadsTests ChromeTests`. Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** the same. Expected: `exit=0`.

### Task 9: Page info sheet

**Files:**
- Create: `apps/ios/BIBrowser/Screens/PageInfoScreen.swift`, `apps/ios/BIBrowser/Net/Certificates.swift`
- Modify:
  - `UI/TopBar.swift`: the connection icon becomes a button `connectionButton` with the label `connection_is_secure_site_information` or `not_secure_site_information`;
  - `Browser/BrowserViewController.swift`: `showPageInfo()` presents the screen in a sheet (medium/large detents).
- Test: `apps/ios/BIBrowserTests/PageInfoTests.swift`

**Interfaces:**
- Consumes: Task 3 `tab.certificateBypassed`; part A `ListScreen`, `Tile`, `confirmSheet`, `SiteDetailScreen` (`Screen.site`).
- Produces:
  - `enum Certificates { static func summary(_ trust: SecTrust) -> (issuedTo: String, issuedBy: String?, validUntil: Date?) }`. `validUntil` is nil below iOS 18.
  - `final class PageInfoScreen: ListScreen`, with `init(host: ScreenHost, tab: Tab)`, `func cookieCount() async -> Int`, and `func clearSiteData() async`.
- Rows:
  - the connection state;
  - the certificate rows (`issued_to`, `issued_by`, `valid_until` from iOS 18), or `certificate_details_are_not_available_for`;
  - the stored permissions, with a link to `Screen.site`;
  - the ad-blocking switch (as `SiteDetailScreen.setAds`);
  - `cookies_and_site_data` with the count, and Clear with a confirm.
- Clear deletes the cookies whose domain matches the host or a parent domain. It also deletes the `WKWebsiteDataStore` records whose `displayName` equals the registrable domain. Then it reloads the tab.

- [ ] **Step 1: Write the failing tests:**
  - `testHttpPageInfo`: on `http://localhost/…`, the first row is `connection_is_not_secure` and `cookies_and_site_data` is present.
  - `testCookieCountAndClear`: the page sets 2 cookies with `document.cookie`. `cookieCount() == 2`; after `clearSiteData()` it is 0.
  - `testBypassedCertificateShowsDetails`: with the TLS server and the bypass, the rows show `certificate_not_valid`, `issued_to` "localhost", and `valid_until` (the simulator runs iOS 27).
  - `testConnectionIconOpensInfo`: in a window, a tap on `connectionButton` presents `PageInfoScreen`.
- [ ] **Step 2: Run** `ios-test.sh PageInfoTests`. Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** `ios-test.sh PageInfoTests ChromeTests`. Expected: `exit=0`.

### Task 10: HTTP login

**Files:**
- Modify:
  - `Browser/TabWebViews.swift`: an auth challenge for `NSURLAuthenticationMethodHTTPBasic` or `HTTPDigest`, not a proxy;
  - `Browser/Browser.swift`: delegate pass-through;
  - `Browser/BrowserViewController.swift`: `LoginPrompt` alert, test helper `answerLogin(user:password:)`;
  - `BIBrowserTests/LocalServer.swift`: `Response.basicAuth(user:password:body:)`, which answers 401 with `WWW-Authenticate: Basic realm="Test"` until the `Authorization` header matches.
- Test: `apps/ios/BIBrowserTests/LoginTests.swift`

**Interfaces:**
- Produces:
  - `TabWebViewsDelegate.tab(_ tab: Tab, wantsLoginFor host: String, realm: String, insecure: Bool) async -> URLCredential?`.
  - `TabWebViews` answers as follows:
    - when the tab is not `delegate`'s active tab, or `previousFailureCount >= 3`, it cancels;
    - when the answer is nil, it cancels;
    - otherwise it uses the credential with persistence `.forSession`.
  - The alert: title `sign_in`; message `x_asks_you_to_sign_in`(host), plus `sign_in_not_private` when the page is http; fields `user_name` and `password` (secure); buttons `cancel` and `sign_in`.

- [ ] **Step 1: Write the failing tests:**
  - `testLoginSheetThenPage`: in a window, `/secret` presents a `UIAlertController` titled `sign_in` whose message contains the not-private line. `answerLogin("u","p")` loads title `Secret`.
  - `testCancelShows401`: Cancel leaves body text `denied` and no alert.
  - `testBackgroundChallengeCancelled`: `/secret` opens in a background tab (`newTab(activate: false)`). No alert is presented, and the page body is `denied`.
- [ ] **Step 2: Run** `ios-test.sh LoginTests`. Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** `ios-test.sh LoginTests PageErrorTests`. Expected: `exit=0`.

### Task 11: Camera and microphone permissions

**Files:**
- Create: `apps/ios/BIBrowser/Browser/PermissionBroker.swift`, `apps/ios/BIBrowser/InfoPlist.xcstrings`
- Modify:
  - `Browser/TabWebViews.swift`: `requestMediaCapturePermissionFor`;
  - `Browser/BrowserViewController.swift`: the Allow/Block sheet;
  - `Screens/SiteSettingsScreen.swift`: Camera and Microphone in `sitePermissions`, with the default label `ask_default` and the note `camera_microphone_location_ask` under All sites;
  - `project.yml` Info: `NSCameraUsageDescription`, `NSMicrophoneUsageDescription`, `NSLocationWhenInUseUsageDescription`.
- Test: `apps/ios/BIBrowserTests/PermissionTests.swift`

**Interfaces:**
- Produces: `@MainActor final class PermissionBroker`, with:
  - `var ask: ((_ site: String, _ permissions: [String], _ incognito: Bool) async -> Bool?)?`;
  - `func decide(url: String, permissions: [String], incognito: Bool) async -> WKPermissionDecision`.
- Permissions are drawn from `["Camera", "Microphone"]`, by WebKit's `type`. The decision runs:
  - any stored `Block` → `.deny`;
  - all `Allow` → `.grant`;
  - otherwise `ask`; `true` or `false` is stored through `sites.setSitePermission` (not when incognito), and nil means `.deny`, not stored.
- The sheet: title `x_wants_to_use_y`(site, `your_camera` / `your_microphone` / `your_camera_and_microphone`); note `incognito_answer_not_saved` or `you_can_change_this_in_site_settings`; buttons `block` and `allow`.
- Usage strings (InfoPlist.xcstrings, en / id):
  - Camera: "Sites you allow can use the camera, for example for video calls." / "Situs yang Anda izinkan dapat memakai kamera, misalnya untuk panggilan video."
  - Microphone: "Sites you allow can use the microphone, for example for calls and voice search." / "Situs yang Anda izinkan dapat memakai mikrofon, misalnya untuk panggilan dan pencarian suara."
  - Location: "Sites you allow can use your location, for example for maps." / "Situs yang Anda izinkan dapat memakai lokasi Anda, misalnya untuk peta."

- [ ] **Step 1: Write the failing tests:**
  - `testStoredAllowGrants`;
  - `testStoredBlockDenies`, where one of the two is blocked;
  - `testAskStoresAnswer`: `ask` is called once with `["Camera","Microphone"]`; `true` gives `.grant`, and both are stored `Allow`;
  - `testIncognitoAnswerNotStored`;
  - `testDismissDenies`;
  - `testUsageDescriptionsPresent`: the three keys are in `Bundle.main`;
  - `testSiteDetailShowsCameraAndMicrophone`.
- [ ] **Step 2: Run** `ios-test.sh PermissionTests SiteSettingsTests`. Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** the same. Expected: `exit=0`.

### Task 12: Safe Browsing, text size, force zoom, PiP, search selected text, diagnostics

**Files:**
- Modify:
  - `Browser/TabWebViews.swift` `make`:
    - `preferences.isFraudulentWebsiteWarningEnabled = true`;
    - `allowsPictureInPictureMediaPlayback = true`;
    - `ignoresViewportScaleLimits = force_zoom`;
    - `pageZoom = text_zoom / 100`.

    For a child `configuration`, only `pageZoom` and the Safe Browsing preference are set.
  - `Browser/Browser.swift`: a `text_zoom` change updates live web views.
  - `App/AppDelegate.swift`: `AVAudioSession` category `.playback`.
  - `project.yml`: `UIBackgroundModes: [audio]`.
  - `Browser/BrowserViewController.swift`: `buildMenu(with:)` adds `search` to the text menu; `searchSelection()`.
  - `Screens/SettingsScreen.swift`: an Accessibility section between Appearance and Tabs, with Text size (`x_percent`; choices 50, 75, 90, 100, 115, 130, 150, 175, 200, 250, 300) and Force enable zoom.
  - `Screens/AboutScreen.swift`: the diagnostics settings lines.
- Test: `apps/ios/BIBrowserTests/PageSettingsTests.swift`, plus `AboutTests` and `SettingsTests`.

**Interfaces:**
- Produces:
  - `BrowserViewController.searchSelection() async`. It reads the selection with Android `SELECTION_JS` (from `TabWebViews.kt`) in `.defaultClient`, then opens `Browser.classify(text)` in a new tab next to the current one.
  - Diagnostics adds Android's line `"  secure DNS <choice>[ (only)], https-first on|off, do not track on|off"`, and `text size N%` in the appearance line.

- [ ] **Step 1: Write the failing tests:**
  - `testNewWebViewConfiguration`: the Safe Browsing preference is true, PiP is allowed, and `ignoresViewportScaleLimits` follows `force_zoom` for a web view made after the change.
  - `testTextSizeAppliesToLiveTabs`: setting `text_zoom` to 150 gives `web.pageZoom == 1.5` without a reload.
  - `testBackgroundAudioForPip`: `UIBackgroundModes` contains `audio`, and the `AVAudioSession` category is `.playback`.
  - `testSearchSelection`: JS selects `kucing` in the page; `searchSelection()` gives a new tab whose URL contains `q=kucing`.
  - `testAccessibilitySection`: titles `text_size` and `force_enable_zoom`; the value is `x_percent`(100).
  - In `AboutTests`, the report contains `secure DNS off`, `https-first on` and `text size 100%`.
- [ ] **Step 2: Run** `ios-test.sh PageSettingsTests SettingsTests AboutTests`. Expected: FAIL.
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run** the same. Expected: `exit=0`.

### Task 13: Measurement, docs, full check, commit

**Files:**
- Create: `apps/ios/BIBrowserTests/MeasureTests.swift`, with `testSecureDnsTiming`, skipped unless `BI_MEASURE=1`. It loads 5 public sites (example.com, wikipedia.org, kompas.com, github.com, duckduckgo.com) with Secure DNS off and with Cloudflare, 3 times each, and prints the medians.
- Modify:
  - `docs/09-*.md` v1.11: §11.3 and §11.4 iOS column B → "ada (25–26 B)", with notes on `pageZoom`, the cookie-clear scope, the result of the image menu, and PiP background audio; §10.4 iOS numbers; §3.8 note.
  - `docs/08-*.md` v1.10: weeks 25–26 row, part B.
  - `docs/01-*.md` v1.9: iOS tree (`Net/`, new files).
  - The spec: v1.1 with a §7 "Hasil bagian B", giving the test count, the measurements, and the rulings that changed the design.
- Commit: everything above.

- [ ] **Step 1: Run** `TEST_RUNNER_BI_MEASURE=1 ios-test.sh MeasureTests`, then grep the medians from `ios-test.log`. Expected: 10 medians printed.
- [ ] **Step 2: Run** the full suite, `ios-test.sh` with no arguments, plus `xcodebuild test … -only-testing:BIBrowserUITests`. Expected: `exit=0`. The pass count is 94 plus the new tests.
- [ ] **Step 3: Take screenshots** on the simulator (build, install, launch, screenshot about 20 s later):
  - `-screen settings`;
  - `-open http://localhost:1/`, for the error page;
  - a reader page, by adding the DEBUG hook `-screen reader`, which opens the reader of the opened page.

  Check them against DESIGN.md.
- [ ] **Step 4: Update docs.** Then run `tool/check.sh rust docs ios`. Expected: pass.
- [ ] **Step 5: Commit** on `native-apps`, without pushing:

```bash
git add apps/ios docs tool
git commit -m "feat(ios): page features and Secure DNS (weeks 25-26 part B)"
```
