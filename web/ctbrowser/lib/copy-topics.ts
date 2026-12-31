/**
 * The five topic pages, in English and Indonesian. Every claim is a feature that ships, in the app's
 * own words where it has them: Android strings (apps/android/app/src/main/res/values{,-in}/strings.xml),
 * which iOS and desktop generate theirs from, plus apps/ios/strings and apps/desktop/strings for
 * what only those show. Platform notes follow docs/09-browser-design.md §11. Minimum versions come
 * from the build files (apps/android/app/build.gradle.kts minSdk 24, apps/ios/project.yml 17.0,
 * apps/desktop/src-tauri/tauri.conf.json macOS 14.0, docs/decisions/2026-12-07-desktop-tauri.md for
 * Windows and Linux). Android, Windows and Linux link to their stores (PLAY, MSSTORE, SNAP in lib/copy.ts); the
 * other platforms say "Coming soon" until their store is live. No em dashes.
 */
import { MSSTORE, PLAY, SNAP, type Lang, type PageId } from "./copy";

export type Row = { label: string; sub?: string; toggle?: "on" | "off"; value?: string; go?: boolean; check?: boolean };
export type Ui =
  | { type: "sheet"; site: string; count: number; switchLabel: string; switchSub: string; listTitle: string; rows: string[] }
  | { type: "settings"; title: string; rows: Row[]; note?: string }
  | { type: "level"; title: string; options: [string, string]; on: 0 | 1; notes: [string, string] }
  | { type: "rules"; title: string; lines: string[]; note: string }
  | { type: "tabs"; title: string; group: string; tabs: { site: string; path: string; grouped?: boolean; active?: boolean }[] }
  | { type: "notice"; title: string; lines: string[] };
export type Item = { title: string; text: string; on?: string };
export type Platform = { os: string; big?: boolean; store: string; needs: string; engine: string; note?: string; url?: string };
export type Block =
  | { kind: "split"; id: string; title: string; text: string[]; on?: string; ui: Ui; flip?: boolean }
  | { kind: "grid"; id: string; title: string; intro?: string; items: Item[] }
  | { kind: "platforms"; id: string; title: string; intro: string; labels: { store: string; needs: string; engine: string; status: string; soon: string; live: string }; items: Platform[] };
export type TopicCopy = {
  meta: { title: string; description: string };
  hero: { before: string; accent: string; after: string; lead: string; facts: string[] };
  blocks: Block[];
  link?: { text: string; href: string };
  next: { label: string; page: PageId | "" };
};

const DEMO = "riverside-daily.pages.dev";
const DEMO_ROWS = ["/img/ads728x90.svg", "/js/gtag.js", "/img/promo-300x250-win.svg", "/js/beacon.js", "/js/ads.bundle.js", "/img/adsbanner-loans.svg", "/img/pixel.gif?v=1", "/img/stats.gif?p=index"];

const en: Record<PageId, TopicCopy> = {
  "ad-blocker": {
    meta: {
      title: "Ad blocker · CTBrowser",
      description: "The ad blocker built into CTBrowser: ads, trackers, pop-ups and cookie notices stopped before they load, with open source lists from uBlock Origin, EasyList and AdGuard.",
    },
    hero: {
      before: "Ads stop ",
      accent: "before they load",
      after: ".",
      lead: "The blocker is part of the browser and runs on your device. A request to an ad address is cut before a single byte downloads, so the ad never reaches your screen or uses your data.",
      facts: ["On from the first page", "Open source filter lists", "No add-on to install"],
    },
    blocks: [
      {
        kind: "split",
        id: "this-page",
        title: "What was blocked, page by page",
        text: [
          "Tap the shield next to the address to see what was stopped on the page you are reading, with the count on the shield itself.",
          "If a page looks broken, turn blocking off for that site only. Every other site stays blocked, and Site settings lists the sites you changed.",
        ],
        ui: { type: "sheet", site: DEMO, count: 10, switchLabel: "Block ads on this site", switchSub: "Turn off if the page looks broken.", listTitle: "Ads and trackers blocked on this page", rows: DEMO_ROWS },
      },
      {
        kind: "split",
        id: "levels",
        flip: true,
        title: "Two levels, picked for your device",
        text: [
          "Standard blocks ads, trackers, cookie notices and app banners. Maximum also hides social widgets, pop-ups, newsletter and chat boxes.",
          "CTBrowser starts on the level that suits your device's memory. You can change it at any time.",
        ],
        ui: {
          type: "level",
          title: "Blocking level",
          options: ["Standard", "Maximum"],
          on: 0,
          notes: ["Ads, trackers, cookie notices and app banners. Uses less memory.", "Also hides social widgets, pop-ups, newsletter and chat boxes. Pages break a little more often."],
        },
      },
      {
        kind: "split",
        id: "lists",
        title: "Open source lists, straight from their makers",
        text: [
          "The rules come from open source lists by uBlock Origin, EasyList and AdGuard, downloaded straight from their maintainers and checked for updates every few days.",
          "A regional list for your language or country is switched on for you, such as ABPindo in Indonesia. Until the lists arrive, basic blocking already works.",
        ],
        ui: {
          type: "settings",
          title: "Filter lists",
          rows: [
            { label: "Ads", toggle: "on" },
            { label: "Trackers", toggle: "on" },
            { label: "Cookie notices and app banners", sub: "Consent pop-ups and \"open in app\" bars", toggle: "on" },
            { label: "Regional", sub: "ABPindo", toggle: "on" },
            { label: "Update lists now", go: true },
          ],
          note: "Downloaded straight from their open source maintainers and checked for updates every few days.",
        },
      },
      {
        kind: "split",
        id: "my-filters",
        flip: true,
        title: "Your own rules",
        text: [
          "My filters takes your own rules, one per line, written as in uBlock Origin and AdGuard. They are checked before the lists.",
          "Or tap Block element and then the part of the page you want gone. Links and images have Block domain and Block link in their menu.",
        ],
        ui: { type: "rules", title: "My filters", lines: ["||ads.example.com^", "example.com##.newsletter-box", "! Your own rules, checked before the lists"], note: "One rule per line, written as in uBlock Origin and AdGuard." },
      },
      {
        kind: "grid",
        id: "more",
        title: "And the small things",
        items: [
          { title: "Pop-up ads", text: "A pop-up ad tab is closed and you stay on the page you were reading." },
          { title: "Empty ad spaces", text: "Hidden, so the page closes up around the text. On from the start." },
          { title: "Tracking parameters", text: "fbclid and similar tags are removed from the links you open, so the next site does not learn where you came from.", on: "On Android, macOS and Windows" },
          { title: "Blocked this week", text: "Settings shows how many ads and trackers were blocked this week, counted on your device." },
          { title: "Pages your filters block", text: "Shown as a notice instead of the page, with Open anyway when you want it." },
          { title: "Privacy report", text: "Which other sites a page contacted, and which of them were blocked. Kept in memory only." },
        ],
      },
    ],
    next: { label: "Security", page: "security" },
  },
  security: {
    meta: {
      title: "Security · CTBrowser",
      description: "Secure connections first, Secure DNS, WebRTC blocking, Global Privacy Control and incognito tabs you can lock: the security settings in CTBrowser, in the app's own words.",
    },
    hero: {
      before: "Safer connections, ",
      accent: "from the start",
      after: ".",
      lead: "These are the settings in Privacy and security, in the words the app uses. Some are on from the first launch, the rest are one switch away.",
      facts: ["https:// first", "Secure DNS", "Global Privacy Control on"],
    },
    blocks: [
      {
        kind: "split",
        id: "settings",
        title: "https:// first, always",
        text: [
          "Always use secure connections opens sites with https:// first and warns you before one that doesn't support it. It is on from the start.",
          "When a connection is not private, CTBrowser says so before the page loads, and you decide.",
        ],
        ui: {
          type: "settings",
          title: "Privacy and security",
          rows: [
            { label: "Always use secure connections", sub: "Opens sites with https:// first and warns you before one that doesn't support it", toggle: "on" },
            { label: "Secure DNS", value: "Cloudflare", go: true },
            { label: "Block WebRTC", toggle: "off" },
            { label: "Ask sites not to sell or share my data", sub: "Global Privacy Control", toggle: "on" },
            { label: "Clear data on exit", toggle: "off" },
          ],
        },
      },
      {
        kind: "split",
        id: "dns",
        flip: true,
        title: "Secure DNS",
        text: [
          "Looks up sites over an encrypted connection, so your network cannot see or change where you go.",
          "Pick Cloudflare, Quad9, AdGuard or Google, or type your own https:// address. With Only use Secure DNS, a page does not load rather than fall back to your network's DNS.",
        ],
        ui: {
          type: "settings",
          title: "Secure DNS",
          rows: [
            { label: "Off" },
            { label: "Cloudflare", check: true },
            { label: "Quad9" },
            { label: "AdGuard" },
            { label: "Google" },
            { label: "Only use Secure DNS", toggle: "off" },
          ],
        },
      },
      {
        kind: "split",
        id: "ip",
        title: "Your address and your wishes",
        text: [
          "Block WebRTC hides your IP address from sites. Video calls in the browser will not work while it is on.",
          "Ask sites not to sell or share my data sends Global Privacy Control, on by default. A Do Not Track request is one switch away. Many sites ignore it.",
        ],
        ui: {
          type: "settings",
          title: "Privacy and security",
          rows: [
            { label: "Block WebRTC", sub: "Hides your IP address from sites. Video calls in the browser will not work.", toggle: "on" },
            { label: "Ask sites not to sell or share my data", sub: "Global Privacy Control", toggle: "on" },
            { label: "Send a \"Do Not Track\" request", sub: "Many sites ignore it.", toggle: "off" },
          ],
        },
      },
      {
        kind: "grid",
        id: "more",
        title: "More between you and the page",
        items: [
          { title: "Safe Browsing", text: "Dangerous sites are checked with your system's own protection: the WebView's on Android, the fraudulent site warning on Apple devices, SmartScreen on Windows.", on: "Not available on Linux" },
          { title: "Lock incognito tabs", text: "Locked when you leave. Open them again with your fingerprint, face or screen lock.", on: "On Android and iOS" },
          { title: "Clear data on exit", text: "Open tabs, history, cookies and cached files, cleared when CTBrowser opens again after being closed." },
          { title: "Site settings", text: "JavaScript, pop-ups, camera, microphone and more, for each site on its own." },
          { title: "Third-party cookies", text: "Blocked by default, so other sites inside a page cannot remember you.", on: "On Android" },
          { title: "User agent per site", text: "Choose how CTBrowser introduces itself to a site that needs it." },
        ],
      },
    ],
    next: { label: "Privacy", page: "private-browsing" },
  },
  "private-browsing": {
    meta: {
      title: "Privacy · CTBrowser",
      description: "No account and no analytics in CTBrowser. History, bookmarks and settings stay on your device, incognito keeps nothing, and DuckDuckGo is the default search engine.",
    },
    hero: {
      before: "Private ",
      accent: "from the start",
      after: ".",
      lead: "No account, no analytics in the app, and nothing about your browsing on our servers. What CTBrowser keeps stays on your device.",
      facts: ["No account", "No analytics", "DuckDuckGo by default"],
    },
    blocks: [
      {
        kind: "split",
        id: "device",
        title: "What stays on your device",
        text: [
          "History, bookmarks, open tabs, settings and the rest are stored on your device only. There is no account and nothing to sync.",
          "On Android, app backup is off, so this data does not go to a cloud backup either.",
        ],
        ui: {
          type: "settings",
          title: "Stored on this device",
          rows: [{ label: "History" }, { label: "Bookmarks" }, { label: "Open tabs" }, { label: "Site settings" }, { label: "Cookies and site data" }, { label: "Offline pages" }],
        },
      },
      {
        kind: "split",
        id: "incognito",
        flip: true,
        title: "Incognito that keeps nothing",
        text: [
          "Incognito tabs save no history, and their cookies and site data are deleted when you close the last one. Search suggestions and trending searches are never sent from them.",
          "On Android and iOS you can lock them when you leave, and open them again with your fingerprint, face or screen lock.",
        ],
        ui: {
          type: "notice",
          title: "You're incognito",
          lines: ["Pages you view here won't be saved in history. Sites, your network, and downloads can still see what you do.", "Cookies and site data are deleted when you close the last incognito tab."],
        },
      },
      {
        kind: "split",
        id: "search",
        title: "Search, your way",
        text: [
          "DuckDuckGo is the default search engine. Google, Bing, Startpage, Ecosia and Brave Search are one setting away.",
          "Search suggestions send what you type to your search engine, never in incognito. Trending searches send only your country code to ctbrowser.com, and never in incognito.",
        ],
        ui: {
          type: "settings",
          title: "Search engine",
          rows: [{ label: "DuckDuckGo", check: true }, { label: "Google" }, { label: "Bing" }, { label: "Startpage" }, { label: "Ecosia" }, { label: "Brave Search" }],
        },
      },
      {
        kind: "grid",
        id: "more",
        title: "What we do not collect, and what to know",
        items: [
          { title: "No analytics", text: "Nothing in the app counts or reports what you do. There are no analytics or advertising libraries in it." },
          { title: "Diagnostics only when you send them", text: "Share diagnostics shows everything first: versions, settings and errors, with no history or anything you typed.", on: "On Android and iOS" },
          { title: "Clear browsing data", text: "History, cookies and cached files, from the last hour to all time." },
          { title: "Incognito screenshots", text: "Screenshots of incognito tabs are blocked.", on: "On Android" },
          { title: "One thing Android adds", text: "Android System WebView adds a header with the app's name to requests, and CTBrowser cannot remove it. The privacy policy explains it." },
          { title: "No logs on our side", text: "The trending service on ctbrowser.com gets only a country code and keeps no logs." },
        ],
      },
    ],
    link: { text: "Read the privacy policy", href: "/privacy" },
    next: { label: "Features", page: "features" },
  },
  features: {
    meta: {
      title: "Features · CTBrowser",
      description: "Tabs and tab groups, bookmarks with HTML import and export, a simplified view for reading, offline copies, find in page, downloads and the rest of CTBrowser.",
    },
    hero: {
      before: "Everything else ",
      accent: "a browser needs",
      after: ".",
      lead: "Tabs, bookmarks, reading, downloads and the rest, around the same small app. Where a feature is on some platforms only, it says which.",
      facts: ["13 languages", "Address bar top or bottom", "Offline copies"],
    },
    blocks: [
      {
        kind: "split",
        id: "tabs",
        title: "Tabs and tab groups",
        text: [
          "Your tabs in a grid with a picture of each page, in groups you name. Search your tabs, reopen a closed tab, or pick up a recent one.",
          "On a computer, tabs sit in a strip, with windows and a tab moved to its own window.",
        ],
        on: "Tab grid and groups on Android and iOS",
        ui: {
          type: "tabs",
          title: "Tabs",
          group: "Reading",
          tabs: [
            { site: DEMO, path: "/city/cycling-path", grouped: true, active: true },
            { site: "en.wikipedia.org", path: "/wiki/Bicycle", grouped: true },
            { site: "duckduckgo.com", path: "/?q=bike+lanes" },
            { site: "ctbrowser.com", path: "/features" },
          ],
        },
      },
      {
        kind: "split",
        id: "reading",
        flip: true,
        title: "Read without the clutter",
        text: [
          "Simplified view shows the article without menus and boxes. Find in page, and text size from 50 to 300%.",
          "Save an offline copy to read without a connection, or keep it for later in the reading list.",
        ],
        on: "Reading list on Android and iOS",
        ui: {
          type: "settings",
          title: "Page",
          rows: [{ label: "Simplified view", go: true }, { label: "Find in page", go: true }, { label: "Text size", value: "100%" }, { label: "Offline copy", go: true }, { label: "Reading list", go: true }],
        },
      },
      {
        kind: "split",
        id: "bookmarks",
        title: "Bookmarks and history",
        text: [
          "Bring your bookmarks from another browser and take them anywhere: import and export use the standard HTML bookmark file.",
          "History stays on your device, and you clear it by the hour, the day, the week or all of it.",
        ],
        on: "Bookmarks bar on desktop",
        ui: {
          type: "settings",
          title: "Bookmarks",
          rows: [{ label: "Import bookmarks", go: true }, { label: "Export bookmarks", go: true }, { label: "History", go: true }, { label: "Clear browsing data", sub: "History, cookies and cached files", go: true }],
        },
      },
      {
        kind: "grid",
        id: "more",
        title: "And the rest",
        items: [
          { title: "Address bar top or bottom", text: "Bottom puts it within thumb reach. The toolbar can hide while you scroll.", on: "On Android and iOS" },
          { title: "Dark mode for sites", text: "Darkens pages that have no dark style while CTBrowser is dark.", on: "On Android" },
          { title: "Desktop site", text: "For one tab, or for every site by default.", on: "On Android and iOS" },
          { title: "Downloads", text: "Ask before downloading. On Android and iOS, large files wait for Wi-Fi." },
          { title: "Search by voice and widget", text: "Search from your Home screen, or by voice.", on: "On Android and iOS" },
          { title: "Search shortcuts", text: "Type g, ddg, b or w and a space to search once with Google, DuckDuckGo, Bing or Wikipedia." },
          { title: "Scan QR code", text: "Open a link from a code with the camera.", on: "On iOS" },
          { title: "Add to Home screen", text: "Put a site on your Home screen like an app.", on: "On Android" },
          { title: "Print and page source", text: "Print a page, or view its source." },
        ],
      },
    ],
    next: { label: "Download", page: "download" },
  },
  download: {
    meta: {
      title: "Download · CTBrowser",
      description: "CTBrowser for Android, iOS, macOS, Windows and Linux: what each one needs, which page engine it uses, and when it comes to each store.",
    },
    hero: {
      before: "One browser, ",
      accent: "on every device",
      after: ".",
      lead: "CTBrowser is made for Android, iOS, macOS, Windows and Linux. Android is on Google Play, Windows on Microsoft Store and Linux on Snap Store. iOS and macOS follow here as they go live.",
      facts: ["No account", "13 languages", "2.2 MB on Android"],
    },
    blocks: [
      {
        kind: "platforms",
        id: "platforms",
        title: "Pick your device",
        intro: "Each version uses the page engine your system already has, so CTBrowser itself stays small.",
        labels: { store: "Store", needs: "Needs", engine: "Page engine", status: "Status", soon: "Coming soon", live: "Get it on" },
        items: [
          { os: "Android", big: true, store: "Google Play", needs: "Android 7.0 or later", engine: "Android System WebView", note: "2.2 MB to download on a 64-bit ARM phone, version 1.0.8, measured on 31 December 2026.", url: PLAY },
          { os: "iOS", big: true, store: "App Store", needs: "iOS 17 or later, iPhone", engine: "WKWebView" },
          { os: "macOS", store: "Mac App Store", needs: "macOS 14 or later", engine: "WKWebView" },
          { os: "Windows", store: "Microsoft Store", needs: "Windows 10 (2004) or later", engine: "WebView2", url: MSSTORE },
          { os: "Linux", store: "Snap Store", needs: "A 64-bit system with snapd, Intel, AMD or ARM", engine: "WebKitGTK", note: "In a terminal: sudo snap install ctbrowser", url: SNAP },
        ],
      },
      {
        kind: "grid",
        id: "same",
        title: "The same everywhere",
        items: [
          { title: "The same blocker", text: "The same lists, the same two levels and My filters on every device." },
          { title: "The same words", text: "Settings read the same on a phone and a computer, in 13 languages." },
          { title: "Nothing to sign in to", text: "No account on any device. Your data stays on each one." },
        ],
      },
    ],
    next: { label: "Back to the start", page: "" },
  },
};

const id: Record<PageId, TopicCopy> = {
  "ad-blocker": {
    meta: {
      title: "Pemblokir iklan · CTBrowser",
      description: "Pemblokir iklan bawaan CTBrowser: iklan, pelacak, pop-up dan pemberitahuan cookie dihentikan sebelum dimuat, dengan daftar open source dari uBlock Origin, EasyList dan AdGuard.",
    },
    hero: {
      before: "Iklan berhenti ",
      accent: "sebelum dimuat",
      after: ".",
      lead: "Pemblokirnya bagian dari browser dan berjalan di perangkat Anda. Request ke alamat iklan diputus sebelum satu byte pun diunduh, jadi iklan tidak muncul di layar dan tidak memakai kuota Anda.",
      facts: ["Aktif sejak halaman pertama", "Daftar filter open source", "Tanpa add-on"],
    },
    blocks: [
      {
        kind: "split",
        id: "this-page",
        title: "Apa yang diblokir, per halaman",
        text: [
          "Ketuk ikon perisai di samping alamat untuk melihat apa yang dihentikan di halaman yang sedang Anda baca, dengan jumlahnya di perisai itu sendiri.",
          "Kalau halaman terlihat rusak, matikan blokir untuk situs itu saja. Situs lain tetap diblokir, dan Setelan situs mencatat situs yang Anda ubah.",
        ],
        ui: { type: "sheet", site: DEMO, count: 10, switchLabel: "Blokir iklan di situs ini", switchSub: "Nonaktifkan jika halaman terlihat rusak.", listTitle: "Iklan dan pelacak yang diblokir di halaman ini", rows: DEMO_ROWS },
      },
      {
        kind: "split",
        id: "levels",
        flip: true,
        title: "Dua tingkat, sesuai perangkat Anda",
        text: [
          "Standar memblokir iklan, pelacak, pemberitahuan cookie dan banner aplikasi. Maksimal juga menyembunyikan widget sosial, pop-up, kotak newsletter dan chat.",
          "CTBrowser mulai di tingkat yang cocok dengan memori perangkat Anda. Anda bisa menggantinya kapan saja.",
        ],
        ui: {
          type: "level",
          title: "Tingkat pemblokiran",
          options: ["Standar", "Maksimal"],
          on: 0,
          notes: ["Iklan, pelacak, pemberitahuan cookie, dan banner aplikasi. Hemat memori.", "Juga menyembunyikan widget sosial, pop-up, kotak newsletter dan chat. Halaman sedikit lebih sering rusak."],
        },
      },
      {
        kind: "split",
        id: "lists",
        title: "Daftar open source, langsung dari pembuatnya",
        text: [
          "Aturannya berasal dari daftar open source buatan uBlock Origin, EasyList dan AdGuard, diunduh langsung dari pengelolanya dan diperiksa pembaruannya setiap beberapa hari.",
          "Daftar regional untuk bahasa atau negara Anda dinyalakan otomatis, misalnya ABPindo di Indonesia. Sebelum daftar selesai diunduh, pemblokiran dasar sudah berjalan.",
        ],
        ui: {
          type: "settings",
          title: "Daftar filter",
          rows: [
            { label: "Iklan", toggle: "on" },
            { label: "Pelacak", toggle: "on" },
            { label: "Pemberitahuan cookie dan banner aplikasi", sub: "Pop-up persetujuan dan bilah \"buka di aplikasi\"", toggle: "on" },
            { label: "Regional", sub: "ABPindo", toggle: "on" },
            { label: "Perbarui daftar sekarang", go: true },
          ],
          note: "Diunduh langsung dari pengelola open source-nya dan diperiksa pembaruannya setiap beberapa hari.",
        },
      },
      {
        kind: "split",
        id: "my-filters",
        flip: true,
        title: "Aturan Anda sendiri",
        text: [
          "Filter saya menerima aturan Anda sendiri, satu per baris, ditulis seperti di uBlock Origin dan AdGuard. Aturan ini dicek sebelum daftar.",
          "Atau ketuk Blokir elemen, lalu bagian halaman yang ingin dihilangkan. Link dan gambar punya Blokir domain dan Blokir link di menunya.",
        ],
        ui: { type: "rules", title: "Filter saya", lines: ["||ads.example.com^", "example.com##.newsletter-box", "! Aturan Anda sendiri, dicek sebelum daftar"], note: "Satu aturan per baris, ditulis seperti di uBlock Origin dan AdGuard." },
      },
      {
        kind: "grid",
        id: "more",
        title: "Dan hal-hal kecilnya",
        items: [
          { title: "Iklan pop-up", text: "Tab iklan pop-up ditutup dan Anda tetap di halaman yang sedang dibaca." },
          { title: "Ruang iklan kosong", text: "Disembunyikan, jadi halaman merapat ke teksnya. Aktif sejak awal." },
          { title: "Parameter pelacak", text: "fbclid dan tanda sejenisnya dibuang dari tautan yang Anda buka, jadi situs berikutnya tidak tahu Anda datang dari mana.", on: "Di Android, macOS dan Windows" },
          { title: "Diblokir minggu ini", text: "Setelan menunjukkan berapa iklan dan pelacak yang diblokir minggu ini, dihitung di perangkat Anda." },
          { title: "Halaman yang diblokir filter", text: "Tampil sebagai pemberitahuan, bukan halamannya, dengan Tetap buka bila Anda memerlukannya." },
          { title: "Laporan privasi", text: "Situs lain mana saja yang dihubungi sebuah halaman, dan mana yang diblokir. Hanya disimpan di memori." },
        ],
      },
    ],
    next: { label: "Keamanan", page: "security" },
  },
  security: {
    meta: {
      title: "Keamanan · CTBrowser",
      description: "Koneksi aman lebih dulu, DNS aman, blokir WebRTC, Global Privacy Control dan tab incognito yang bisa dikunci: pengaturan keamanan CTBrowser, dengan kata-kata app itu sendiri.",
    },
    hero: {
      before: "Koneksi lebih aman, ",
      accent: "sejak awal",
      after: ".",
      lead: "Inilah pengaturan di Privasi dan keamanan, dengan kata-kata yang dipakai app. Sebagian menyala sejak pertama dibuka, sisanya cukup satu sakelar.",
      facts: ["https:// lebih dulu", "DNS aman", "Global Privacy Control menyala"],
    },
    blocks: [
      {
        kind: "split",
        id: "settings",
        title: "Selalu https:// lebih dulu",
        text: [
          "Selalu gunakan koneksi aman membuka situs dengan https:// lebih dulu dan memberi peringatan sebelum membuka situs yang tidak mendukungnya. Menyala sejak awal.",
          "Saat koneksi tidak pribadi, CTBrowser memberi tahu sebelum halaman dimuat, dan Anda yang memutuskan.",
        ],
        ui: {
          type: "settings",
          title: "Privasi dan keamanan",
          rows: [
            { label: "Selalu gunakan koneksi aman", sub: "Membuka situs dengan https:// lebih dulu dan memberi peringatan sebelum membuka situs yang tidak mendukungnya", toggle: "on" },
            { label: "DNS aman", value: "Cloudflare", go: true },
            { label: "Blokir WebRTC", toggle: "off" },
            { label: "Minta situs tidak menjual atau membagikan data saya", sub: "Global Privacy Control", toggle: "on" },
            { label: "Hapus data saat keluar", toggle: "off" },
          ],
        },
      },
      {
        kind: "split",
        id: "dns",
        flip: true,
        title: "DNS aman",
        text: [
          "Mencari alamat situs lewat koneksi terenkripsi, sehingga jaringan Anda tidak dapat melihat atau mengubah tujuan Anda.",
          "Pilih Cloudflare, Quad9, AdGuard atau Google, atau ketik alamat https:// Anda sendiri. Dengan Hanya gunakan DNS aman, halaman tidak dimuat alih-alih memakai DNS jaringan Anda.",
        ],
        ui: {
          type: "settings",
          title: "DNS aman",
          rows: [
            { label: "Nonaktif" },
            { label: "Cloudflare", check: true },
            { label: "Quad9" },
            { label: "AdGuard" },
            { label: "Google" },
            { label: "Hanya gunakan DNS aman", toggle: "off" },
          ],
        },
      },
      {
        kind: "split",
        id: "ip",
        title: "Alamat Anda dan keinginan Anda",
        text: [
          "Blokir WebRTC menyembunyikan alamat IP Anda dari situs. Panggilan video di browser tidak bisa dipakai selama menyala.",
          "Minta situs tidak menjual atau membagikan data saya mengirim Global Privacy Control, menyala sejak awal. Permintaan \"Jangan Lacak\" cukup satu sakelar. Banyak situs mengabaikannya.",
        ],
        ui: {
          type: "settings",
          title: "Privasi dan keamanan",
          rows: [
            { label: "Blokir WebRTC", sub: "Menyembunyikan alamat IP Anda dari situs. Panggilan video di browser tidak akan bisa dipakai.", toggle: "on" },
            { label: "Minta situs tidak menjual atau membagikan data saya", sub: "Global Privacy Control", toggle: "on" },
            { label: "Kirim permintaan \"Jangan Lacak\"", sub: "Banyak situs mengabaikannya.", toggle: "off" },
          ],
        },
      },
      {
        kind: "grid",
        id: "more",
        title: "Lebih banyak di antara Anda dan halaman",
        items: [
          { title: "Penjelajahan Aman", text: "Situs berbahaya dicek dengan perlindungan sistem Anda sendiri: milik WebView di Android, peringatan situs penipuan di perangkat Apple, SmartScreen di Windows.", on: "Tidak tersedia di Linux" },
          { title: "Kunci tab incognito", text: "Dikunci saat Anda keluar. Buka lagi dengan sidik jari, wajah, atau kunci layar.", on: "Di Android dan iOS" },
          { title: "Hapus data saat keluar", text: "Tab terbuka, histori, cookie dan file cache, dihapus saat CTBrowser dibuka lagi setelah ditutup." },
          { title: "Setelan situs", text: "JavaScript, pop-up, kamera, mikrofon dan lainnya, untuk tiap situs sendiri-sendiri." },
          { title: "Cookie pihak ketiga", text: "Diblokir sejak awal, jadi situs lain di dalam halaman tidak bisa mengingat Anda.", on: "Di Android" },
          { title: "User agent per situs", text: "Pilih cara CTBrowser memperkenalkan diri ke situs yang membutuhkannya." },
        ],
      },
    ],
    next: { label: "Privasi", page: "private-browsing" },
  },
  "private-browsing": {
    meta: {
      title: "Privasi · CTBrowser",
      description: "Tanpa akun dan tanpa analitik di CTBrowser. Histori, bookmark dan pengaturan tetap di perangkat Anda, incognito tidak menyimpan apa pun, dan DuckDuckGo sebagai mesin pencari bawaan.",
    },
    hero: {
      before: "Pribadi ",
      accent: "sejak awal",
      after: ".",
      lead: "Tanpa akun, tanpa analitik di dalam app, dan tidak ada apa pun tentang penjelajahan Anda di server kami. Yang disimpan CTBrowser tetap di perangkat Anda.",
      facts: ["Tanpa akun", "Tanpa analitik", "DuckDuckGo sebagai bawaan"],
    },
    blocks: [
      {
        kind: "split",
        id: "device",
        title: "Yang tetap di perangkat Anda",
        text: [
          "Histori, bookmark, tab terbuka, pengaturan dan lainnya disimpan di perangkat Anda saja. Tidak ada akun dan tidak ada yang disinkronkan.",
          "Di Android, cadangan app dimatikan, jadi data ini juga tidak masuk ke cadangan cloud.",
        ],
        ui: {
          type: "settings",
          title: "Tersimpan di perangkat ini",
          rows: [{ label: "Histori" }, { label: "Bookmark" }, { label: "Tab terbuka" }, { label: "Setelan situs" }, { label: "Cookie dan data situs" }, { label: "Halaman offline" }],
        },
      },
      {
        kind: "split",
        id: "incognito",
        flip: true,
        title: "Incognito yang tidak menyimpan apa pun",
        text: [
          "Tab incognito tidak menyimpan histori, dan cookie serta data situsnya dihapus saat tab incognito terakhir ditutup. Saran penelusuran dan penelusuran trending tidak pernah dikirim dari sana.",
          "Di Android dan iOS Anda bisa menguncinya saat keluar, lalu membukanya lagi dengan sidik jari, wajah, atau kunci layar.",
        ],
        ui: {
          type: "notice",
          title: "Anda dalam mode samaran",
          lines: ["Halaman yang Anda lihat di sini tidak akan disimpan di histori. Situs, jaringan Anda, dan download tetap dapat melihat aktivitas Anda.", "Cookie dan data situs dihapus saat Anda menutup tab samaran terakhir."],
        },
      },
      {
        kind: "split",
        id: "search",
        title: "Cari dengan cara Anda",
        text: [
          "DuckDuckGo adalah mesin pencari bawaan. Google, Bing, Startpage, Ecosia dan Brave Search cukup satu pengaturan.",
          "Saran penelusuran mengirim yang Anda ketik ke mesin telusur, tidak pernah dalam mode samaran. Penelusuran trending hanya mengirim kode negara Anda ke ctbrowser.com, dan tidak pernah dalam mode samaran.",
        ],
        ui: {
          type: "settings",
          title: "Mesin telusur",
          rows: [{ label: "DuckDuckGo", check: true }, { label: "Google" }, { label: "Bing" }, { label: "Startpage" }, { label: "Ecosia" }, { label: "Brave Search" }],
        },
      },
      {
        kind: "grid",
        id: "more",
        title: "Yang tidak kami kumpulkan, dan yang perlu Anda tahu",
        items: [
          { title: "Tanpa analitik", text: "Tidak ada apa pun di app yang menghitung atau melaporkan kegiatan Anda. Tidak ada library analitik atau iklan di dalamnya." },
          { title: "Diagnostik hanya bila Anda mengirimnya", text: "Bagikan diagnostik menampilkan semuanya lebih dulu: versi, setelan dan galat, tanpa riwayat atau apa pun yang Anda ketik.", on: "Di Android dan iOS" },
          { title: "Hapus data penjelajahan", text: "Histori, cookie dan file cache, dari satu jam terakhir sampai semuanya." },
          { title: "Tangkapan layar incognito", text: "Tangkapan layar tab incognito diblokir.", on: "Di Android" },
          { title: "Satu hal yang ditambahkan Android", text: "Android System WebView menambahkan header berisi nama app ke request, dan CTBrowser tidak bisa membuangnya. Kebijakan privasi menjelaskannya." },
          { title: "Tanpa log di pihak kami", text: "Layanan trending di ctbrowser.com hanya menerima kode negara dan tidak menyimpan log." },
        ],
      },
    ],
    link: { text: "Baca kebijakan privasi", href: "/privacy" },
    next: { label: "Fitur", page: "features" },
  },
  features: {
    meta: {
      title: "Fitur · CTBrowser",
      description: "Tab dan grup tab, bookmark dengan impor dan ekspor HTML, tampilan sederhana untuk membaca, salinan offline, cari di halaman, download dan fitur CTBrowser lainnya.",
    },
    hero: {
      before: "Semua yang lain ",
      accent: "dari sebuah browser",
      after: ".",
      lead: "Tab, bookmark, membaca, download dan lainnya, di sekitar app kecil yang sama. Bila fitur hanya ada di sebagian platform, disebutkan yang mana.",
      facts: ["13 bahasa", "Address bar di atas atau bawah", "Salinan offline"],
    },
    blocks: [
      {
        kind: "split",
        id: "tabs",
        title: "Tab dan grup tab",
        text: [
          "Tab Anda dalam grid dengan gambar tiap halaman, dalam grup yang Anda beri nama. Cari tab Anda, buka lagi tab yang ditutup, atau ambil tab terbaru.",
          "Di komputer, tab ada di satu baris, dengan jendela dan tab yang bisa dipindah ke jendelanya sendiri.",
        ],
        on: "Grid tab dan grup di Android dan iOS",
        ui: {
          type: "tabs",
          title: "Tab",
          group: "Bacaan",
          tabs: [
            { site: DEMO, path: "/city/cycling-path", grouped: true, active: true },
            { site: "id.wikipedia.org", path: "/wiki/Sepeda", grouped: true },
            { site: "duckduckgo.com", path: "/?q=jalur+sepeda" },
            { site: "ctbrowser.com", path: "/id/features" },
          ],
        },
      },
      {
        kind: "split",
        id: "reading",
        flip: true,
        title: "Membaca tanpa gangguan",
        text: [
          "Tampilan sederhana menampilkan artikel tanpa menu dan kotak samping. Cari di halaman, dan ukuran teks dari 50 sampai 300%.",
          "Simpan salinan offline untuk dibaca tanpa koneksi, atau simpan untuk nanti di daftar bacaan.",
        ],
        on: "Daftar bacaan di Android dan iOS",
        ui: {
          type: "settings",
          title: "Halaman",
          rows: [{ label: "Tampilan sederhana", go: true }, { label: "Cari di halaman", go: true }, { label: "Ukuran teks", value: "100%" }, { label: "Salinan offline", go: true }, { label: "Daftar bacaan", go: true }],
        },
      },
      {
        kind: "split",
        id: "bookmarks",
        title: "Bookmark dan histori",
        text: [
          "Bawa bookmark dari browser lain dan bawa ke mana saja: impor dan ekspor memakai file bookmark HTML standar.",
          "Histori tetap di perangkat Anda, dan bisa dihapus per jam, per hari, per minggu atau semuanya.",
        ],
        on: "Bilah bookmark di desktop",
        ui: {
          type: "settings",
          title: "Bookmark",
          rows: [{ label: "Impor bookmark", go: true }, { label: "Ekspor bookmark", go: true }, { label: "Histori", go: true }, { label: "Hapus data penjelajahan", sub: "Histori, cookie, dan file cache", go: true }],
        },
      },
      {
        kind: "grid",
        id: "more",
        title: "Dan lainnya",
        items: [
          { title: "Address bar di atas atau bawah", text: "Di bawah berarti dalam jangkauan ibu jari. Toolbar bisa tersembunyi saat menggulir.", on: "Di Android dan iOS" },
          { title: "Mode gelap untuk situs", text: "Menggelapkan halaman yang tidak punya gaya gelap saat CTBrowser gelap.", on: "Di Android" },
          { title: "Situs desktop", text: "Untuk satu tab, atau untuk semua situs sebagai bawaan.", on: "Di Android dan iOS" },
          { title: "Download", text: "Tanya sebelum mendownload. Di Android dan iOS, file besar menunggu Wi-Fi." },
          { title: "Telusuri dengan suara dan widget", text: "Cari dari layar utama, atau dengan suara.", on: "Di Android dan iOS" },
          { title: "Pintasan penelusuran", text: "Ketik g, ddg, b atau w lalu spasi untuk sekali mencari dengan Google, DuckDuckGo, Bing atau Wikipedia." },
          { title: "Pindai kode QR", text: "Buka tautan dari sebuah kode dengan kamera.", on: "Di iOS" },
          { title: "Tambahkan ke layar utama", text: "Taruh situs di layar utama seperti app.", on: "Di Android" },
          { title: "Cetak dan sumber halaman", text: "Cetak halaman, atau lihat sumbernya." },
        ],
      },
    ],
    next: { label: "Unduh", page: "download" },
  },
  download: {
    meta: {
      title: "Unduh · CTBrowser",
      description: "CTBrowser untuk Android, iOS, macOS, Windows dan Linux: kebutuhan tiap versi, mesin halaman yang dipakai, dan kapan hadir di tiap toko.",
    },
    hero: {
      before: "Satu browser, ",
      accent: "di setiap perangkat",
      after: ".",
      lead: "CTBrowser dibuat untuk Android, iOS, macOS, Windows dan Linux. Versi Android sudah ada di Google Play, Windows di Microsoft Store dan Linux di Snap Store. Versi iOS dan macOS menyusul di sini begitu terbit.",
      facts: ["Tanpa akun", "13 bahasa", "2,2 MB di Android"],
    },
    blocks: [
      {
        kind: "platforms",
        id: "platforms",
        title: "Pilih perangkat Anda",
        intro: "Tiap versi memakai mesin halaman yang sudah ada di sistem Anda, jadi CTBrowser sendiri tetap kecil.",
        labels: { store: "Toko", needs: "Butuh", engine: "Mesin halaman", status: "Status", soon: "Segera", live: "Unduh di" },
        items: [
          { os: "Android", big: true, store: "Google Play", needs: "Android 7.0 atau lebih baru", engine: "Android System WebView", note: "2,2 MB untuk diunduh di ponsel ARM 64-bit, versi 1.0.8, diukur 31 Desember 2026.", url: PLAY },
          { os: "iOS", big: true, store: "App Store", needs: "iOS 17 atau lebih baru, iPhone", engine: "WKWebView" },
          { os: "macOS", store: "Mac App Store", needs: "macOS 14 atau lebih baru", engine: "WKWebView" },
          { os: "Windows", store: "Microsoft Store", needs: "Windows 10 (2004) atau lebih baru", engine: "WebView2", url: MSSTORE },
          { os: "Linux", store: "Snap Store", needs: "Sistem 64-bit dengan snapd, Intel, AMD atau ARM", engine: "WebKitGTK", note: "Lewat terminal: sudo snap install ctbrowser", url: SNAP },
        ],
      },
      {
        kind: "grid",
        id: "same",
        title: "Sama di mana pun",
        items: [
          { title: "Pemblokir yang sama", text: "Daftar yang sama, dua tingkat yang sama dan Filter saya di setiap perangkat." },
          { title: "Kata-kata yang sama", text: "Setelan terbaca sama di ponsel dan komputer, dalam 13 bahasa." },
          { title: "Tanpa perlu masuk", text: "Tidak ada akun di perangkat mana pun. Data Anda tetap di masing-masing perangkat." },
        ],
      },
    ],
    next: { label: "Kembali ke awal", page: "" },
  },
};

export const TOPICS: Record<Lang, Record<PageId, TopicCopy>> = { en, id };
