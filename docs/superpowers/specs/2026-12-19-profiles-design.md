# Profiles: design

Owner request (19 December 2026): profiles like Chrome's ("harusnya buat seperti chrome lebih
bagus"). The owner approved this design as written in the conversation ("ok sesuai").

## Intent

One person uses the same sites with two accounts: private and work, or a shop. A profile keeps
each side's logins, tabs, history and bookmarks apart, without logging out and in again.

## Goals

- Switch the whole browser between profiles: the old profile's tabs are saved, and the new
  profile's tabs open as they were left.
- Today's data becomes the first profile, "Main" (Indonesian: "Utama"). A person who never adds a
  profile loses nothing and has nothing to set up.
- Android, iOS 17+ and macOS 14+.

## Non-goals and anti-goals

- No new library, crate or asset. The app grows by code and strings only; the delta is reported.
- One active profile at a time, on desktop too. Two windows on two profiles are not in this
  version.
- No PIN or lock on a profile. It separates accounts; it does not hide them from someone holding
  the device.
- No sync and no account.
- Linux and Windows have it too (owner, 19 December 2026, after the first version of this design). They are
  compiled here and tested by the owner.
- No store upload.

## Approaches

- **A. Profile per tab** (Firefox containers). Two accounts side by side, shared history and
  bookmarks. Recommended at first; the owner preferred Chrome's model.
- **B. Profile per tab group.** Moving a tab to another group would change its account.
- **C. Whole browser, like Chrome.** Chosen by the owner.

For storage under C:

- **One database file per profile.** Chosen: `<data>/profiles/<id>/ct.db` with the same schema.
  Deleting a profile deletes its folder, and no query can leak rows of another profile.
- A `profile_id` column in every table. Rejected: every query, index and the FTS table change, and
  one missed `WHERE` mixes two profiles.

## Design

### What belongs to a profile

| Per profile | Shared by all profiles |
|---|---|
| Logins, cookies, site storage, cache | Filter lists, the engine, My filters |
| Tabs, tab groups, recently closed tabs | My scripts |
| History and address bar suggestions from it | Settings (theme, language, search engine, Secure DNS, ...) |
| Bookmarks and the reading list | Blocked-ads statistics |
| The downloads list (files stay on the device) | |
| Site settings: permissions, user agent, ad blocking off for a site | |
| Tab thumbnails and site icons | |

Filters are shared on purpose: they take about 39 MB, so five copies would take almost 200 MB.

### Rules

- At most 5 profiles, Main included. Each has a name (1 to 30 characters) and one of the six tab
  group colours.
- Main can be renamed and recoloured, not deleted. Its data stays where it is today, so there is
  nothing to migrate.
- Deleting a profile asks first, then deletes everything in the left column above. Deleting the
  active profile switches to Main first. Downloaded files stay.
- Links from other apps open in the active profile. The active profile is kept across starts.
- Incognito does not belong to a profile. Incognito tabs close on a switch, so the app asks first
  when one is open.
- Clear browsing data works on the active profile. Clear data on exit works on every profile.
- A switch always brings back the tabs left in this run. After a restart it follows the setting
  "Reopen tabs on start".

### What the person sees

- An avatar (first letter of the name on the profile's colour) at the top right of the new tab
  page; on desktop, in the toolbar.
- Tapping it opens the Profile sheet: every profile with its tab count and a check mark on the
  active one, "Add profile", and "Manage profiles".
- Settings › Profiles is the same list with rename, colour and delete.
- Android hides all of it when WebView has no `MULTI_PROFILE`, the rule incognito follows.
- Every text in the 13 languages.

### Left to the builder

Names of core methods, the order of steps inside a switch, and the exact layout within DESIGN.md.
