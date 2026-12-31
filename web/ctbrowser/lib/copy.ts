/**
 * The words of the home page and of the bar and footer on every page, in English and Indonesian.
 * The topic pages are in lib/copy-topics.ts. No em dashes (antislop R-02).
 */
export type Lang = "en" | "id";

export const LANGS: Record<Lang, { prefix: string; name: string; htmlLang: string }> = {
  en: { prefix: "", name: "English", htmlLang: "en" },
  id: { prefix: "/id", name: "Bahasa Indonesia", htmlLang: "id" },
};

export const SITE = "https://ctbrowser.com";
export const SUPPORT = "support@billiongroup.net";
/** The stores that are live: Google Play since 14 December 2026, Microsoft Store and Snap Store since 31 December 2026. */
export const PLAY = "https://play.google.com/store/apps/details?id=com.ctbrowser";
export const MSSTORE = "https://apps.microsoft.com/detail/9n46zg35f32t";
export const SNAP = "https://snapcraft.io/ctbrowser";

type Def = { term: string; text: string };
type SecRow = { kind: "https" | "dns" | "ip" | "lock" | "gpc"; title: string; text: string };

export type Copy = {
  title: string;
  description: string;
  hero: { kicker: string; before: string; accent: string; after: string; lead: string; cta: string; how: string; facts: string[]; scroll: string };
  ads: { title: string; text: string; switchLabel: string; switchSub: string; listTitle: string; cap: string; more: string };
  proof: { title: string; text: string; off: string; on: string; label: string; offCap: string; onCap: string };
  trackers: { title: string; trackers: Def; param: Def; broken: Def; more: string };
  security: { title: string; text: string; rows: SecRow[]; more: string };
  size: { number: string; unit: string; title: string; text: string; source: string; more: string };
  privacy: { title: string; items: string[]; more: string };
  rest: { title: string; items: { href: string; title: string; text: string }[]; closing: string; closingSub: string; cta: string };
  notFound: { title: string; text: string; home: string };
};

/**
 * The home page. Claims: the Play listing, the privacy policy, app strings (lib/copy-topics.ts
 * names the files), and two measurements: 2.2 MB (what Google Play shows for 1.0.8, and its own APKs measured,
 * docs/09 §8.4; 31 December 2026) and the 10 requests the app counted on the demo page (docs/marketing/store-shots.md).
 */
export const COPY: Record<Lang, Copy> = {
  en: {
    title: "CTBrowser: a private browser with the ad blocker built in",
    description:
      "CTBrowser is a private browser with a built-in ad blocker, made for Android, iOS, macOS, Windows and Linux. Ads, trackers and pop-ups are stopped before they load. No account, no analytics.",
    hero: {
      kicker: "Android · iOS · macOS · Windows · Linux",
      before: "Pages ",
      accent: "without ads",
      after: ", from the first one.",
      lead: "CTBrowser is a private browser with the ad blocker built in. Ads, trackers and pop-ups are stopped before they load, so they never reach your screen or use your data.",
      cta: "Download CTBrowser",
      how: "See how it works",
      facts: ["2.2 MB on Android", "No account", "No analytics"],
      scroll: "Scroll",
    },
    ads: {
      title: "Ads stop before they load",
      text: "A request to an ad address is cut on your device, before a single byte downloads. Everything else loads as usual.",
      switchLabel: "Block ads on this site",
      switchSub: "Turn off if the page looks broken.",
      listTitle: "Ads and trackers blocked on this page",
      cap: "From the demo page. On that page the app counted 10 requests: 9 ads and other requests, 1 tracker.",
      more: "How the ad blocker works",
    },
    proof: {
      title: "The same page, twice",
      text: "Riverside Daily is a made-up news site we use for tests. Its ads are fake too, but they come from the same kinds of addresses that EasyList blocks on real sites.",
      off: "Blocking off",
      on: "Blocking on",
      label: "Compare blocking off and on",
      offCap: "Blocking off for this site: a banner above the story and a loan ad stuck to the bottom.",
      onCap: "Blocking on: the story starts where the banner was.",
    },
    trackers: {
      title: "Trackers cut, links cleaned",
      trackers: { term: "Trackers", text: "Requests to tracking services are blocked with EasyPrivacy, and the shield counts them per page." },
      param: { term: "Tracking parameters", text: "Removed from the links you open on Android, macOS and Windows, so the next site does not learn where you came from." },
      broken: { term: "A site that breaks", text: "Turn blocking off for that site only, from the shield. Every other site stays blocked." },
      more: "More on privacy",
    },
    security: {
      title: "Behind the keyhole",
      text: "Security settings in the app, in the same words as on the Settings screen.",
      rows: [
        { kind: "https", title: "Always use secure connections", text: "Opens sites with https:// first and warns you before one that doesn't support it." },
        { kind: "dns", title: "Secure DNS", text: "Looks up sites over an encrypted connection, so your network cannot see or change where you go." },
        { kind: "ip", title: "Block WebRTC", text: "Hides your IP address from sites. Video calls in the browser will not work." },
        { kind: "lock", title: "Lock incognito tabs when you leave", text: "Open them again with your fingerprint, face or screen lock. On Android and iOS." },
        { kind: "gpc", title: "Ask sites not to sell or share my data", text: "Global Privacy Control, on by default. A \"Do Not Track\" request is one switch away. Many sites ignore it." },
      ],
      more: "All security settings",
    },
    size: {
      number: "2.2",
      unit: "MB",
      title: "Small, because your device already has the engine",
      text: "On Android, pages are drawn by Android System WebView, which is already on your phone and is updated through Google Play. CTBrowser adds the ad blocker, written in Rust and run on your device, and the browser around it.",
      source: "Download size on Google Play for a 64-bit ARM phone, version 1.0.8, measured on 31 December 2026.",
      more: "The engine on each platform",
    },
    privacy: {
      title: "Private by default",
      items: [
        "No account, and no analytics in the app.",
        "History, bookmarks and settings stay on your device.",
        "Incognito tabs save no history, and their cookies are deleted when you close the last one.",
        "DuckDuckGo is the default search engine. Google, Bing and others are one setting away.",
      ],
      more: "What is kept, and what is never sent",
    },
    rest: {
      title: "And the rest of a browser",
      items: [
        { href: "/features#tabs", title: "Tabs and tab groups", text: "In a grid, and a closed tab comes back with one tap." },
        { href: "/features#reading", title: "Simplified view", text: "Read the article without menus and boxes." },
        { href: "/features#reading", title: "Offline copies", text: "Save a page to read without a connection." },
        { href: "/features#bookmarks", title: "Bookmarks and history", text: "Import and export as HTML." },
        { href: "/features#more", title: "Address bar top or bottom", text: "And text size, desktop site, dark mode for sites on Android." },
        { href: "/private-browsing#search", title: "Trending searches", text: "Only your country code is sent." },
      ],
      closing: "One browser, on every device.",
      closingSub: "Android is on Google Play, Windows on Microsoft Store and Linux on Snap Store. iOS and macOS are on the way.",
      cta: "Go to downloads",
    },
    notFound: { title: "This page does not exist", text: "The address may be mistyped, or the page has moved.", home: "Go to the CTBrowser home page" },
  },
  id: {
    title: "CTBrowser: browser pribadi dengan pemblokir iklan bawaan",
    description:
      "CTBrowser adalah browser pribadi dengan pemblokir iklan bawaan, dibuat untuk Android, iOS, macOS, Windows dan Linux. Iklan, pelacak dan pop-up dihentikan sebelum dimuat. Tanpa akun, tanpa analitik.",
    hero: {
      kicker: "Android · iOS · macOS · Windows · Linux",
      before: "Halaman ",
      accent: "tanpa iklan",
      after: ", sejak halaman pertama.",
      lead: "CTBrowser adalah browser pribadi dengan pemblokir iklan bawaan. Iklan, pelacak dan pop-up dihentikan sebelum dimuat, jadi tidak muncul di layar dan tidak memakai kuota Anda.",
      cta: "Unduh CTBrowser",
      how: "Lihat cara kerjanya",
      facts: ["Unduhan Android 2,2 MB", "Tanpa akun", "Tanpa analitik"],
      scroll: "Gulir",
    },
    ads: {
      title: "Iklan berhenti sebelum dimuat",
      text: "Request ke alamat iklan diputus di perangkat Anda, sebelum satu byte pun diunduh. Request lain dimuat seperti biasa.",
      switchLabel: "Blokir iklan di situs ini",
      switchSub: "Nonaktifkan jika halaman terlihat rusak.",
      listTitle: "Iklan dan pelacak yang diblokir di halaman ini",
      cap: "Contoh dari halaman demo. Di halaman itu app menghitung 10 request: 9 iklan dan request lain, 1 pelacak.",
      more: "Cara kerja pemblokir iklan",
    },
    proof: {
      title: "Halaman yang sama, dua kali",
      text: "Riverside Daily adalah situs berita karangan yang kami pakai untuk pengujian. Iklannya juga palsu, tetapi datang dari jenis alamat yang sama dengan yang diblokir EasyList di situs sungguhan.",
      off: "Blokir mati",
      on: "Blokir menyala",
      label: "Bandingkan blokir mati dan menyala",
      offCap: "Blokir mati untuk situs ini: banner di atas berita dan iklan pinjaman menempel di bawah.",
      onCap: "Blokir menyala: berita mulai di tempat banner tadi.",
    },
    trackers: {
      title: "Pelacak diputus, tautan dibersihkan",
      trackers: { term: "Pelacak", text: "Request ke layanan pelacak diblokir dengan EasyPrivacy, dan ikon perisai menghitungnya per halaman." },
      param: { term: "Parameter pelacak", text: "Dibuang dari tautan yang Anda buka di Android, macOS dan Windows, jadi situs berikutnya tidak tahu Anda datang dari mana." },
      broken: { term: "Situs yang rusak", text: "Matikan blokir untuk situs itu saja, dari ikon perisai. Situs lain tetap diblokir." },
      more: "Lebih lanjut tentang privasi",
    },
    security: {
      title: "Di balik lubang kunci",
      text: "Pengaturan keamanan di app, dengan kata-kata yang sama seperti di layar Setelan.",
      rows: [
        { kind: "https", title: "Selalu gunakan koneksi aman", text: "Membuka situs dengan https:// lebih dulu dan memberi peringatan sebelum membuka situs yang tidak mendukungnya." },
        { kind: "dns", title: "DNS aman", text: "Mencari alamat situs lewat koneksi terenkripsi, sehingga jaringan Anda tidak dapat melihat atau mengubah tujuan Anda." },
        { kind: "ip", title: "Blokir WebRTC", text: "Menyembunyikan alamat IP Anda dari situs. Panggilan video di browser tidak akan bisa dipakai." },
        { kind: "lock", title: "Kunci tab incognito saat Anda keluar", text: "Buka lagi dengan sidik jari, wajah, atau kunci layar. Di Android dan iOS." },
        { kind: "gpc", title: "Minta situs tidak menjual atau membagikan data saya", text: "Global Privacy Control, menyala sejak awal. Permintaan \"Jangan Lacak\" cukup satu sakelar. Banyak situs mengabaikannya." },
      ],
      more: "Semua pengaturan keamanan",
    },
    size: {
      number: "2,2",
      unit: "MB",
      title: "Kecil, karena perangkat Anda sudah punya mesinnya",
      text: "Di Android, halaman ditampilkan oleh Android System WebView, yang sudah ada di ponsel Anda dan diperbarui lewat Google Play. CTBrowser menambahkan pemblokir iklan, ditulis dengan Rust dan berjalan di perangkat Anda, serta browser di sekelilingnya.",
      source: "Ukuran unduhan di Google Play untuk ponsel ARM 64-bit, versi 1.0.8, diukur 31 Desember 2026.",
      more: "Mesin halaman di tiap platform",
    },
    privacy: {
      title: "Pribadi sejak awal",
      items: [
        "Tanpa akun, dan tanpa analitik di dalam app.",
        "Histori, bookmark dan pengaturan tetap di perangkat Anda.",
        "Tab incognito tidak menyimpan histori, dan cookie-nya dihapus saat tab incognito terakhir ditutup.",
        "DuckDuckGo sebagai mesin pencari bawaan. Google, Bing dan lainnya cukup satu pengaturan.",
      ],
      more: "Apa yang disimpan, apa yang tidak pernah dikirim",
    },
    rest: {
      title: "Dan semua yang lain dari sebuah browser",
      items: [
        { href: "/features#tabs", title: "Tab dan grup tab", text: "Dalam grid, dan tab yang ditutup kembali dengan satu ketukan." },
        { href: "/features#reading", title: "Tampilan sederhana", text: "Baca artikel tanpa menu dan kotak samping." },
        { href: "/features#reading", title: "Salinan offline", text: "Simpan halaman untuk dibaca tanpa koneksi." },
        { href: "/features#bookmarks", title: "Bookmark dan histori", text: "Impor dan ekspor sebagai HTML." },
        { href: "/features#more", title: "Address bar di atas atau bawah", text: "Juga ukuran teks, situs desktop, mode gelap untuk situs di Android." },
        { href: "/private-browsing#search", title: "Penelusuran trending", text: "Hanya kode negara Anda yang dikirim." },
      ],
      closing: "Satu browser, di setiap perangkat Anda.",
      closingSub: "Android sudah ada di Google Play, Windows di Microsoft Store dan Linux di Snap Store. iOS dan macOS menyusul.",
      cta: "Ke halaman unduh",
    },
    notFound: { title: "Halaman ini tidak ada", text: "Alamatnya mungkin salah ketik, atau halamannya sudah pindah.", home: "Ke beranda CTBrowser" },
  },
};

/** The five topic pages, in menu order. Paths are the same in both languages (like /id/privacy). */
export const PAGES = ["ad-blocker", "security", "private-browsing", "features", "download"] as const;
export type PageId = (typeof PAGES)[number];

export type Shell = {
  skip: string;
  home: string;
  mainNav: string;
  menu: string;
  pages: Record<PageId, string>;
  download: string;
  language: string;
  footer: {
    tagline: string;
    product: string;
    legal: string;
    help: string;
    privacy: string;
    terms: string;
    broken: string;
    owner: string;
    lists: string;
    listsLink: string;
  };
};

/** The bar, the menu and the footer on every page. */
export const SHELL: Record<Lang, Shell> = {
  en: {
    skip: "Skip to content",
    home: "CTBrowser home",
    mainNav: "Main",
    menu: "Menu",
    pages: { "ad-blocker": "Ad blocker", security: "Security", "private-browsing": "Privacy", features: "Features", download: "Download" },
    download: "Download",
    language: "Language",
    footer: {
      tagline: "A private browser with the ad blocker built in.",
      product: "Product",
      legal: "Legal",
      help: "Help",
      privacy: "Privacy policy",
      terms: "Terms of Service",
      broken: "A site that does not work? Send us its address.",
      owner: "CTBrowser is made by Billion Group.",
      lists: "Blocking rules come from community filter lists such as EasyList and EasyPrivacy. Thank you to the people who keep them up to date.",
      listsLink: "EasyList",
    },
  },
  id: {
    skip: "Langsung ke isi",
    home: "Beranda CTBrowser",
    mainNav: "Utama",
    menu: "Menu",
    pages: { "ad-blocker": "Pemblokir iklan", security: "Keamanan", "private-browsing": "Privasi", features: "Fitur", download: "Unduh" },
    download: "Unduh",
    language: "Bahasa",
    footer: {
      tagline: "Browser pribadi dengan pemblokir iklan bawaan.",
      product: "Produk",
      legal: "Legal",
      help: "Bantuan",
      privacy: "Kebijakan privasi",
      terms: "Ketentuan layanan",
      broken: "Ada situs yang tidak berjalan? Kirim alamatnya.",
      owner: "CTBrowser dibuat oleh Billion Group.",
      lists: "Aturan blokir berasal dari daftar filter komunitas seperti EasyList dan EasyPrivacy. Terima kasih kepada orang-orang yang merawatnya.",
      listsLink: "EasyList",
    },
  },
};
