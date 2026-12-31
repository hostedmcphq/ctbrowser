# Show everything on this site

Status: approved by the owner on 30 December 2026 ("ok"), for Android, iOS and the desktop. Asked
for by a Reddit user of the data saver: one tap to get a page back in full, and the browser should
remember it for that site.

## What the person gets

While the data saver holds things back on the page that is open, the page menu has a row **Show
everything on this site**. A tap loads the page again with its images and videos, and the site stays
that way, in every tab. A short message says so and offers Undo.

- The row is there only while it would change something: the data saver holds now (Always, or On
  mobile data on a network that costs money), the page is a web page, and its site is not let
  through yet. So the menu stays as long as it is for everyone else.
- Undone later in Site settings: Images back to its default, or Reset for that site. The list of
  sites there shows it, as every site with a setting of its own.
- Incognito: the row works and stores the site like every other site setting made there does.

## Approaches

1. **The site's Images setting carries it (picked).** The row sets Images › Allow. That already was
   the way to let one site through the data saver, but only for images; now its videos come too.
   One choice per site, no new column, no migration, and Site settings needs no new row. The cost: a
   site that was set to Images › Allow before gets its videos back as well.
2. A site setting of its own ("Data saver: off here"). Cleaner on paper, but a new database column,
   a tenth permission in the typed calls of three platforms, and two settings that overlap: Images ›
   Block with the data saver off for the site says nothing clear.
3. For this visit only. Cheapest, but the Reddit user asked for it to be remembered.

## How

- **Core:** `settings.savesData {metered, url?}`. With an address it is false when the site's own
  Images setting is Allow; without one it is the rule for all sites, as before (filter lists, Site
  settings). The same rule as a Rust function for the desktop.
- **Videos:** the video script itself names the sites let through and does nothing on their pages (the
  top page's address counts). Leaving the script out per page, the first plan, came too late where a
  script stays with the view: on Windows for every page after such a site, on Android after Back.
- **Each platform** asks for the script where it already did. Android, iOS, macOS and Linux do so at
  each navigation. On Windows a changed script takes a moment to be in, so the reload waits for it.
- **The row** calls the existing `sites.setSitePermission` (Images, Allow) and loads the page again.
  Undo puts the earlier value back and loads again.
- **Texts:** two new strings in 13 languages: `show_everything_on_this_site`, and
  `x_shows_everything_now` for the message.

## Left out

A row that holds the site back again (Site settings does that), a choice for one visit, and sizes of
what was held back: the browser does not know them.

## Tests

- Core: the table of `data_saver` × network × the site's Images, with and without an address.
- Each platform (Android `DataSaverTest`, iOS `DataSaverTests`, desktop e2e `datasaver`): the row is
  missing with the data saver off; with it on, a tap brings back the image and the video that starts
  by itself; the second visit has them at once; Undo holds both again; another site stays held.
- Size: reported per platform; no new dependency, model or asset.
