# Contributing to CTBrowser

Thanks for helping. This file explains how changes get in and the few rules that keep CTBrowser
small, private and the same on every platform.

## Before you start

- **Bugs:** open an issue with the platform, the app version, the site and the steps. A page that
  shows ads or breaks only with blocking on is a bug too; say which filter lists are on.
- **Features and larger changes:** open an issue first and describe the problem before the
  solution. A change that adds a dependency, a permission, a network request or a new screen needs
  agreement before code.
- **Security problems:** never in a public issue. See [SECURITY.md](SECURITY.md).
- **Ads a filter list misses:** report them to the list's maintainers (EasyList and the regional
  lists have their own forums). CTBrowser only downloads and applies the lists.

## Rules every change follows

1. **Android leads.** A feature is designed on Android first; iOS and desktop match it. The same
   setting has the same name, place and default everywhere.
2. **Size is a feature.** No new dependency, font, image or bundled data without discussion. Say how
   the change moves the Android download and the macOS disk image (`tool/check.sh` checks the
   Android budget; docs/09 §8 has the numbers).
3. **Privacy.** No analytics, crash reporting or advertising SDK, ever. A change that makes the app
   contact a new host must also update the privacy policy (`docs/marketing/privacy-policy.md`).
4. **Text comes from Android's strings.** Every word the interface shows is a key in
   `apps/android/app/src/main/res/values/strings.xml`, translated in all 13 `values-*` folders.
   Desktop-only text lives in `apps/desktop/strings/` and also needs all 13 languages. After a new
   desktop key, run `python3 -I tool/make_desktop_strings.py`, and make sure `--check` exits 0.
5. **Public platform APIs only.** No private Apple API (the Mac and iOS builds go to the App Store).
6. **Tests first.** A bug fix starts with a test that fails without the fix. New behaviour comes
   with its test: Rust unit tests in `rust/`, JUnit and instrumented tests in `apps/android/`,
   XCTest in `apps/ios/`, `node --test` and Rust tests plus an e2e mode in `apps/desktop/`.

## Checks to run

```sh
tool/check.sh                          # Rust, Android unit tests, lint, size budget, docs
tool/check.sh ios                      # XCTest on the iOS simulator (macOS with Xcode)
tool/check.sh desktop                  # tsc, rustfmt, clippy, desktop unit tests
cd apps/desktop && npm test
tool/desktop_e2e.sh <modes>            # desktop end-to-end modes (apps/desktop/README.md)
```

Code is formatted with `rustfmt`, checked with `clippy` and Android lint, and the TypeScript
compiles under `tsc` strict mode.

## Pull requests

- One topic per pull request. Keep unrelated clean-ups out.
- Commit messages: `type(scope): summary`, for example `fix(desktop): ...` or `feat(android): ...`,
  with a body that says why.
- Say which platforms you tested on, and paste the check output if something was skipped.
- Screenshots for visible changes, light and dark.

## Translations

The 13 languages are English, Arabic, German, Spanish (Latin America), French, Hindi, Indonesian,
Japanese, Korean, Portuguese (Brazil), Russian, Turkish and Vietnamese. To fix a translation, edit
the matching `values-*/strings.xml` on Android (and `apps/desktop/strings/` for desktop-only text)
and open a pull request. Keep placeholders such as `%1$s` and `%d` exactly as they are.

## Documentation

The design and decision documents in `docs/` are mostly in Indonesian; code, comments, commit
messages, the specs and plans in `docs/superpowers/` and this repository's community files are in
English. Notable decisions are recorded in `docs/decisions/` and `docs/01-architecture.md`.

## License of contributions

CTBrowser is licensed under the Apache License 2.0. By sending a contribution you agree that it is
licensed under the same terms (section 5 of the license), and that you have the right to submit
it. Third-party code you add must keep its license and be listed in [NOTICE](NOTICE).
