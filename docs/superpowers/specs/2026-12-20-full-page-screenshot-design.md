# Full-page screenshot

Status: approved by the owner on 20 December 2026 ("tangkapan layar dulu"), from the outline in chat.

## Why

People keep receipts, chats, recipes and articles as one picture they can send anywhere. The phone's own
screenshot holds one screen, and Print gives a PDF in the page's print layout, not what was on the screen.

## Goal

Menu › **Full-page screenshot** saves the whole page of the active tab as one JPEG in Downloads, as it
looks on the screen, on Android, iOS, macOS, Windows and Linux.

Not in this version: choosing a part of the page, drawing on the picture, pictures of a simplified view
or of the browser's own screens.

## Constraints

- No new dependency, model or asset beyond one icon already in the set; the size delta is reported.
- No private Apple API. Nothing leaves the device.
- 13 languages, strings from `apps/android/app/src/main/res/values*/strings.xml` as always.

## Behaviour

1. The row sits after **Download page** and before **Print**. It is off where those are off: on the new
   tab page, on the browser's own pages and while the page loads.
2. It is off in incognito tabs, on every platform: Android already blocks pictures of them.
3. The page is scrolled once from top to bottom, so that what loads on scrolling is there, and goes back
   to where it was. This pass ends after 5 seconds, and images still on their way then get 1.5 seconds
   more: a feed without an end gives what it had loaded by then.
4. The picture is made and saved. A notice says "Downloaded x" with **Open**, as for every download;
   sharing is in the viewer it opens and in Downloads.
5. The file is named after the page's title, or its domain, and ends in `.jpg`.
6. A page too long for one picture gets a smaller one, down to half as sharp as the screen. One longer
   than that is cut, and the notice says that its end is missing.
7. If it fails (the page was closed, left or crashed, no space), the notice is "x could not be saved".
   Nothing half-written stays.
8. While it works, a notice says "Taking a full-page screenshot…" with **Cancel**; on Android Back
   cancels too. The page stands still meanwhile and takes no touches.

A fixed header or a cookie bar shows once, not on every screenful. With the data saver on, held images
stay empty: the scroll pass asks for nothing the page could not ask for itself.

## Approaches

| | What it gives | Why or why not |
|---|---|---|
| **The engine's own whole-page picture, and stitching only on Android** | The page as it is, a fixed header once | Picked |
| Stitching screenfuls on every platform | One way to do it everywhere | Seams, repeated headers and slow, where three engines do better by themselves |
| Saving a PDF everywhere | Sharp at any size | A long PDF page opens badly in chats and galleries; Print does this already |

Per engine:

- **WebKit (iOS, macOS):** `createPDF` without a rectangle gives one page as tall as the document, with
  the screen's styles; it is then drawn into a bitmap. Tried on 20 December on a page of 5,058 px: 34 ms,
  a fixed header once, a sticky bar, canvas and WebGL in place. `takeSnapshot` with a rectangle of the
  whole document stays blank below the window, so it is no use here.
- **WebView2:** `Page.captureScreenshot` of the DevTools protocol with `captureBeyondViewport`, the same
  call path as **Download page**.
- **WebKitGTK:** `snapshot` with `SnapshotRegion::FullDocument`.
- **Android WebView** has none. `enableSlowWholeDocumentDraw` would make drawing slower for every page of
  the run, so the page is scrolled a screenful at a time and each is drawn into its place in one bitmap.
  On Android 10 and later the phone's GPU draws it (`HardwareRenderer` into an `ImageReader`), which gives
  exactly what the screen shows, videos and WebGL included, in about 9 ms a screenful. Before Android 10
  it is `WebView.draw` on a bitmap. From the second screenful on, what is `fixed` at the top is hidden,
  what is `fixed` at the bottom shows on the last screenful only, and what is `sticky` stays at its own
  place in the page; all of it comes back afterwards. A page whose content moves meanwhile is taken
  again, at most twice.

## Limits

- Size: 40 million pixels on phones and 80 million on desktops, on Android no more than a third of the
  free memory. The longest side is 65,000 px (JPEG ends at 65,535), 32,767 px in WebKitGTK (cairo) and
  16,000 px in WebView2. The rule is one function in the core, `capture.plan`.
- A page that scrolls inside a box of its own gives only what is on the screen.
- JPEG at quality 90. A long page as PNG is several times as large.
- Android 7 to 9: a running video and WebGL content stay empty, and some layers come out slightly wrong,
  because `WebView.draw` draws without the GPU there.

## Left to the builder

- The scroll pass is one script in the core, `rust/src/app/capture.js`, used by all platforms.
- Order of work: core script and its tests, Android, iOS, macOS, then Windows and Linux (type-checked
  here; the owner tests them later).

## Tests

- **Core:** the script is embedded without comments, like the video script.
- **Each platform, on a page of its own:** a fixed header, a sticky bar, an image that loads on
  scrolling, a colour band near the end. The picture has the page's height, the header's colour once, the
  image and the band at their places; the page is back at its scroll position and unchanged.
- The row is off in incognito and on the new tab page; a page closed halfway gives the failure notice and
  leaves no file; a page over the limit is cut and the notice says so.
- Android tests run on the Redmi with the dev flavor, desktop ones in hidden windows.
