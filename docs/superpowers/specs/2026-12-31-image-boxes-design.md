# Boxes for held images

Status: approved by the owner on 30 December 2026 ("ok", the second of the features asked for by
Reddit users of the data saver), for Android, iOS and the desktop. Follows
2026-12-31-show-everything-design.md.

## What the person gets

While the data saver holds a page's images, each one shows as a quiet box instead of a broken
picture: in the shape the image will have, so that the page does not jump, with the image's own
description in it.

- **A tap loads that one image.** The box shows an arrow when a tap would do so.
- **An image inside a link or a button** keeps the link's tap: a news list must stay usable. Its box
  shows a picture sign instead of the arrow. A long press (a right click on the desktop) has the row
  **Load image**, for every held image.
- An image that does not come, or that a filter list blocks, loses its box again and does not come
  back as one.
- When the data saver lets go while the page is open (Android, on a new network), all come at once,
  as before.

The rough size in kilobytes that the Reddit user also asked for is left out: nobody knows it before
the image is asked for.

## Approaches

1. **The engine loads the image, the app lets one address through (picked).** The page's own request,
   with its cookies, its referrer rules and its content policy; the page can read no more of it than
   it could without the data saver.
2. The app fetches the image and hands it to the page as `data:`. One way for every engine, but
   without the page's cookies, not on sites that forbid `data:` images, and the page could read the
   picture's pixels though it comes from another site or the person's own network.
3. A mark in the image's address that the holding rule lets through. The smallest, but WebKit takes
   the part after `#` away before it looks at its rules (measured on 31 December 2026), and anything
   else in the address would change what the server is asked.

## How

- **Core, the script:** `rust/src/app/images.js` is part of the data saver's page script
  (`settings.videoScript`), so it comes and goes with it and knows the sites let through. It works in
  the page itself, not in its frames.
  - An image from the network that fails gets the box: CSS `content` with a small SVG picture, and
    `aspect-ratio` from its `width` and `height`. One without them gets 96 × 64. Once it comes near
    the window the box is drawn at its real size, with the arrow and up to three lines of the
    description in the page's own text colour. Boxes under 40 px stay plain.
  - The page's own `style` comes back when the image does.
  - A site whose content policy forbids `data:` images gets a plain grey box.
- **The tap:** the script sends the image's address to the app, over the channel the page scripts
  have already (Android `ctImage`, iOS `ctImage`, the desktop's `__ctPost`).
- **The app** lets that one address through and says so to the page (`ct-image`, an event with the
  address), and the script sets the image's address again.
  - WebKit (iOS, macOS, Linux): the list that holds images is off while the page gets that event, and
    on again right after. The engine asks its lists in the moment a script sets an address, so nothing
    else comes with it (measured).
  - Android and Windows: the request handler knows the address and lets it pass.
- **Linux** holds images with the same list as macOS now. Its engine's own switch lets all images go
  or none.
- **Android** holds images for the data saver in its request handler (an image is known by its
  `Accept`) instead of WebView's `blockNetworkImage`, for the same reason. What a site's service
  worker fetches comes past that handler, so its client asks the same. WebView's switch stays for
  whatever has no script: no data saver, a site with JavaScript off, the simplified view, and a page
  that was open before the saver began.
- **While the data saver holds**, its boxes also stand for images that Images › Never or a site's
  Block holds.
- **Texts:** one new string in 13 languages, `load_image`.

## Limits

- CSS backgrounds are held as before and get no box. On Android they come with the next load once
  the data saver lets go; before, they came at once.
- An image that its server sends on to another address stays held on WebKit, which looks at its lists
  again then. Its box goes away; Show everything on this site brings it.
- Images in frames of other pages get no box.
- A page can see its boxes, as it can see that its videos wait. A page could ask for its own images
  without a tap; that costs data and nothing else.

## Tests

- Each platform (Android `DataSaverTest`, iOS `DataSaverTests`, desktop e2e `imagebox`): the box has
  the image's shape and its description; a tap loads that image and no other; an image in a link
  follows the link, and Load image brings it; an image that is not there loses its box; no box with
  the data saver off or on a site let through.
- Size: reported per platform; no new dependency, model or asset.
