# Changelog

Notable changes per release. Dates are UTC. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [Unreleased]

### Android, iOS and desktop

- Data saver: images, videos that start or load ahead by themselves, and filter list updates nobody
  asked for wait, always or only on mobile data. A tap plays a video as before. A held image is a box
  in its shape with its description, and a tap loads that one. "Show everything on this site" in the
  menu lets one site through, for good or until Undo.
- Ad blocking also says how many images and videos the data saver held back this week.
- Report a broken site in the menu: the diagnostics with the site on top, to share with whom you
  like. The whole address is in it only if you turn that on, and nothing is sent by itself.
- Full-page screenshot in the menu: the whole page as one picture in Downloads.
- Profiles: up to five, each with its own sign-ins, tabs, history, bookmarks and site settings.
- One new look for every question, choice and form.
- The search engines are shown by their own marks in the first run and in Settings.
- A link that is copied or shared leaves its tracking behind: `utm_…`, `fbclid`, `gclid` and the
  like are taken out, the rest of the address stays as it was.
- A search engine of your own: Settings › Search engine › Custom address takes any address with `%s`
  where the search words go.
- Backup and restore in Settings: bookmarks, reading list, settings, filters, scripts and site
  settings in one file, locked with a password. A restore adds to what is there.
- The address bar has squarer corners and a thinner ring while typing.
- Fixed, on iOS before 27: with the data saver on, a tap on a video that the page keeps hidden
  until it has loaded ("Loading…") now shows and plays it.
- Fixed: importing bookmarks stopped at a page that was on the reading list. The page becomes a
  bookmark now and the rest of the file follows.
- Smaller apps: the same features, texts and pictures, stored once or packed better.

### Android

- The address keys above the keyboard follow the country the phone is in: `.co.id` and `.id` in
  Indonesia, `.com.my` and `.my` in Malaysia, `.de` in Germany, and so on for every country.
- Fixed: closing the last incognito tab left the cache of its pages on the device. It is emptied at
  once now, and what an earlier version left goes at the first start.
- Fixed: clearing cookies and site data, by hand or on exit, left what the background workers of
  sites had stored, and the sign-ins to sites that ask with a browser dialog.
- Fixed: Settings did not offer to make CTBrowser the default browser on Android 11 and later.
- Fixed: a blocked request fails now, as in other blockers. It was answered with an empty page, so
  sites and ad-block tests took it for loaded and reported ads as not blocked.
- Fixed: with Secure DNS on, a site that does not exist showed as one without a secure connection. It
  says that the site can't be found now.
- Fixed: a tracker or picture with a bad certificate put "Your connection is not private" over the
  whole page. Only that request fails now; the warning is for the page's own certificate.
- Fixed: the number of blocked requests stood still once a page had loaded. It goes on counting.
- Fixed: the empty script that takes the place of an ad script failed on pages that ask for it with
  `crossorigin`, as Google's own ad snippet does, and such a page took that for an ad blocker.

### iOS

- Fixed: a very short sheet could go back and forth between two heights for good, and the app hung.
- Fixed: with Secure DNS on, a site that does not exist showed as one without a secure connection,
  and a site whose server is down as a failure of Secure DNS. Each says what is wrong now.

### Desktop (macOS, Windows, Linux)

- First desktop release in preparation, for the Mac App Store, Microsoft Store and Snap Store.
- Tabs: Undo close tab, tab groups, Search your tabs, multi-select, Close all, and a limit on tabs
  kept in memory.
- Settings: Appearance (theme, language), homepage and Home button, toolbar buttons, pinch zoom,
  large files wait for Wi-Fi, reading list, first-run page.
- macOS: Dock menu, incognito lock with Touch ID or the login password, voice search.
- Share diagnostics from About.
- macOS: Mac App Store packaging, one universal app (Apple silicon and Intel) in the App Sandbox,
  with the permission texts in 13 languages; a `desktop-v<version>` tag builds, signs, uploads and
  sends it to review.
- macOS: pages over `http://` load again in the bundled app (App Transport Security), and offline
  copies open inside the App Sandbox.
- Windows and Linux: one CTBrowser at a time. Opening it again, or a link with CTBrowser as the
  default browser, opens a tab in the window you have instead of a second copy on the same profile.
- Windows: Microsoft Store packaging (MSIX, x64, Windows 10 2004 and later); CTBrowser can be chosen
  for web links in Default apps. Store listing in 13 languages.
- Linux: Snap Store packaging (core24, strict confinement, amd64 and arm64); camera and microphone
  are plugs to connect in the Software app.
- Fixed, on Windows: a blocked request fails now, as in other blockers. It was answered, so sites
  and ad-block tests took it for loaded and reported ads as not blocked.
- Fixed: with Secure DNS on, a site that does not exist showed as one without a secure connection.
  It says that the site can't be found now, and without a network that you are offline.
- Fixed, on Windows: some ad and tracking scripts, Google's among them, still loaded. Filter lists
  replace these with an empty script so that sites keep working, and the page gets that script now.
- Fixed, on Linux: opening CTBrowser again while it runs could end that second start with a crash,
  after it had handed its link over.
- Fixed: changing the profile while a window was closing could close the app, or leave the profile's
  tabs behind.

## [1.0.0] - 2026-12-14

### Android

- First release on Google Play.
