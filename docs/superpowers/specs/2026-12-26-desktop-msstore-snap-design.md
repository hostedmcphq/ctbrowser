# Desktop packaging, parts 2 and 3: Microsoft Store and Snap Store — design

26 December 2026. Owner: "Mulai bagian 2 dan 3 sekarang", then "akun microsoft dan snapcraft sama
dengan bishare", then "ok" to approach C below, then, for the amd64 snap, "Fix billing, use CI":
the owner lifts the GitHub billing lock on the Caqil account. Part 1 (Mac App Store):
docs/superpowers/specs/2026-12-14-desktop-mas-design.md, which already set the goal for all three
stores: every desktop release is a pushed tag `desktop-v<version>`, and CI builds, uploads and
submits it, the way BIShare releases.

## Intent

Put CTBrowser for Windows in the Microsoft Store and CTBrowser for Linux in the Snap Store, with
every feature the three desktop suites test still working once installed from the store package,
and make each later release the same one step as the Mac: push a tag. CI for this repository does
not run today (the Caqil account's billing lock, startup_failure since 14 December 2026), so the
first release of each package is built and sent from this Mac with the same scripts CI will call.

## Goals

1. A Microsoft Store package: an MSIX for x64, built from the Tauri release binary, unsigned for
   the Store (the Store signs it), plus a self-signed copy of the same package for an install test.
2. A Snap: `snap/snapcraft.yaml`, strict confinement, for amd64 and arm64.
3. Both packages pass an install-and-run test on their system before anything is sent:
   installed from the package file, started, a page loaded, the ad blocker counting, the Secure
   DNS proxy answering, a download saved, the app's data where the package system puts it.
4. Scripts that build them, used locally now and by CI later: `tool/build_msix.ps1` (Windows)
   and the snapcraft build (Linux), plus `tool/msstore_submit.py` for Store releases after the
   first.
5. The release workflow `.github/workflows/desktop-release.yml` gets jobs `msstore` and `snap`
   next to `mas`, on the same tag, using the GitHub environment `store`.
6. Listings: the Microsoft Store listing in the 13 languages, and the Snap Store listing
   (English, as the Snap Store has one language), with screenshots taken on each system.
7. The first submission of each store, done with the owner, because both need their login.
8. One app at a time on Windows and Linux (found by the builder check, Claude's call): a second
   start hands its addresses to the running app, which opens them in a new tab and comes to the
   front, and then exits. Today each start is a second full app on the same profile, which
   restores the session again and writes the same files; a clicked link with CTBrowser as the
   default browser would do that every time.
9. Sizes measured and recorded; docs updated (docs/08 week 36, docs/09 §8.5, a decision record,
   README, CHANGELOG).

## Non-goals

- An arm64 MSIX. Windows on ARM runs the x64 package through emulation; the Store offers it to
  them. Revisit if reviews or crash reports from ARM devices ask for it.
- Making CTBrowser the default browser from inside the app on Windows or Linux
  (`default_browser::supported()` stays macOS-only). The packages only declare that they handle
  `http`/`https` and HTML files, so the system's own Default apps settings list CTBrowser.
- `.deb` and AppImage in a store or on ctbrowser.com. The `.deb` build stays as it is; AppImage
  waits.
- An updater (owner: none). The stores update the app.
- Running the e2e suites in CI. They stay local and hidden, as a step before a tag.

## Anti-goals

- Nothing of BIShare's is changed: no secret rotated, no Entra app changed, no listing or snap
  touched. The accounts are shared (owner), so CTBrowser gets its own Store product and its own
  snap name, and a new Entra client secret if one is made, never the old one replaced.
- No new crate and no new runtime dependency; Tauri stays `=2.13.0`; the app size stays flat
  (keep-app-size rule): the packages carry the same binary as the MSI and `.deb`.
- No package is sent to a store, and no tag is pushed, without the owner's word. A tag is a
  submission to three stores.
- The repository is private; nothing uploads its source anywhere public. That rules out
  Launchpad `snapcraft remote-build`, which publishes the project.
- No secret in the repository, in a log, or in a job that runs for a branch push or a pull
  request.

## Constraints

- Accounts (owner): the Partner Center account and the Snapcraft account BIShare uses. The
  Partner Center publisher is `CN=AD0EE839-9334-4472-ADA4-13297DF912A6`, display name
  "PT BILLION JAYA GROUP" (BIShare's pubspec `msix_config`); CTBrowser's package identity name
  comes from its own name reservation in Partner Center.
- The Store submission API only edits a product that has a submission already published (it
  copies the last one), so the first Store submission is made in Partner Center by hand. The
  Snap name must be registered by the account before the first upload.
- Version: the desktop's first store release is 1.0.0, as on the Mac. The version comes from the
  tag (`desktop-v1.0.0`); MSIX needs four parts with the last `0` (`1.0.0.0`), and a higher one
  for every submission.
- Windows: WebView2 is part of Windows 11 and of current Windows 10, so the package carries no
  WebView2 installer. The app is a full-trust desktop app (`runFullTrust`); its data goes where
  MSIX redirects `%LOCALAPPDATA%`, and is removed with the app.
- Linux: WebKitGTK 4.1 comes from the GNOME platform snap through the `gnome` extension, so the
  snap does not carry it and stays near the `.deb`'s size. The `.deb` build was tested on
  arm64 only; amd64 has never run.
- Store rules for browsers: the Microsoft Store expects a browser to use the Chromium or Gecko
  engine (WebView2 is Chromium) — to confirm against the current policy text while the listing
  is made. The Snap Store reviews snaps that ask for interfaces it does not grant by itself.
- Build machines today: this Mac (Apple silicon, 16 GB, UTM and Docker Desktop). The Windows ISO
  used in December is no longer on the Mac.
- CI minutes: the repository is private, so GitHub counts minutes (Windows at twice, macOS at ten
  times the Linux rate). The workflow builds only on a tag or a manual run, never on every push.

## Approaches

Where packages are built and sent (owner picked C):

- **A. Only on this Mac.** A UTM Windows VM for the MSIX, Linux for the snap. Works today; amd64
  snaps only through emulation, and every release needs the VMs.
- **B. Only in CI.** GitHub's Windows and Ubuntu runners (amd64 and arm64). Matches the 14
  December decision, but nothing runs until the billing lock is lifted or the repository is
  public again.
- **C. The same scripts locally and in CI (picked).** The first release is built and sent from
  this Mac; CI takes over on tags once it runs. Part 1 did the same with `tool/build_mas.sh`.

Making the MSIX:

- **A. `makeappx pack` from the Windows SDK, on Windows (picked).** Microsoft's own tool; the
  Windows SDK is on the VM and on GitHub's Windows runners. One manifest file in the repository,
  `apps/desktop/src-tauri/msix/AppxManifest.xml`, with placeholders the script fills.
- **B. A Flutter-style generator (BIShare's `msix` package).** Dart only; not for a Rust app.
- **C. Cross-build and pack on the Mac** (`cargo-xwin` and the open-source `makemsix`). Adds tools,
  and the package still needs Windows for the install test. Rejected.

Building the snap:

- **A. snapcraft in an Ubuntu 24.04 VM in UTM (arm64, picked for the first release),** where
  snapd also installs the snap for the test; amd64 from CI (owner: "Fix billing, use CI").
- **B. snapcraft in Docker.** snapcraft ships as a snap and Docker has no snapd: it means
  unpacking the snap by hand, and the install test still needs snapd. Rejected.
- **C. Launchpad remote build.** Builds both architectures, but publishes the source. Rejected
  (private repository).

Store releases after the first:

- **A. The Store submission API from a script (picked),** as BIShare's `store/msstore_submit.py`,
  with the release notes of all 13 languages.
- **B. By hand in Partner Center every time.** Rejected: the owner wants a tag to do it.

## Design

### MSIX (`tool/build_msix.ps1 <version> [-Test]`)

1. `npm ci`, `npm run build`, then `cargo tauri build --target x86_64-pc-windows-msvc --no-bundle`
   with the version from the argument, giving `ctbrowser.exe`.
2. A package folder: the exe, `AppxManifest.xml` with `Identity` (name from the reservation,
   publisher above, version `x.y.z.0`, `ProcessorArchitecture="x64"`), and `Assets/` with the
   Store logos made from `icons/icon.png` at build time (44, 50, 150, 310×150 wide, 310 square;
   scale 100 and 200), so no image file is added to the repository.
3. Manifest content:
   - `TargetDeviceFamily Name="Windows.Desktop" MinVersion="10.0.19041.0"`.
   - `Application Executable="ctbrowser.exe" EntryPoint="Windows.FullTrustApplication"`, display
     name "CTBrowser", the 13 languages as `Resource` entries.
   - Capabilities: `runFullTrust`, `internetClient`, `internetClientServer`,
     `privateNetworkClientServer` (Secure DNS proxy on 127.0.0.1, local sites), `webcam`,
     `microphone`.
   - `uap:Protocol` `http` and `https`, so Default apps lists CTBrowser; the app already opens an
     address given on its command line (`opened.rs`). No file type association: the app opens
     only http(s) addresses (`opened::web`, whose test rejects `file://` on purpose), so declaring
     `.html` would start it and drop the file (Claude's call).
4. `makeappx pack /d <folder> /p CTBrowser-<version>-x64-store.msix /o`. With `-Test`, the same
   folder packed again and signed with a self-signed certificate whose subject is the publisher
   above, made on the VM and trusted there only; this copy is never uploaded. The script checks
   the store package's `Identity` before it prints its path, the way BIShare's workflow refuses a
   package with a test publisher.

### Snap (`snap/snapcraft.yaml`)

- `name: ctbrowser`, `base: core24`, `grade: stable`, `confinement: strict`, `license:
  Apache-2.0`, `adopt-info` from the version passed by the build, summary and description from
  the English store text.
- `apps.ctbrowser`: `extensions: [gnome]`, `common-id: com.ctbrowser`, plugs `network`,
  `network-bind` (Secure DNS proxy), `home`, `removable-media`, `audio-playback`,
  `audio-record`, `camera`, `browser-support`, `desktop`, `wayland`, `x11`, `opengl`. Camera and
  microphone are not connected by the Snap Store by default; the person connects them in the
  Software app or with `snap connect`, and the listing says so.
- A desktop file with `MimeType=x-scheme-handler/http;x-scheme-handler/https;` (no `text/html`, as
  for the MSIX) and the icon from `icons/`.
- Parts: Rust from rustup (BIShare's `rust-toolchain` part), Node for the chrome's build, then
  `cargo tauri build --no-bundle` with the version; the binary installed into the snap.
- WebKit's own process sandbox (bubblewrap) may not start inside strict confinement. The install
  test shows whether pages load; if the web process fails for that reason, the snap sets
  `WEBKIT_DISABLE_SANDBOX_THIS_IS_DANGEROUS=1`, leaving page processes inside the snap's
  confinement only. That is a security trade the decision record states plainly.

### One app at a time (Windows and Linux)

Hand-written, no crate (`tauri-plugin-single-instance` would be a new dependency): a module
`single.rs` that runs before Tauri starts.

- Windows: a named mutex per data folder (`Local\CTBrowser-<hash of the data folder>`), through
  features of the `windows` crate already in use. The first app also listens on a named pipe of
  the same name; a later start finds the mutex taken, writes its addresses to the pipe as one
  JSON line, and exits.
- Linux: a Unix socket in the data folder (`std::os::unix::net`; inside a snap the data folder is
  the snap's own). A later start connects, writes the same line, and exits; a socket left by a
  crashed app (connect refused) is removed and the start goes on as the first.
- The running app opens the addresses with `opened::open` (a new tab each, as macOS does with
  `RunEvent::Opened`) and brings its focused window to the front; with no address, a second start
  only brings the window up.
- The e2e build keeps its data folder per run, so its instances never meet; an e2e mode starts a
  second process with an address and checks that it exits and the first opened the tab.
- macOS needs none of this: the system keeps one app and sends links as events.

### Install tests (before any upload)

- Windows: a new throwaway UTM VM, Windows 11 ARM, from a fresh ISO (the owner downloads it, as in
  December), set up by scripts kept in the repository this time (`tool/vm/windows/`, without the
  password or key, which stay outside the repository). The test package is installed with
  `Add-AppxPackage`, started from its Start entry, and checked as goal 3 says; then the e2e modes
  that touch the system (downloads, securedns, opened, share, profiles, quit) run against the
  installed app where the e2e build allows it, else against the same binary outside the package.
  The VM is deleted when the work is done.
- Linux: a throwaway UTM VM, Ubuntu 24.04 desktop arm64, with snapd. The arm64 snap is built
  there with snapcraft, installed with `snap install --dangerous`, started, checked as goal 3
  says, and its windows looked at once in the VM's own screen (not the owner's). The amd64 snap
  is built on CI's `ubuntu-24.04` runner (owner: "Fix billing, use CI") and installed and checked
  there the same way, under Xvfb, before its first release; its first build is also the first
  amd64 run of the desktop app, so the job runs the desktop checks and the main e2e modes
  first.
- Windows, once CI runs: the same install test on CI's Windows runner (`Add-AppxPackage` of the
  self-signed copy, its certificate trusted on the runner only). Then no new ISO is needed, and
  the UTM VM above is made only if the runner cannot install or show the package, or for the
  Store screenshots if the runner's screen cannot give 1366×768 or larger.

### Store listings

- Microsoft Store, 13 languages, from the Play and App Store texts with Windows wording (a rule
  list like `tool/check_listing.py` rejects "Android", "iPhone", "App Store", "Google Play"), the
  privacy URL `https://ctbrowser.com/privacy`, support `https://ctbrowser.com`. Partner Center
  imports a listing CSV: a script writes it for the first submission (BIShare's
  `msstore_listing.py` way), so nothing is typed by hand 13 times. Screenshots: taken in the
  Windows VM at 1366×768 or larger; English screenshots for every language at first.
- Snap Store: summary, description and links from `snapcraft.yaml`; screenshots and the banner
  set once in the snapcraft.io dashboard.

### First submissions (with the owner)

1. Partner Center: the owner reserves the name "CTBrowser" (a new product in the BIShare
   account). The identity name and the Store ID go into the manifest and the secrets.
2. The first Store submission is filled in Partner Center: pricing (free), markets, age rating
   questionnaire, the listing CSV import, the store MSIX. Claude fills it in the owner's Chrome if
   the owner allows it, else gives the owner the exact values.
3. Snap: the owner registers `ctbrowser` (snapcraft.io/register-snap) and runs
   `snapcraft export-login --snaps ctbrowser --channels stable,edge --acls package_upload,package_release`,
   whose output becomes the secret `SNAPCRAFT_STORE_CREDENTIALS`; the first upload goes to
   `edge`, then `stable` on the owner's word.

### Release workflow and secrets

- Jobs on a `desktop-v*` tag, each in environment `store` (tags `desktop-v*` only):
  - `msstore` on `windows-latest`: `tool/build_msix.ps1`, then `tool/msstore_submit.py` with the
    package (the release notes of the 13 languages from a file in the repository).
  - `snap` on `ubuntu-24.04` and `ubuntu-24.04-arm`: snapcraft builds; upload and release to
    `stable` and `edge`.
- Secrets: `MSSTORE_TENANT_ID`, `MSSTORE_CLIENT_ID`, `MSSTORE_CLIENT_SECRET`, `MSSTORE_SELLER_ID`
  (BIShare's values, which the owner has; or a new client secret of the same Entra app, added,
  never replacing BIShare's), `MSSTORE_PRODUCT_ID` (CTBrowser's), `SNAPCRAFT_STORE_CREDENTIALS`.
  Locally they live in `~/.appstoreconnect/ctbrowser-stores/` (0600), outside the repository.
- A manual run on a branch builds both packages unsigned and reports their sizes, as `build`
  does for the Mac.

## Left to the builder

- The exact snapcraft parts (how Node and Rust enter the build), the logo sizes and their
  scaling, the VM setup scripts, and the check of the Store policy text, with each choice
  recorded where the design leaves it open.
- What to do when an install test finds a feature that breaks only inside a package: fix it in
  the app when the fix is small, else record it and ask the owner before the first submission.
