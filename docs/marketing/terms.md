# Ketentuan layanan · CTBrowser

Versi 1.2 · 7 Desember 2026 · nama baru CTBrowser dan alamat `https://ctbrowser.com/terms` (docs/decisions/2026-12-07-rebrand-ctbrowser.md §6); live di ctbrowser.com sejak 7 Desember 2026 (pemilik: "buatkan dan publish"; docs/decisions/2026-12-07-situs-ctbrowser.md). Versi 1.1 dengan nama lama tetap live di proyek Pages sebelumnya sampai pemilik menutupnya (docs/decisions/2026-12-06-kebijakan-privasi-pages.md); tiga pilihan di bawah masih menunggu ahli hukum Billion Group

Teks untuk `/terms` (en) dan `/id/terms` (id) di `https://ctbrowser.com`, proyek Cloudflare Pages `ctbrowser` (docs/decisions/2026-12-07-rebrand-ctbrowser.md §6). Link-nya diisi di Play Console saat konfirmasi trader status per app (opsional di sana, tampil di halaman store bila diisi). Bahasa sumber English. Setiap kalimat harus cocok dengan app dan dengan `privacy-policy.md`; bila berubah, tanggal berlakunya diganti lalu halaman dibuat ulang dan dideploy.

Dasar tiap bagian:

| Bagian | Dasar |
|---|---|
| Gratis, tanpa akun, tanpa pembayaran, tanpa iklan | 00 §1, 07 §6 |
| Kode app bukan open source; komponen open source di Settings > About > Open source licences | tidak ada `LICENSE` di repo; `licenses.json`, `open_source_licences` |
| Daftar filter dari pihak ketiga, bisa merusak situs, sakelar per situs | 09 §3.2, 01 ADR (list gangguan), `block_ads_on_this_site` |
| Mesin pencari, Secure DNS, Lens/Bing, isi otomatis: layanan pihak ketiga | `privacy-policy.md` bagian "What the app sends" |
| Tidak ditujukan untuk anak di bawah 13 | `privacy-policy.md`, 07 §6.1 (target audience 13+) |

Pilihan yang belum diputuskan ahli hukum, ditulis sebagai usulan:

| Pilihan | Usulan di teks | Catatan |
|---|---|---|
| Hukum yang berlaku | Republik Indonesia, tanpa mengurangi perlindungan konsumen di negara pengguna | Bila pengguna di EU, aturan konsumen setempat tetap berlaku |
| Nama badan hukum | "Billion Group" | Nama resmi perusahaan (mis. PT …) diisi ahli hukum |
| Versi bahasa yang menang | Tidak disebut | UU 24/2009 mewajibkan bahasa Indonesia untuk perjanjian dengan pihak Indonesia; ahli hukum yang memutuskan |

## English

```
Terms of Service

CTBrowser, by Billion Group
Effective 7 December 2026

These terms are an agreement between you and Billion Group ("we") about your use of the CTBrowser app. By installing or using the app, you agree to them. If you do not agree, do not use the app.

The app
CTBrowser is a free web browser for Android with a built-in ad and tracker blocker. It has no accounts, no ads and no payments. We may change, add or remove features through app updates, and we may stop offering the app.

Your licence to use it
We give you a personal, non-exclusive, non-transferable licence to install and use the app on devices you own or control. The app's code belongs to Billion Group and is not open source. You may not sell, rent or redistribute the app, or remove our notices from it. The app also contains open source software, listed in Settings > About > Open source licences; each of those components is yours to use under its own licence.

Websites and their content
Websites you open in the app are run by others. We do not control them and are not responsible for their content, products or services, or for what they do with your data. Your use of each website is governed by that website's own terms.

Ad blocking and filter lists
The app blocks ads and trackers with filter lists published by third parties. A list can block something you wanted to see or break part of a website. You can turn blocking off for a site with the shield in the address bar, and change the blocking level or the lists in Settings > Ad blocking. We do not guarantee that every ad or tracker is blocked. You are responsible for how you use the blocker, including on websites whose terms ask you not to block their ads.

Services from other companies
Some features use services from other companies: your search engine for searches and suggestions, the DNS provider you choose for Secure DNS, Google Lens or Bing for image search, your phone's speech recognition for voice search, and the autofill service you chose in Android settings. Those services are provided under their own terms and privacy policies.

Privacy
How the app handles your data is described in our privacy policy at https://ctbrowser.com/privacy.

Using the app lawfully
Use the app only in ways that are legal where you are. Do not use it to break the law, to harm others, or to break into systems or data you are not allowed to access.

Children
CTBrowser is not directed at children under 13. If you are under the age of majority where you live, use the app with permission from a parent or guardian.

No warranty
The app is provided "as is" and "as available". To the extent the law allows, we give no warranties, express or implied, including that the app will be error-free, uninterrupted, or fit for a particular purpose.

Limits on our liability
To the extent the law allows, Billion Group is not liable for indirect, incidental, special or consequential damages, or for loss of data, profits or revenue, arising from your use of the app or of websites and services you reach through it. Because the app is free, our total liability for any claim about the app is limited to the greater of the amount you paid us for it, which is zero, and the minimum the law where you live requires. Nothing in these terms limits liability that cannot be limited by law, or takes away rights you have as a consumer under the law where you live.

Ending these terms
You can stop using the app at any time by uninstalling it. Your licence ends if you break these terms.

Changes
If we change these terms, the new version will be posted on this page with a new date. If a change is significant, we will also say so in the app or on its store page before it takes effect. If you keep using the app after a change takes effect, you accept the new terms.

Law
These terms are governed by the laws of the Republic of Indonesia, without taking away the protection of mandatory consumer laws where you live.

Contact
Billion Group, support@billiongroup.net
```

## Bahasa Indonesia

```
Ketentuan layanan

CTBrowser, oleh Billion Group
Berlaku 7 Desember 2026

Ketentuan ini adalah perjanjian antara Anda dan Billion Group ("kami") tentang penggunaan app CTBrowser. Dengan memasang atau menggunakan app, Anda menyetujuinya. Bila Anda tidak setuju, jangan gunakan app ini.

App ini
CTBrowser adalah browser web gratis untuk Android dengan pemblokir iklan dan pelacak bawaan. App ini tidak punya akun, iklan, maupun pembayaran. Kami dapat mengubah, menambah, atau menghapus fitur lewat pembaruan app, dan kami dapat berhenti menyediakan app ini.

Lisensi Anda untuk menggunakannya
Kami memberi Anda lisensi pribadi, tidak eksklusif, dan tidak dapat dialihkan untuk memasang dan menggunakan app di perangkat yang Anda miliki atau kendalikan. Kode app milik Billion Group dan bukan sumber terbuka. Anda tidak boleh menjual, menyewakan, atau mendistribusikan ulang app ini, atau menghapus pemberitahuan kami darinya. App ini juga berisi perangkat lunak sumber terbuka, yang tercantum di Setelan > Tentang > Lisensi sumber terbuka; tiap komponen itu boleh Anda gunakan menurut lisensinya sendiri.

Situs web dan isinya
Situs yang Anda buka di app dijalankan pihak lain. Kami tidak mengendalikannya dan tidak bertanggung jawab atas isi, produk, atau layanannya, maupun atas apa yang dilakukannya dengan data Anda. Penggunaan setiap situs diatur oleh ketentuan situs itu sendiri.

Pemblokiran iklan dan daftar filter
App memblokir iklan dan pelacak dengan daftar filter yang diterbitkan pihak ketiga. Sebuah daftar bisa memblokir sesuatu yang ingin Anda lihat atau merusak sebagian situs. Anda bisa mematikan pemblokiran untuk satu situs lewat perisai di address bar, dan mengganti tingkat pemblokiran atau daftarnya di Setelan > Blokir iklan. Kami tidak menjamin setiap iklan atau pelacak terblokir. Anda bertanggung jawab atas cara Anda memakai pemblokir, termasuk di situs yang ketentuannya meminta iklannya tidak diblokir.

Layanan dari perusahaan lain
Beberapa fitur memakai layanan perusahaan lain: mesin pencari Anda untuk penelusuran dan saran, penyedia DNS pilihan Anda untuk DNS aman, Google Lens atau Bing untuk cari gambar, pengenal suara di ponsel Anda untuk pencarian suara, dan layanan isi otomatis yang Anda pilih di setelan Android. Layanan itu diberikan menurut ketentuan dan kebijakan privasinya sendiri.

Privasi
Cara app menangani data Anda dijelaskan di kebijakan privasi kami di https://ctbrowser.com/id/privacy.

Menggunakan app sesuai hukum
Gunakan app hanya dengan cara yang sah di tempat Anda berada. Jangan memakainya untuk melanggar hukum, merugikan orang lain, atau masuk ke sistem atau data yang tidak boleh Anda akses.

Anak-anak
CTBrowser tidak ditujukan untuk anak di bawah 13 tahun. Bila Anda belum dewasa menurut hukum di tempat Anda, gunakan app dengan izin orang tua atau wali.

Tanpa jaminan
App diberikan "sebagaimana adanya" dan "sebagaimana tersedia". Sejauh diizinkan hukum, kami tidak memberi jaminan apa pun, tersurat maupun tersirat, termasuk bahwa app bebas galat, tidak terputus, atau cocok untuk keperluan tertentu.

Batas tanggung jawab kami
Sejauh diizinkan hukum, Billion Group tidak bertanggung jawab atas kerugian tidak langsung, insidental, khusus, atau konsekuensial, maupun atas hilangnya data, laba, atau pendapatan, yang timbul dari penggunaan app atau situs dan layanan yang Anda capai lewat app. Karena app ini gratis, tanggung jawab kami secara keseluruhan atas klaim apa pun tentang app dibatasi pada jumlah yang lebih besar antara yang Anda bayarkan kepada kami untuk app ini, yaitu nol, dan batas minimum yang diwajibkan hukum di tempat Anda. Tidak ada bagian ketentuan ini yang membatasi tanggung jawab yang menurut hukum tidak boleh dibatasi, atau menghapus hak Anda sebagai konsumen menurut hukum di tempat Anda.

Berakhirnya ketentuan ini
Anda bisa berhenti menggunakan app kapan saja dengan menguninstalnya. Lisensi Anda berakhir bila Anda melanggar ketentuan ini.

Perubahan
Bila kami mengubah ketentuan ini, versi barunya dipasang di halaman ini dengan tanggal baru. Bila perubahannya penting, kami juga memberitahukannya di app atau di halaman store-nya sebelum berlaku. Bila Anda tetap menggunakan app setelah perubahan berlaku, Anda menerima ketentuan yang baru.

Hukum
Ketentuan ini diatur oleh hukum Republik Indonesia, tanpa mengurangi perlindungan hukum konsumen yang wajib berlaku di tempat Anda.

Kontak
Billion Group, support@billiongroup.net
```
