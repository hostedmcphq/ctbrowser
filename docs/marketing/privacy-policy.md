# Kebijakan privasi · CTBrowser

Versi 1.4 · 17 Desember 2026 · DNS aman aktif secara default dengan Cloudflare; versi 1.3 · 7 Desember 2026 · butir 9 penelusuran trending (docs/decisions/2026-12-07-trending.md); versi 1.2 · nama baru CTBrowser dan alamat `https://ctbrowser.com/privacy` (docs/decisions/2026-12-07-rebrand-ctbrowser.md §6); live di ctbrowser.com sejak 7 Desember 2026 (pemilik: "buatkan dan publish"; docs/decisions/2026-12-07-situs-ctbrowser.md). Versi 1.1 dengan nama lama tetap live di proyek Pages sebelumnya sampai pemilik menutupnya (docs/decisions/2026-12-06-kebijakan-privasi-pages.md)

Teks untuk `/privacy` (en) dan `/id/privacy` (id) di `https://ctbrowser.com`, proyek Cloudflare Pages `ctbrowser` (docs/decisions/2026-12-07-rebrand-ctbrowser.md §6). Bahasa sumber English. Setiap kalimat harus cocok dengan kode dan 07 §6; bila salah satunya berubah, teks ini ikut diubah, tanggal berlakunya diganti, lalu halaman dibuat ulang dan dideploy (perintah di docs/decisions/2026-12-06-kebijakan-privasi-pages.md).

Dasar tiap bagian:

| Bagian | Dasar |
|---|---|
| Tanpa akun, analitik, iklan, SDK crash | 00 §1, 07 §6, ADR-27 |
| Saran pencarian opsional dan DNS aman aktif bawaan; keduanya dapat dimatikan | 07 §6.1 |
| Data di ponsel, tanpa backup Android | 02 (tabel), 07 §6 (`allowBackup="false"`) |
| Saran pencarian ≥ 2 karakter, mati di incognito | `OmniboxService.suggest_url`, `OmniboxStore.query` |
| Filter list, User-Agent versi app, interval 24 jam sampai 14 hari | `CtApp` (`Http`), 04 §6 (`expires_hours`) |
| Favicon dari situsnya sendiri, tanpa cookie | `TabWebViews` (komentar favicon) |
| Secure DNS aktif bawaan dengan Cloudflare; 4 penyedia | `SettingsStore.secureDns`, `DOH_RESOLVERS` |
| Cari gambar (Google Lens, Bing) mengirim alamat gambar | `PageActions` |
| `X-Requested-With` | 07 §6 |
| Isi Share diagnostics | 06 §18.1 |
| Isi otomatis sandi lewat layanan sistem | 09 §11 (sesi autofill sistem), 07 §11 |
| Izin kamera, mikrofon, lokasi, biometrik | 07 §6, §13 |

## English

```
Privacy policy

CTBrowser, by Billion Group
Effective 17 December 2026

The short version: CTBrowser has no accounts, no analytics, no ads and no crash reporting service, and we have no server that receives your browsing. Search suggestions (what you type in the address bar, to your search engine) and Secure DNS (the names of sites you open, to your DNS provider) send data from your phone straight to those providers. Secure DNS is on by default with Cloudflare; you can change the provider or turn it off. Search suggestions can also be turned off. Trending searches ask our own website, ctbrowser.com, for the popular searches in your country; only a country code is sent, and it can be turned off too.

What stays on your phone
Your history, bookmarks, open tabs, reading list, download list, site settings, settings, the count of blocked requests per day, filter lists, page thumbnails and pages you save for offline reading are stored only inside the app on your phone, together with the cookies and site data that websites keep in Android System WebView. The app also keeps a small error log, without full web addresses. None of this is sent to us, and the app is excluded from Android backup, so it is not copied to a cloud backup either.

To delete it, use Settings > Privacy > Clear browsing data, or uninstall the app, which removes everything.

What the app sends, and to whom
Like any browser, CTBrowser connects to other services to do its job. These are all of them:

1. Websites you open. Pages load through Android System WebView. Each site receives what any browser sends: your IP address, the browser's identity, cookies it set earlier, and whatever you type into it. Android System WebView also adds a header with the app's package name to these requests; the app cannot remove it. Each site's own privacy policy applies.

2. Your search engine. What you search for goes to the search engine you picked (DuckDuckGo unless you change it). While you type in the address bar, after two characters, the text is sent to that search engine to get suggestions. You can turn search suggestions off in Settings, and they are never fetched in incognito tabs.

3. Filter list publishers. To block ads, the app downloads filter lists from the people who publish them (you can see each list and its address in Settings > Ad blocking > Filter lists). This happens when the app is first opened and then every 1 to 14 days, as each list asks. These servers see your IP address and the app's name and version, nothing else.

4. Site icons. The app fetches a site's icon from that same site, without cookies.

5. Secure DNS. It is on by default with Cloudflare. The names of the sites you open are sent, encrypted, to your selected DNS provider (Cloudflare, Quad9, AdGuard or Google) instead of your network's DNS. You can change the provider or turn Secure DNS off in Settings. That provider's privacy policy applies.

6. Image search, if you use it. When you choose to search for an image with Google Lens or Bing, the image's web address is sent to that search engine.

7. Voice search, if you use it. Your phone's speech recognition service turns your voice into text, under that service's own policy. CTBrowser only receives the text.

8. Downloads. Files you choose to download are fetched by Android's download manager from the site that offers them.

9. Trending searches. When you open the empty address bar, the app may ask ctbrowser.com, at most every three hours, for the popular searches in your country, which our site takes from Google Trends. Only a two-letter country code is sent (from your mobile network, SIM or phone region; without one, our site uses the country of your IP address). No cookies, identifiers or anything you typed go with it. The request passes through Cloudflare, which runs ctbrowser.com; we keep no logs of it. It never happens in incognito tabs, and you can turn it off in Settings > Search > Trending searches.

9. Autofill. When you fill in a login form, the autofill service you chose in Android settings (for example Google Password Manager) can fill in and save passwords, under its own policy. CTBrowser does not store passwords.

Google Play
If you installed CTBrowser from Google Play and your phone is set to share usage and diagnostics, Google may collect crash and freeze reports and show them to us as anonymous totals (Android vitals). This is done by Google under its privacy policy, not by the app.

Permissions
Camera, microphone and location are asked for only when a website asks to use them and you allow that site. The data goes from Android System WebView straight to that site; the app does not store or send it. Fingerprint, face and screen lock for incognito tabs are checked by Android; the app never receives them. The notification permission is used to show download progress.

Share diagnostics
In Settings > About, Share diagnostics shows you a report first: app, Android and WebView versions, phone model, processor type, memory, language, settings that change how pages load, the state of each filter list, and the last lines of the error log. It contains no history, bookmarks or full web addresses. It is sent only if you tap Share, to the app or person you choose.

Children
CTBrowser is not directed at children under 13.

Changes
If this policy changes, the new version will be posted on this page with a new date.

Contact
Billion Group, support@billiongroup.net
```

## Bahasa Indonesia

```
Kebijakan privasi

CTBrowser, oleh Billion Group
Berlaku 17 Desember 2026

Ringkasnya: CTBrowser tidak punya akun, analitik, iklan, maupun layanan laporan crash, dan kami tidak punya server yang menerima aktivitas browsing Anda. Saran penelusuran (yang Anda ketik di address bar, ke mesin pencari Anda) dan DNS aman (nama situs yang Anda buka, ke penyedia DNS Anda) mengirim data dari ponsel Anda langsung ke penyedia tersebut. DNS aman aktif secara default dengan Cloudflare; Anda bisa mengganti penyedia atau mematikannya. Saran penelusuran juga bisa dimatikan. Penelusuran trending meminta daftar penelusuran populer di negara Anda ke situs kami sendiri, ctbrowser.com; yang dikirim hanya kode negara, dan fitur ini juga bisa dimatikan.

Yang tetap di ponsel Anda
Histori, bookmark, tab yang terbuka, daftar bacaan, daftar unduhan, setelan per situs, setelan app, jumlah request yang diblokir per hari, daftar filter, gambar mini halaman dan halaman yang Anda simpan untuk dibaca offline hanya tersimpan di dalam app di ponsel Anda, bersama cookie dan data situs yang disimpan situs di Android System WebView. App juga menyimpan log galat kecil tanpa alamat web lengkap. Semua ini tidak dikirim ke kami, dan app tidak ikut backup Android, jadi tidak tersalin ke backup cloud.

Untuk menghapusnya, buka Setelan > Privasi > Hapus data penjelajahan, atau uninstal app, yang menghapus semuanya.

Yang dikirim app, dan ke mana
Seperti browser lain, CTBrowser terhubung ke layanan lain untuk bekerja. Ini daftar lengkapnya:

1. Situs yang Anda buka. Halaman dimuat lewat Android System WebView. Setiap situs menerima apa yang dikirim browser mana pun: alamat IP Anda, identitas browser, cookie yang pernah dipasang situs itu, dan apa pun yang Anda ketik di situs itu. Android System WebView juga menambahkan header berisi nama paket app ke request ini; app tidak bisa menghapusnya. Kebijakan privasi tiap situs berlaku.

2. Mesin pencari Anda. Kata yang Anda cari dikirim ke mesin pencari pilihan Anda (DuckDuckGo bila tidak diganti). Saat Anda mengetik di address bar, setelah dua karakter, teksnya dikirim ke mesin pencari itu untuk mendapatkan saran. Saran penelusuran bisa dimatikan di Setelan, dan tidak pernah diambil di tab samaran.

3. Penerbit daftar filter. Untuk memblokir iklan, app mengunduh daftar filter dari penerbitnya (setiap daftar dan alamatnya terlihat di Setelan > Blokir iklan > Daftar filter). Ini terjadi saat app pertama kali dibuka, lalu setiap 1 sampai 14 hari sesuai permintaan tiap daftar. Server itu melihat alamat IP Anda serta nama dan versi app, tidak lebih.

4. Ikon situs. App mengambil ikon situs dari situs itu sendiri, tanpa cookie.

5. DNS aman. Fitur ini aktif secara default dengan Cloudflare. Nama situs yang Anda buka dikirim terenkripsi ke penyedia DNS pilihan Anda (Cloudflare, Quad9, AdGuard atau Google), menggantikan DNS jaringan Anda. Anda bisa mengganti penyedia atau mematikan DNS aman di Setelan. Kebijakan privasi penyedia itu berlaku.

6. Cari gambar, bila Anda memakainya. Saat Anda memilih mencari gambar dengan Google Lens atau Bing, alamat web gambar itu dikirim ke mesin pencari tersebut.

7. Pencarian suara, bila Anda memakainya. Layanan pengenal suara di ponsel Anda mengubah suara menjadi teks, di bawah kebijakan layanan itu sendiri. CTBrowser hanya menerima teksnya.

8. Unduhan. File yang Anda pilih untuk diunduh diambil oleh pengelola unduhan Android dari situs yang menyediakannya.

9. Penelusuran trending. Saat Anda membuka address bar yang kosong, app bisa meminta ke ctbrowser.com, paling sering sekali per tiga jam, daftar penelusuran populer di negara Anda, yang diambil situs kami dari Google Trends. Yang dikirim hanya kode negara dua huruf (dari jaringan seluler, SIM atau region ponsel; tanpa itu, situs kami memakai negara dari alamat IP Anda). Tidak ada cookie, ID, maupun yang Anda ketik yang ikut terkirim. Permintaan ini melewati Cloudflare, yang menjalankan ctbrowser.com; kami tidak menyimpan lognya. Ini tidak pernah terjadi di tab samaran, dan bisa dimatikan di Setelan > Penelusuran > Penelusuran trending.

9. Isi otomatis. Saat Anda mengisi formulir login, layanan isi otomatis yang Anda pilih di setelan Android (misalnya Pengelola Sandi Google) dapat mengisi dan menyimpan sandi, di bawah kebijakannya sendiri. CTBrowser tidak menyimpan sandi.

Google Play
Bila Anda memasang CTBrowser dari Google Play dan ponsel Anda diatur untuk membagikan data penggunaan dan diagnostik, Google dapat mengumpulkan laporan crash dan macet lalu menampilkannya kepada kami sebagai jumlah anonim (Android vitals). Ini dilakukan Google di bawah kebijakan privasinya, bukan oleh app.

Izin
Kamera, mikrofon dan lokasi hanya diminta saat sebuah situs ingin memakainya dan Anda mengizinkan situs itu. Datanya mengalir dari Android System WebView langsung ke situs itu; app tidak menyimpan atau mengirimnya. Sidik jari, wajah dan kunci layar untuk tab samaran diperiksa oleh Android; app tidak pernah menerimanya. Izin notifikasi dipakai untuk menampilkan progres unduhan.

Bagikan diagnostik
Di Setelan > Tentang, Bagikan diagnostik menampilkan laporannya lebih dulu: versi app, Android dan WebView, model ponsel, jenis prosesor, memori, bahasa, setelan yang mengubah cara halaman dimuat, status tiap daftar filter, dan baris terakhir log galat. Laporan ini tidak memuat histori, bookmark, atau alamat web lengkap. Laporan hanya dikirim bila Anda mengetuk Bagikan, ke app atau orang yang Anda pilih.

Anak-anak
CTBrowser tidak ditujukan untuk anak di bawah 13 tahun.

Perubahan
Bila kebijakan ini berubah, versi barunya dipasang di halaman ini dengan tanggal baru.

Kontak
Billion Group, support@billiongroup.net
```
