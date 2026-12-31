# Report a broken site, and the data saver in the week's summary

Status: approved by the owner on 30 December 2026 ("ok", the third and fourth of the features asked
for by Reddit users of the data saver), for Android, iOS and the desktop. Follows
2026-12-31-image-boxes-design.md.

## Report a broken site

- The page menu has the row **Report a broken site** on every web page, also one that does not load.
  It opens the text of Share diagnostics with two lines about the page on top: its site
  (`Page https://news.example/…`), then how many requests were blocked on it and whether ad blocking
  and the data saver are on for it. A name or password in an address never shows.
- A switch, **Include the full address**, off each time, puts the whole address there. The text on the
  screen is always exactly what is shared.
- On the desktop the reported page is in memory alone: the screen's address has only a number, and the
  session does not keep it.
- Nothing is sent by the app. The person shares the text with whom they like, or copies it.

Not chosen: a form that sends to a server of ours (the app talks to none, and has no analytics), and
a ready mail to us (it would show the person's own address).

## The week's summary

- Ad blocking shows how many ads and trackers were blocked this week. Below it now stands **Images and
  videos held back this week**, once there are any.
- A count and no megabytes: the size of what was never asked for is unknown, and a guess is not a
  number.

How: the data saver's page script counts what it holds, each image and each video or sound once, and
tells the app after a second (`+12` over the channel of the image boxes). The core adds it to the day
(`adblock.countHeld`, column `stats_daily.held`, schema 9), at most 1000 per message. Pages count,
their frames do not. No address goes with it. A page could count itself up; that changes a number on
one screen and nothing else.

## Tests

- Core: the count is kept per day beside the blocked ones, a day with only held things too, and the
  migration keeps the old rows.
- Each platform: the row opens the report with the site alone; the switch adds the address and takes
  it away; the count appears after a page was held.
