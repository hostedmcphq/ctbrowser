# Data saver

Status: approved by the owner on 19 December 2026 ("ok tambah fitur hemat data"), built the same day
for Android, iOS and the desktop ("ios dan desktop jg"). Asked for by a Reddit user whose internet
is metered.

## What the person gets

Settings › Data saver: **Off** (default), **On mobile data**, **Always**. The desktop has it in
Settings › Tabs and browsing and calls the middle one "On metered networks" (a phone's hotspot, Low
Data Mode, a metered Wi-Fi).

While it holds things back:

1. Images from the network do not load. A site set to Images › Allow is let through, its videos too:
   the menu's "Show everything on this site" sets that (2026-12-31-show-everything-design.md).
   Each held image shows as a box in its shape, and a tap loads that one
   (2026-12-31-image-boxes-design.md). `data:` images stay. Site settings › Images says
   "Held back by Data saver", because "Always" would look broken there.
2. Videos do not start by themselves, muted ones included, and do not load ahead. A tap plays them
   as always.
3. Filter lists do not update in the background or at app start. "Update now" still does: the
   person asked for it. A list that was never fetched is fetched in any case: without it nothing
   would be blocked, and ads cost more than the list.
4. The simplified view follows the page it came from: no images where they are held. Its videos and
   sounds never start or load ahead by themselves, data saver or not, and always have controls,
   because the page's own player script does not run there.

It never compresses pages through a server: pages go from the site to the device and nowhere else.

## How

- **Core, setting:** `data_saver: "off" | "mobile" | "always"`, validated and repaired like
  `images`. Old settings JSON has no such field and reads as `off`. No migration.
- **Core, images:** `SiteService::effective` for `Images`, after the site's own choice: `images =
  never` or `data_saver = always` blocks; else `images = wifi` or `data_saver = mobile` stays
  `Default`, which every platform already settles from the network.
- **Core, one rule for the rest:** `Settings::saves_data(metered)`, over the bridge
  `settings.savesData {metered, url?}`. The platform only says whether the network costs money. With
  a page's address it is false when its site is let through.
- **Core, lists:** `filters.planUpdate {force, metered?}`. While the saver holds, a run that nobody
  asked for plans only the lists that were never fetched.
- **Core, videos:** one script, `rust/src/app/video.js`, over the bridge `settings.videoScript`. It
  names the sites let through and does nothing on their pages, so it changes only with them.
  `rust/build.rs` takes its comments out, so the apps carry 19.7 KB of it (6.8 KB compressed). Every
  frame gets it before the page's own scripts, from the next page on:
  Android `addDocumentStartJavaScript`, iOS and macOS `WKUserScript`, Linux and Windows with their
  other page scripts. The engines' own autoplay setting is not enough: muted videos start whatever
  it says, and it does not stop loading ahead.
- **A change** of the setting or of the network reaches images as the images setting does: at once
  on Android, at the next load elsewhere. Videos follow from the next page on. On Windows a script
  stays with the tab, not with the page, so the saver's has a place of its own there: it is changed
  when the setting or the network does, and looked at again at each navigation.
- **Desktop:** the command `data_saver_holds` tells Site settings whether the saver holds now.

## How videos wait

The script runs in the page's world. All it ever tells the app is the address of a held image that
was tapped, and how many things more it held (2026-12-31-site-report-and-week-design.md). The sites
let through are the one thing in it that a page must not learn: no function a page could have changed
ever gets them.

- An element that the page adds, or gives an address, loses `autoplay` and gets `preload="none"`.
  The page's own values come back later, exactly. What the page has already (a `blob:` or `data:`
  address, such as a file the person picked) costs nothing and keeps its `preload`.
- A video that should have started by itself, or a silent loop that a script starts, gets the
  browser's controls if it has none, so that there is something to tap. Not inside a link or a
  button, and only until it plays.
- A sound that a script makes with `new Audio(address)` would load ahead at once, before it is on
  the page. It waits in the same way and comes with the first tap on the page, because games want
  their sounds before they let anyone play.
- `play()` that nobody asked for fails with `NotAllowedError`, as in a browser that forbids
  autoplay. Players know that answer and show their play button. The answer takes 50 ms: some
  players try again at once, without end.
- `load()` with an http address waits, because engines fetch on it in spite of `preload="none"`.
- **Players that feed themselves** (Media Source: YouTube, Reddit, HLS and DASH players) fetch once
  their source opens. They do not hear that it opened until the person asks for the video.
- **WebKit** starts to load a video at the end of a piece of the page before any script can hear of
  it. Such an element starts over without loading ahead, at most three times per address.
- A call's stream (`MediaStream`) never waits.

**What a person asks for.** From then on the element is the page's again: first its late `load()`,
then its `preload` and `autoplay`. One that is on no page and that only its own handlers know stays
alive until it has its data, at most five minutes: WebKit forgot such a one halfway.

- **A tap on the video itself,** or on what lies over it, gives that video back. One that should have
  started by itself starts 0.4 seconds after a click (0.5 after a finger), unless the page did
  something with the tap: many pages wait that long for a second one. A tap is for one video: one that
  is in sight, and of those the one on top. What a box around it cuts off, such as the next slide of a
  carousel, is not in sight.
- **A tap on a link or a button** is theirs. A button that changes the sound of the video under it
  starts that video all the same. A button next to a video may wait for its data, so that comes back,
  if it is the only video within about a screen; a button that is switched off brings back all of them.
- **A tap on an empty place:** a page may hide a video until it has data ("Loading"), so the nearest
  hidden one within about a screen comes back, but not one with sound, which would come from nowhere. A
  loading screen that covers the window and has nothing to tap on it brings back the first video of the
  page, and the others with a second tap. Of the videos that are on no page (painted on a canvas,
  measured, or put in once they can play) all that only tell their size come back, and of the others
  one with each tap.
- What the page wants to play as the finger or the mouse button comes down starts when that turns out
  to be a tap.
- For 5 seconds after a tap, a click or a key, every video the page starts or loads counts as asked
  for. For a sound, any earlier tap on the page is enough, or any key as the page answers it.
- The player's own button and a media key count too.
- **Keys:** letters and Enter outside a field, and Enter in one. Space scrolls and plays: it counts for
  what the page does with it at once, and for nothing after that.
- **Not a tap:** a finger that moves more than 20 px or that only stops a scroll; a mouse that marks
  text or pulls a scroll bar; a key that scrolls, writes or goes with Ctrl, Alt or Command. Otherwise a
  feed would start whatever comes into view.
- Scripts that the app itself runs in a page do not count either (measured on macOS).
- **Frames** of other sites hear of no tap outside them, so the script in a page tells the script in
  its frames, with one of three fixed texts. A frame that opens within those 5 seconds (a picture
  that a player takes the place of) asks its page, and then starts what would start by itself. Only
  the page around it is believed, and a page never hears of the taps inside its frames.

## Limits

- What a page's script or worker fetches by itself is not held. TikTok loads a whole film that way
  on every platform, Twitch's desktop site its streams, and YouTube's desktop site its first 2.5 MB.
  Making such requests wait could leave a player stuck for good.
- Within seconds after any tap the page may load and start videos, as in every browser.
- A player that arrives more than 5 seconds after the tap that opened it, on a slow network, needs a
  second tap.
- On Android a touch that stops the scrolling of a part of a page still counts as a tap.
- On Android the browser's play button takes its touch without telling the page. If it belongs to an
  invisible video on top of the one in sight, some of that video loads before it is stopped.
- A slider that copies its slides copies the browser's controls with them: the copy plays by its play
  button and keeps the controls.
- Videos that a script writes as HTML and never puts on the page load in full.
- The three texts for frames are no secret. A frame made for this browser could learn from them that
  the page around it was tapped, and start its video then.
- On iOS and the desktop, held images come when the page loads again or when they are tapped. Android
  shows them at once.
- A site can see that its videos wait, as it can in a browser that forbids autoplay.

## Not in this version

A counter of saved data (the size of what was not loaded is unknown), a notice on each page,
lower-quality images and text-only pages.

`navigator.connection.saveData` and the `Save-Data` header, which would tell visitors apart: the
first changed nothing on the 16 pages below (36.5 MB without it, 37.1 MB with it, in Chromium with
the saver on). The header was not measured.

## Measured

Real pages, 19 December 2026. Ad blocking on in both numbers, a fresh store for each visit, about 15
seconds with scrolling to the same place and no tap. MB, off → on.

| Page | Android | iOS | macOS |
|---|---|---|---|
| reddit.com (a subreddit of videos) | 68.4 → 2.1 | 72.4 → 2.6 | 44.7 → 2.8 |
| 9gag.com | 18.1 → 1.1 | 21.3 → 1.8 | 29.0 → 1.1 |
| cnn.com | 21.1 → 6.2 | 21.5 → 6.0 | 15.7 → 6.2 |
| kompas.com | 8.4 → 1.5 | 8.3 → 1.5 | 15.9 → 2.0 |
| theverge.com | 4.0 → 2.9 | 6.5 → 5.2 | 33.6 → 5.5 |
| twitch.tv | 6.4 → 1.8 | 10.3 → 1.6 | 8.6 → 8.6 |
| vidio.com | 5.7 → 2.1 | 5.4 → 2.0 | 7.2 → 1.8 |
| detik.com | 3.7 → 1.3 | 3.0 → 1.2 | 4.0 → 1.5 |
| bbc.com | 5.1 → 1.8 | 3.8 → 2.0 | 3.3 → 2.0 |
| youtube.com (a video) | 5.5 → 3.1 | 4.9 → 2.9 | 11.9 → 9.7 |
| tiktok.com | 3.6 → 4.5 | 5.1 → 3.3 | 26.7 → 31.4 |
| x.com (a profile) | 4.8 → 3.0 | 4.4 → 2.8 | 3.5 → 3.1 |
| dailymotion.com | 2.5 → 1.9 | 3.1 → 1.8 | 3.8 → 1.7 |
| tokopedia.com | 2.8 → 2.1 | 3.8 → 2.1 | 4.5 → 3.8 |
| instagram.com (a profile) | 2.6 → 2.5 | 2.5 → 2.4 | 4.4 → 3.6 |
| wikipedia.org (an article) | 0.9 → 0.7 | 0.9 → 0.7 | 1.1 → 0.7 |
| **All 16** | **163.6 → 38.8 (−76%)** | **177.1 → 39.7 (−78%)** | **217.9 → 85.4 (−61%)** |
| All but Reddit | −62% | −65% | −52% |
| The middle page | −53% | −47% | −48% |

- **Android:** the app itself on a Redmi Note 17 Pro over Wi-Fi, one visit each, every mode in a
  process of its own. The bytes are those of the app's uid less those of its own Secure DNS proxy on
  the loopback interface, which the system counts a second time; the Wi-Fi interface agrees within
  3%. With the saver on, no page showed an image from the network and no video ran.
- **iOS** (simulator) and **macOS:** the app's web views through a proxy that counts the bytes (TLS
  included), the mean of two rounds.
- Sites of script and text (Instagram, Wikipedia) save little, and TikTok nothing: see Limits.
- The rules for taps in the video script were rewritten after these visits. That changes nothing
  here, where nobody taps: on 20 December the 16 pages together took 37.2 MB in Chromium with the
  script of these visits and 37.4 MB with the final one.

Sizes, without a new dependency, model or asset: the Android download is 3,066,256 B (+10,012 B, +0.3%),
the iOS app in a zip 2,669,203 B (+11,426 B, +0.4%), the macOS DMG 3,129,501 B (+8,616 B, +0.3%). The
fixes made along the way are in these numbers.

## Tests

- **Core** (`rust/tests/data_saver.rs`, `filters.rs`, `dispatch.rs`): the table of `images` ×
  `data_saver` × the site's choice; `saves_data` for the six cases; an unknown value is refused and
  repaired; old JSON reads as `off`; lists never fetched are planned while the saver holds.
- **Every platform, on pages of its own** (Android `DataSaverTest`, iOS `DataSaverTests`, desktop e2e
  `datasaver`): an image and videos of every kind are held, the image shows with the site on Allow,
  the video plays after a tap; a player that feeds itself waits; a page that arrives in pieces waits
  (WebKit); the simplified view holds images too; a list update nobody asked for fetches nothing,
  "Update now" does.
- **Real fingers and clicks**, because a tap made by a script proves nothing about the rules above:
  - Android `HeldVideoTest`: a video with the browser's controls, with the page's own, under a cover,
    behind a button and in a frame of another site; one hidden until it has data, a button that waits
    for its video, videos on top of each other, the next slide of a carousel, a page that plays at the
    first touch; a sound; a link that keeps its tap; a swipe that starts nothing. Its web view has a
    window of its own, so it runs while the phone is locked.
  - Desktop e2e `savertaps`: the same without the swipe, with mouse events of the system, and a video
    on no page that only its own handler knows. Now and then WebKit does not draw the first picture of
    a video that starts late in a hidden window, with the saver or without it (2 to 5 of 40, measured
    with the saver off), so each page gets three tries; what nobody asked for fails the test in any.
  - iOS `DataSaverUITests`: nine such pages, with touches of the system.
- While it was written, the video script ran against small pages in Chromium with mouse and touch, in
  WebKit on the Mac and on iOS with real touches. On 20 December
  all passed with the final script: 121 with a mouse, 102 and 103 with two kinds of touch, 120 in
  WebKit on the Mac, 85 on iOS. Those pages are not in the repository.
