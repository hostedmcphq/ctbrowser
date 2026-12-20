# Full-page screenshot

Status: approved by the owner on 20 December 2026 ("tangkapan layar dulu"), from the outline in chat.
Changed the same day while it was built: WebKit's PDF, picked in the outline for iOS and macOS, spoils
pages with CSS masks, so WebKit takes and joins screenfuls like Android (see Approaches). Made faster the
same day, after the owner saw 5 to 10 seconds on the phone (see Waiting).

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
   to where it was. This pass ends after 5 seconds at the latest: a feed without an end gives what it had
   loaded by then. Images still on their way are waited for where they are (see Waiting).
4. The picture is made and saved. A notice says "Downloaded x" with **Open**, as for every download;
   sharing is in the viewer it opens and in Downloads.
5. The file is named after the page's title, or its domain, and ends in `.jpg`.
6. A page too long for one picture gets a smaller one, down to half as sharp as the screen. One longer
   than that is cut, and the notice says that its end is missing.
7. If it fails (the page was closed, left or crashed, no space), the notice is "x could not be saved".
   Nothing half-written stays.
8. While it works, a notice says "Taking a full-page screenshot…" with **Cancel**; on Android Back
   cancels too. The page takes no input meanwhile. On Android, iOS and macOS a still picture of it
   covers the scrolling; on Linux and Windows the scrolling is visible. A white flash over the page
   says that it began (DESIGN.md §6), unless the system asks for less motion; it is in no picture.
9. It ends by itself after 40 seconds, or when the page leaves the screen: another tab, another screen
   of the app or, on phones, the app in the background.

A fixed header or a cookie bar shows once, not on every screenful. With the data saver on, held images
stay empty: the scroll pass asks for nothing the page could not ask for itself.

## Approaches

| | What it gives | Why or why not |
|---|---|---|
| **Joining screenfuls, and the engine's own whole-page picture only in WebView2** | The page as it is on the screen, on every platform | Picked. One page script for four engines hides repeated bars |
| The engine's own whole-page picture on all but Android | No joins | Picked first, dropped after tests on real pages: WebKit's `createPDF` draws everything with a CSS mask as a filled box (icons on Wikipedia and Apple, images on Detik) and comes in sheets of 14,400 pt; its `takeSnapshot` is blank below the window |
| Saving a PDF everywhere | Sharp at any size | A long PDF page opens badly in chats and galleries; Print does this already |

The page is scrolled a screenful at a time and each is drawn into its place in one bitmap:

- **Android WebView:** on Android 10 and later the phone's GPU draws it (`HardwareRenderer` into an
  `ImageReader` that the processor can read), which gives exactly what the screen shows, videos and WebGL
  included. Another thread copies it into the picture while the page goes on to the next screenful.
  Before Android 10 it is `WebView.draw` on a bitmap.
- **WebKit (iOS, macOS):** `takeSnapshot` of what is in view.
- **WebKitGTK:** `snapshot` with `SnapshotRegion::Visible`, into a `GdkPixbuf`: a cairo image ends at
  32,767 px.

`capture_still.js` in the core runs before each screenful. What is `fixed` at the top shows on the first
one only, what is `fixed` at the bottom on the last one only, and what is `sticky` stays at its own place
in the page; all of it comes back afterwards.

It remembers where a few things at the lower end of a screenful are, for the next one begins there. Where
two of them moved by as much, or one did and the page got longer by as much, the page shifted: it is moved
back at once with the margin of `<html>`, and the picture has no seam. Where only one moved, the picture is
begun again, at most twice; after that the page does so on every scroll, like one whose header gets smaller,
and it is moved back too. When the end of the page turns out to be further down by less than two
screenfuls, the picture goes on to there, at most three times (WebKit begins again, for its picture has a
fixed size). When the page gets shorter, the picture ends where the page ends by then.

**WebView2** takes the whole page at once: `Page.captureScreenshot` of the DevTools protocol with
`captureBeyondViewport`, the same call path as **Download page**.

## Waiting

Every wait ends as soon as what it is for is there. Fixed pauses made the first version slow: 6.2 of 12
seconds for the scroll pass on a loaded phone, and 0.35 s a screenful.

- **Scroll pass** (`capture.js`): at each place 50 ms, and up to 0.15 s while the page adds to itself or
  an image in view still has only its placeholder (`data-src`). Images that load only once they are near
  begin to load there, all at the same time. At the end of the page until its length stays the same for
  0.4 s, and up to 1.5 s while the page's own requests (`fetch`, `XMLHttpRequest`, each for 1 s at most) or
  an image without a size are on their way: that is how the next part of many pages comes. Both functions
  are the page's own again afterwards. On iOS and macOS the scripts run in the page's world for this.
- **Before each screenful** (`capture_still.js`): until the page has heard of the scroll, and images and CSS
  backgrounds in view are loaded and decoded, for a loaded one that is not decoded yet is left out of what
  the engine draws. Those of the next screenful are decoded ahead. An image is given up 3 s after it was asked
  for, or 1.5 s after it was first seen here, unless another one came in the last 1.5 s. Once one was given up
  and none came since, others first seen later get 0.3 s: with the data saver holding images, nothing comes.
  Decoding gets 0.5 s.
- **Android** goes on as soon as WebView says that the page is drawn (`postVisualStateCallback`).

## Limits

- Size: 40 million pixels on phones and 80 million on desktops, on Android no more than a third of the
  free memory, on iOS no more than a third of what the app may still take. The longest side is 65,000 px
  (JPEG ends at 65,535), in WebView2 16,000 px. The rule is one function in the core, `capture.plan`.
- A page that scrolls inside a box of its own gives only what is on the screen.
- A list without an end gives what was there when the picture was begun.
- In WebView2 a bar at the bottom shows where the window's bottom was, not at the end of the picture.
- JPEG at quality 90. A long page as PNG is several times as large.
- Android 7 to 9: a running video and WebGL content stay empty, and some layers come out slightly wrong,
  because `WebView.draw` draws without the GPU there.

## Left to the builder

- Two page scripts in the core, `rust/src/app/capture.js` (the scroll pass) and
  `rust/src/app/capture_still.js` (before each screenful), both from `capture.scripts`.
- Order of work: core script and its tests, Android, iOS, macOS, then Windows and Linux (type-checked
  here; the owner tests them later).

## Tests

- **Core:** the scripts are embedded without comments, like the video script; the sizes of `capture.plan`.
- **Each platform, on a page of its own:** a bar at the top, one at the bottom, a sticky one, one that
  scrolls along in a box, a part made on scrolling, a colour band near the end and a ruler down the side.
  The picture has the page's height and each of them once at its place; the page is back at its scroll
  position, zoom and styles. The same for a page that shifts, with one or with several things to tell it by,
  one that grows, one that asks for its next part only at its end, one whose header gets smaller and one with
  a late image and a late background.
- The row is off in incognito and on the new tab page; a page closed halfway gives the failure notice and
  leaves no file; a page over the limit is cut and the notice says so.
- Android tests run on the Redmi with the dev flavor, desktop ones in hidden windows.
