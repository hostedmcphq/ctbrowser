# Security policy

## Reporting a vulnerability

Please do not report security problems in public issues, discussions or pull requests.

- Preferred: use GitHub's private vulnerability reporting (the **Security** tab of this
  repository, then **Report a vulnerability**).
- Or email **support@billiongroup.net** with "Security" in the subject.

Include the platform and app version, what an attacker can do, and the steps or a proof of concept.
We reply within seven days, keep you informed while we work on a fix, and credit you in the release
notes unless you prefer otherwise.

## Supported versions

Fixes go into the latest release of each app (Google Play, App Store, Mac App Store, Microsoft
Store, Snap Store) and the `main` branch. Older versions do not receive fixes.

## Scope

In scope: the Android, iOS and desktop apps, the Rust core in `rust/`, and ctbrowser.com.

Out of scope, and better reported to their owners:

- bugs in the system web engines (Android System WebView, WKWebView, WebView2, WebKitGTK);
- the content of third-party filter lists;
- sites that detect or work around ad blocking.
