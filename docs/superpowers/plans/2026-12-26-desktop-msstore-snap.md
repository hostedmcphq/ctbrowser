# Desktop Microsoft Store and Snap Store Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** CTBrowser for Windows as an MSIX in the Microsoft Store and for Linux as a snap in the Snap Store, one app at a time on both, released by the same `desktop-v*` tag as the Mac.

**Architecture:** A pre-start hand-over (`single.rs`) keeps one app per data folder on Windows (named pipe) and Linux (Unix socket). Packaging is data plus scripts: an MSIX manifest rendered by `tool/msix_manifest.py` and packed by `tool/build_msix.ps1` with `makeappx`; `snap/snapcraft.yaml` built by snapcraft. Store releases after the first go through `tool/msstore_submit.py` and `snapcraft upload`, from new jobs in `.github/workflows/desktop-release.yml`.

**Tech Stack:** Rust (Tauri `=2.13.0`, `windows` 0.62 features, `std::os::unix::net`), Python 3 standard library, PowerShell, Windows SDK `makeappx`, snapcraft (core24, `gnome` extension), GitHub Actions.

**Spec:** docs/superpowers/specs/2026-12-26-desktop-msstore-snap-design.md

## Global Constraints

- No new crate; Tauri stays `=2.13.0`; new `windows` crate features are allowed (same crate).
- App size flat: the packages carry the same binary as the MSI and `.deb`; report every size delta.
- Version from the tag: `desktop-v1.0.0` → `1.0.0`; MSIX version `1.0.0.0` (four parts, last `0`).
- MSIX identity publisher `CN=AD0EE839-9334-4472-ADA4-13297DF912A6`, publisher display name `PT BILLION JAYA GROUP`; identity name from the Partner Center reservation.
- MSIX: x64 only, `MinVersion="10.0.19041.0"`, protocols `http`/`https` only, no file type association.
- Snap: `name: ctbrowser`, `base: core24`, `confinement: strict`, `grade: stable`, `license: Apache-2.0`, `extensions: [gnome]`, MimeType `x-scheme-handler/http;x-scheme-handler/https;` only.
- Listing languages: the 13 (`ar de es-419 fr hi id ja ko pt-BR ru tr vi`, plus English); Store listing words never say "Android", "iPhone", "App Store", "Google Play".
- Privacy URL `https://ctbrowser.com/privacy`, support `https://ctbrowser.com`.
- Nothing of BIShare's changes. No store submission, no tag, no `stable` release without the owner's word.
- Secrets never in the repository or a log; locally in `~/.appstoreconnect/ctbrowser-stores/` (0600); in CI in environment `store` (tags `desktop-v*` only).
- Commits on `main` without a Claude co-author line; push after the secret scan (`git diff --cached | rtk bypass grep -cE 'BEGIN [A-Z ]*PRIVATE KEY|"private_key"|storePassword|keyPassword|AKIA[0-9A-Z]{16}'` prints 0).
- Desktop checks: `tool/check.sh desktop`; e2e runs hidden (`CI=true nice -n 10 tool/desktop_e2e.sh …`).

## Review Focus

1. A second start while the first app is still restoring its session: the addresses wait and open once it has (Task 1, e2e `single` starts the second process right after the first window shows).
2. A socket left by a crashed app on Linux: the next start takes over instead of failing (Task 1, unit test `a_socket_a_crashed_app_left_is_taken_over`).
3. A second start with no address: the window comes up, no tab is added (Task 1, e2e `single` asserts the tab count).
4. A data folder whose path has spaces and non-ASCII letters (Windows user names): a valid, short pipe name (Task 1, unit test `the_pipe_name_is_short_ascii_for_any_folder`).
5. Camera and microphone not connected in the snap: a site asking for them is refused quietly, the app keeps running (Task 6, the `permission` mode in the snap install test).

---

### Task 1: One app at a time (Windows and Linux)

**Files:**
- Create: `apps/desktop/src-tauri/src/single.rs`
- Modify: `apps/desktop/src-tauri/src/main.rs` (module, call in `setup` before `new_window`)
- Modify: `apps/desktop/src-tauri/Cargo.toml` (`windows` features `Win32_System_Pipes`, `Win32_Storage_FileSystem`, `Win32_Security`, `Win32_System_IO` only if the build needs them)
- Modify: `apps/desktop/src-tauri/src/e2e/features.rs` (mode `single`), `tool/desktop_e2e.sh` (mode list, if it lists modes)
- Test: unit tests in `single.rs`; e2e mode `single`

**Interfaces:**
- Consumes: `core::folder(app: &AppHandle) -> Result<PathBuf, String>`, `opened::from_args(&[String]) -> Vec<String>`, `opened::open(&AppHandle, Vec<String>)`, `Tabs::focused() -> Option<u32>`, `window::label(u32) -> String`.
- Produces:
  - `pub fn hand_over(data: &Path, urls: &[String]) -> bool` — true when a running app took the addresses (the caller exits with 0); false when this is the first app.
  - `pub fn listen(app: &AppHandle, data: &Path)` — the first app serves later starts on a thread: each message's addresses go to `opened::open`, then the focused window is unminimized and focused.
  - `fn encode(urls: &[String]) -> String` / `fn decode(line: &str) -> Vec<String>` — one JSON line `{"urls":[...]}`; `decode` keeps at most 100 addresses and ignores a line over 64 KiB.
  - `fn name_hash(path: &Path) -> String` — 16 lower-case hex digits of FNV-1a 64 over the path's UTF-8 bytes (stable across Rust versions, unlike `DefaultHasher`).
  - `fn pipe_name(data: &Path) -> String` (Windows) = `\\.\pipe\ctbrowser-<16 hex FNV-1a 64 of the folder's UTF-8 path>`.
  - `fn socket_path(data: &Path) -> PathBuf` (Linux) = `$XDG_RUNTIME_DIR/ctbrowser-<same hex>.sock` when `XDG_RUNTIME_DIR` is set, else `<data>/instance.sock`. Ruling against the spec's "in the data folder": a Unix socket path is limited to 108 bytes, and a snap's data folder is long; `XDG_RUNTIME_DIR` is per user (0700), per snap inside a snap.

- [ ] **Step 1: Write the failing unit tests in `single.rs`**

```rust
#[test]
fn a_message_carries_the_addresses_there_and_back() {
    let urls = vec!["https://a.example/".to_string(), "http://b.example/x?y=1".to_string()];
    assert_eq!(decode(&encode(&urls)), urls);
    assert!(decode("not json").is_empty());
    assert_eq!(decode(&encode(&vec!["https://c.example/".into(); 150])).len(), 100);
    assert!(decode(&"x".repeat(70_000)).is_empty());
}

#[test]
fn the_pipe_name_is_short_ascii_for_any_folder() {
    let a = name_hash(Path::new(r"C:\Users\Özil Ünal\AppData\Roaming\com.ctbrowser\prod"));
    let b = name_hash(Path::new(r"C:\Users\other\AppData\Roaming\com.ctbrowser\prod"));
    assert_eq!(a.len(), 16);
    assert!(a.chars().all(|c| c.is_ascii_hexdigit()));
    assert_ne!(a, b);
    assert_eq!(a, name_hash(Path::new(r"C:\Users\Özil Ünal\AppData\Roaming\com.ctbrowser\prod")));
}

#[cfg(target_os = "linux")]
#[test]
fn a_later_start_hands_its_addresses_to_the_first() { /* tempdir data folder, XDG_RUNTIME_DIR unset in a child-free way: call socket_path on the tempdir; bind the first with the same listener code listen() uses (a test seam `serve_once(data) -> Vec<String>` on a thread); hand_over(data, ["https://a.example/"]) returns true; the thread got ["https://a.example/"] */ }

#[cfg(target_os = "linux")]
#[test]
fn a_socket_a_crashed_app_left_is_taken_over() { /* create the socket file with a UnixListener and drop it (no one listens); hand_over(data, [...]) returns false, and the socket file is gone or rebound by the caller */ }

#[cfg(target_os = "linux")]
#[test]
fn only_the_person_can_reach_the_socket() { /* after binding, the socket file's mode & 0o077 == 0 */ }
```

`name_hash(path: &Path) -> String` is the shared hash both names use. The Linux tests use a test seam so no Tauri app is needed; keep the seam `#[cfg(test)]`.

- [ ] **Step 2: Run them; they fail to compile (no `single` module)**

Run: `cd apps/desktop/src-tauri && cargo test -q single::`
Expected: error[E0425]/unresolved module `single`.

- [ ] **Step 3: Implement `single.rs`**

Windows: `listen` creates the pipe with `CreateNamedPipeW` and `FILE_FLAG_FIRST_PIPE_INSTANCE` (that flag decides who is first; no mutex), serves one client at a time in a loop (`ConnectNamedPipe`, read one line, disconnect, next instance). `hand_over` first tries to open the pipe as a client with `std::fs::OpenOptions::new().write(true)`; success means another app runs: write the line, return true. Linux: `hand_over` connects with `UnixStream::connect`; refused or missing means first: remove a stale file and return false; `listen` binds `UnixListener`, sets the file mode to 0600, accepts on a thread. Everything else (macOS): `hand_over` returns false, `listen` does nothing. Module comment says why macOS needs none (`RunEvent::Opened`).

- [ ] **Step 4: Run the unit tests; they pass**

Run: `cd apps/desktop/src-tauri && cargo test -q single::`
Expected: on the Mac the two platform-free tests pass; the Linux tests run in Task 6's VM and in CI.

- [ ] **Step 5: Wire it into `main.rs` `setup`, before `new_window`**

Order: `let data = core::folder(app.handle())?;` then `if single::hand_over(&data, &opened::from_args(&std::env::args().collect::<Vec<_>>())) { std::process::exit(0) }` then `single::listen(app.handle(), &data)`, then the existing `new_window`. Not on macOS (cfg). The e2e build keeps its own data folder per run, so runs never meet.

- [ ] **Step 6: Write the e2e mode `single`**

In `features.rs`: on macOS report `{"check":"single","pass":true,"skipped":"macos"}`. Elsewhere: note the tab count; start `std::env::current_exe()` with the argument `{base}/page.html?single` and the same `CT_DESKTOP_DATA`, without `CT_DESKTOP_CHECK`; `child_exited = poll for the child's exit within 20 s with status 0`; `opened = poll(a tab whose url ends with "?single")`; `count_plus_one = tab count == before + 1`; start it again with no argument: `exited_again` and `no_new_tab = tab count unchanged after 2 s`. `pass` is all five.

- [ ] **Step 7: Run on the Mac; then commit**

Run: `cd apps/desktop/src-tauri && cargo fmt --check && cargo clippy --all-targets --all-features -- -D warnings && cargo test -q`, then `CI=true CT_E2E_LOGS=<scratch> nice -n 10 tool/desktop_e2e.sh single opened quit`
Expected: all pass; `single` says `skipped: macos`.

```bash
git add apps/desktop/src-tauri/src/single.rs apps/desktop/src-tauri/src/main.rs apps/desktop/src-tauri/Cargo.toml apps/desktop/src-tauri/Cargo.lock apps/desktop/src-tauri/src/e2e/features.rs tool/desktop_e2e.sh
git commit -m "fix(desktop): one app at a time on Windows and Linux; a second start hands over its links"
```

The Linux and Windows runs of `single` happen in Task 6 (VM) and Task 7/8 (CI); their results go in the ledger.

---

### Task 2: MSIX manifest and its renderer

**Files:**
- Create: `apps/desktop/src-tauri/msix/AppxManifest.xml` (template with `{{NAME}}`, `{{PUBLISHER}}`, `{{PUBLISHER_DISPLAY}}`, `{{VERSION}}`)
- Create: `apps/desktop/src-tauri/msix/identity.json` — `{"name": "1382PTBILLIONJAYAGROUP.CTBrowser", "publisher": "CN=AD0EE839-9334-4472-ADA4-13297DF912A6", "publisherDisplayName": "PT BILLION JAYA GROUP"}`; the name is the likely reservation (BIShare's pattern) and is checked against Partner Center in Task 9 before any upload.
- Create: `tool/msix_manifest.py`, `tool/test_msix_manifest.py`
- Modify: `tool/check.sh` (desktop: `python3 -I tool/test_msix_manifest.py`)

**Interfaces:**
- Produces: `python3 tool/msix_manifest.py <version> <out-file>` writes the manifest; functions `msix_version(v: str) -> str` (`"1.0.0"` → `"1.0.0.0"`, raises `ValueError` for anything but three dot-separated numbers each 0–65535) and `render(version: str, identity: dict) -> str`.

- [ ] **Step 1: Write `tool/test_msix_manifest.py` (unittest, stdlib `xml.etree`)**

Tests: `test_version_has_four_parts` (`msix_version("1.0.0") == "1.0.0.0"`; `"1.0"`, `"1.0.0.1"`, `"a.b.c"`, `"70000.0.0"` raise); `test_identity_and_device_family` (rendered `Identity` Name/Publisher/Version/`ProcessorArchitecture="x64"`, `TargetDeviceFamily` `Windows.Desktop` `MinVersion="10.0.19041.0"`); `test_capabilities` (exactly `runFullTrust`, `internetClient`, `internetClientServer`, `privateNetworkClientServer`, device `webcam`, `microphone`); `test_protocols_only` (`uap:Protocol` names are `{"http","https"}`, no `FileTypeAssociation` anywhere); `test_alias_and_entry` (`Executable="ctbrowser.exe"`, `EntryPoint="Windows.FullTrustApplication"`, `uap5:AppExecutionAlias` `ctbrowser.exe`); `test_languages` (13 `Resource Language` entries: `en-us ar de es-419 fr hi id ja ko pt-br ru tr vi`).

- [ ] **Step 2: Run; it fails (no module)**

Run: `python3 -I tool/test_msix_manifest.py`
Expected: `ModuleNotFoundError: No module named 'msix_manifest'`.

- [ ] **Step 3: Write the template and `tool/msix_manifest.py`**

The execution alias lets a console (and the install tests) start the packaged app with arguments and environment. Visual elements: display name `CTBrowser`, description from the English Store short description, logos `Assets\Square44x44Logo.png`, `Square150x150Logo.png`, `Wide310x150Logo.png`, `StoreLogo.png`, background `transparent`.

- [ ] **Step 4: Run; it passes; add to `tool/check.sh desktop`; commit**

Run: `python3 -I tool/test_msix_manifest.py && tool/check.sh desktop`
Expected: OK; check passes.

```bash
git add apps/desktop/src-tauri/msix tool/msix_manifest.py tool/test_msix_manifest.py tool/check.sh
git commit -m "feat(desktop): MSIX manifest for the Microsoft Store, rendered with its version"
```

---

### Task 3: MSIX build script

**Files:**
- Create: `tool/build_msix.ps1`

**Interfaces:**
- Consumes: Task 2's `tool/msix_manifest.py`.
- Produces: `tool/build_msix.ps1 -Version 1.0.0 [-Test] [-Features e2e]` → prints `MSIX_STORE=<path>` (always) and `MSIX_TEST=<path>` (with `-Test`), and `size <bytes> <path>` per package.

- [ ] **Step 1: Write the script**

Steps: `npm ci` and `npm run build` in `apps/desktop`; `cargo tauri build --target x86_64-pc-windows-msvc --no-bundle --config '{"version":"<v>"}'` (plus `--features <f>` when given); a fresh folder `target/msix/<v>/pkg` with `ctbrowser.exe`, the rendered manifest and `Assets/` made from `icons/icon.png` with `System.Drawing` (44, 50, 150, 310×150 centered on transparent, 310; plus `.scale-200` doubles); `makeappx.exe` found under `${env:ProgramFiles(x86)}\Windows Kits\10\bin\*\x64\`; `makeappx pack /d pkg /p CTBrowser-<v>-x64-store.msix /o`; then the identity check: unzip the package's `AppxManifest.xml`, fail when its publisher is not the one in `identity.json`. With `-Test`: a self-signed code-signing certificate with subject = that publisher in `Cert:\CurrentUser\My` (made once, reused), `signtool sign /fd SHA256` on a copy named `-test.msix`; print its certificate's thumbprint so the test can trust it.

- [ ] **Step 2: Lint where possible on the Mac**

Run: `pwsh -NoProfile -Command '$null = [System.Management.Automation.Language.Parser]::ParseFile("tool/build_msix.ps1",[ref]$null,[ref]$e); $e.Count'` if `pwsh` exists, else skip and note it.
Expected: `0`.

- [ ] **Step 3: Commit (its run is Task 7)**

```bash
git add tool/build_msix.ps1
git commit -m "feat(desktop): build the Store MSIX and a self-signed test copy (tool/build_msix.ps1)"
```

---

### Task 4: Store release notes and submission script

**Files:**
- Create: `docs/marketing/msstore/whats-new.json` — `{"version": "1.0.0", "notes": {"en-us": "...", "ar": "...", ...13}}`, first text: the first Windows release in each language (from the Play 1.0.x release notes, Windows wording).
- Create: `tool/msstore_submit.py` (from BIShare's `store/msstore_submit.py`, CTBrowser paths), `tool/test_msstore_submit.py`
- Modify: `tool/check.sh` (desktop: the new test)

**Interfaces:**
- Produces: `python3 tool/msstore_submit.py <store.msix> --version <v> [--dry-run] [--no-commit]`; functions `notes_for(listing_langs: list[str], version: str, whats_new: dict) -> dict[str,str]` (raises `SystemExit` when `whats_new["version"] != version`, a language is missing, or a note is over 1500 characters) and `busy(status: str) -> bool` (BIShare's `BUSY` set).

- [ ] **Step 1: Write `tool/test_msstore_submit.py`** — `test_notes_need_this_version`, `test_every_store_language_has_notes`, `test_notes_have_a_limit` (1501 characters exits), `test_busy_statuses` (`"Certification"` busy, `"Published"` not), `test_whats_new_file_is_complete` (the real `whats-new.json` has 13 languages, none empty, none over 1500, no forbidden word).
- [ ] **Step 2: Run; it fails (no module)** — `python3 -I tool/test_msstore_submit.py` → `ModuleNotFoundError`.
- [ ] **Step 3: Write the script and the notes file.** Environment: `MSSTORE_TENANT_ID`, `MSSTORE_CLIENT_ID`, `MSSTORE_CLIENT_SECRET`, `MSSTORE_PRODUCT_ID`; behaviour as BIShare's (copy of the last published submission, packages replaced, notes set, commit, wait), with BIShare's refusal to replace a busy submission.
- [ ] **Step 4: Run; it passes; add to `tool/check.sh`; commit**

```bash
git add tool/msstore_submit.py tool/test_msstore_submit.py docs/marketing/msstore/whats-new.json tool/check.sh
git commit -m "feat(desktop): Microsoft Store submission script and release notes in 13 languages"
```

---

### Task 5: Microsoft Store listing

**Files:**
- Create: `docs/marketing/msstore/<lang>/` for the 13 languages: `title.txt` (≤ 100; "CTBrowser" plus the Play title's phrase), `short_description.txt` (≤ 100), `description.txt` (≤ 10 000), `features.txt` (one per line, ≤ 20 lines, each ≤ 200), `keywords.txt` (≤ 7, each ≤ 30 characters, ≤ 21 words)
- Create: `tool/msstore_listing.py` (fills an exported Partner Center listing CSV, BIShare's way), `tool/test_msstore_listing.py`
- Modify: `tool/check.sh`; `docs/marketing/msstore/README.md` (sources and rules, like app-store-listing.md)

**Interfaces:**
- Produces: `python3 tool/msstore_listing.py <exported.csv> <out.csv>`; `check(lang_dir) -> list[str]` (errors).

- [ ] **Step 1: Tests** — limits above; forbidden words; every language has the same number of feature lines as English; privacy and support URLs in the CSV columns; `test_csv_keeps_other_cells` with a small fixture CSV in the test.
- [ ] **Step 2: Run; fail** — `python3 -I tool/test_msstore_listing.py` → `ModuleNotFoundError`.
- [ ] **Step 3: Write the texts** from `docs/marketing/play/<locale>/full_description.txt` and the App Store texts: Windows wording (pages drawn by Microsoft Edge WebView2, Windows 10 and 11), no size number, no Android-only features (removeparam stays: the desktop has it; check each claim against the desktop app, docs/09). Then the script.
- [ ] **Step 4: Run; pass; commit**

```bash
git add docs/marketing/msstore tool/msstore_listing.py tool/test_msstore_listing.py tool/check.sh
git commit -m "feat(desktop): Microsoft Store listing in 13 languages and its CSV filler"
```

---

### Task 6: Snap and its install test (arm64, local VM)

**Files:**
- Create: `snap/snapcraft.yaml`, `snap/gui/ctbrowser.desktop`, `snap/gui/ctbrowser.png` (copied from `apps/desktop/src-tauri/icons/icon.png` at build time is not possible for `snap/gui`, so this one file is a copy of the existing icon: no new image, recorded as such)
- Create: `tool/snap_smoke.sh` (install test, runs inside a Linux machine with snapd), `tool/vm/linux/` (UTM Ubuntu 24.04 arm64 setup: cloud-init user-data without secrets, a README)
- Modify: `tool/check.sh` (desktop: `python3 -I tool/test_snapcraft.py`), create `tool/test_snapcraft.py`

**Interfaces:**
- Consumes: Task 1 (`single` mode).
- Produces: `CT_SNAP_FEATURES=e2e snapcraft pack --destructive-mode` builds an e2e snap for the test; without the variable, the release snap. `tool/snap_smoke.sh <snap-file>` prints one `CT_DESKTOP` line per mode and `SMOKE_DONE`.

- [ ] **Step 1: `tool/test_snapcraft.py`** (text checks, no YAML library): name, base, confinement, grade, license, `extensions: [gnome]`, plugs exactly `network network-bind home removable-media audio-playback audio-record camera browser-support desktop wayland x11 opengl`, the desktop file's MimeType exactly `x-scheme-handler/http;x-scheme-handler/https;`, `common-id: com.ctbrowser`, no `text/html`.
- [ ] **Step 2: Run; fail** — `python3 -I tool/test_snapcraft.py` → file not found.
- [ ] **Step 3: Write `snapcraft.yaml`** — parts `rust-toolchain` (BIShare's), `node` (Node 26 tarball like `tool/docker/linux-dev.Dockerfile`), `ctbrowser` (`plugin: nil`, `override-build`: `npm ci && npm run build` in `apps/desktop`, `cargo tauri build --no-bundle --config '{"version":"$VERSION"}' ${CT_SNAP_FEATURES:+--features $CT_SNAP_FEATURES}`, install the binary to `$CRAFT_PART_INSTALL/bin/ctbrowser`, `craftctl set version=$VERSION`). Summary and description from the English Microsoft Store texts (Task 5) with Linux wording.
- [ ] **Step 4: Run the test; pass; commit the files**
- [ ] **Step 5: Make the VM and build** — UTM Ubuntu 24.04 arm64 (owner rule: only our VM, named `ctb-linux`; its key outside the repository and outside the scratch folder: `~/.appstoreconnect/ctbrowser-stores/vm/`), `sudo snap install snapcraft --classic`, clone by archive (never the `.git`), `CT_SNAP_FEATURES=e2e VERSION=1.0.0 snapcraft pack --destructive-mode`.
- [ ] **Step 6: Install test** — `tool/snap_smoke.sh`: `sudo snap install --dangerous <snap>`; connect nothing by hand; run modes `opened downloads securedns adblock profiles single permission quit` with `CT_DESKTOP_CHECK` through `snap run ctbrowser` under the VM's own display (`DISPLAY`/Wayland of the VM session, never the owner's screen); the data folder must be under `~/snap/ctbrowser/`. Expected: every mode `"pass":true`; `permission` passes with camera and microphone disconnected (refused, no crash). If the web process does not start because of WebKit's sandbox, set `WEBKIT_DISABLE_SANDBOX_THIS_IS_DANGEROUS=1` in the app's `environment`, ledger a ruling, rerun.
- [ ] **Step 7: Release snap size** — `VERSION=1.0.0 snapcraft pack --destructive-mode` without features; record `ls -l` of the `.snap` next to the `.deb` (4,752,148 B arm64).
- [ ] **Step 8: Commit and ledger the results**

```bash
git add snap tool/snap_smoke.sh tool/vm/linux tool/test_snapcraft.py tool/check.sh
git commit -m "feat(desktop): Snap for the Snap Store (core24, gnome) and its install test"
```

---

### Task 7: Windows job in the release workflow

**Files:**
- Modify: `.github/workflows/desktop-release.yml`

**Interfaces:**
- Consumes: Tasks 2–4 (`tool/build_msix.ps1`, `tool/msstore_submit.py`).
- Produces: job `msstore` (tag: build the store MSIX, install test, submit with `--no-commit` unless the input `commit` is `yes`), job `windows` on manual runs (build both packages, install test, sizes in the summary).

- [ ] **Step 1: Write the jobs** — `runs-on: windows-2025`, Rust 1.99.1 with target `x86_64-pc-windows-msvc`, Node 26, tauri-cli 2.13.0 cached as `build` does; `tool/check.sh desktop` in Git Bash; `tool/build_msix.ps1 -Version <v> -Test -Features e2e` for the install test: trust the printed thumbprint in `Cert:\LocalMachine\TrustedPeople`, `Add-AppxPackage <test.msix>`, run the modes `opened downloads securedns profiles share single permission quit` through the execution alias `ctbrowser.exe` with `CT_DESKTOP_CHECK` and a fresh `CT_DESKTOP_DATA`, each with a 300 s limit, failing the job unless every line has `"pass":true`; then `-Version <v>` without features for the store package; artifact upload of both; on a tag, `environment: store`, `python tool/msstore_submit.py <store.msix> --version <v>` (`--no-commit` until the owner says the first automatic release may commit). Third-party actions pinned to a commit, `permissions: contents: read`.
- [ ] **Step 2: Validate the YAML locally** — `actionlint` if installed, else `ruby -ryaml -e 'YAML.load_file(".github/workflows/desktop-release.yml")'`; expected no error.
- [ ] **Step 3: Commit; push**
- [ ] **Step 4: BLOCKED ON OWNER — the billing lock lifted.** Then a manual run on `main` (`gh workflow run desktop-release.yml --ref main`), read every job; the `windows` job's install test must pass, including `single`. Fix, rerun, until green. Record the MSIX sizes against the MSI (4,993,024 B).

---

### Task 8: Snap jobs in the release workflow

**Files:**
- Modify: `.github/workflows/desktop-release.yml`

**Interfaces:**
- Consumes: Task 6 (`snap/snapcraft.yaml`, `tool/snap_smoke.sh`).
- Produces: jobs `snap` (matrix `ubuntu-24.04`, `ubuntu-24.04-arm`): manual run builds the e2e snap and the release snap, runs the install test under Xvfb, and on amd64 first runs `tool/check.sh desktop` and the main e2e modes (first amd64 run of the app); on a tag, `environment: store`, `snapcraft upload --release=edge` (stable only when the owner says so, through a manual input `stable: yes`).

- [ ] **Step 1: Write the jobs** (`sudo snap install snapcraft --classic`, `snapcraft pack --destructive-mode`, `SNAPCRAFT_STORE_CREDENTIALS` from the environment only on tags).
- [ ] **Step 2: Validate the YAML as in Task 7; commit; push**
- [ ] **Step 3: BLOCKED ON OWNER — billing.** A manual run; both architectures' install tests and the amd64 e2e modes must pass. Fix and rerun until green; record both snap sizes.

---

### Task 9: First submissions (with the owner)

**Files:**
- Modify: `apps/desktop/src-tauri/msix/identity.json` (the reserved name, if it differs)

- [ ] **Step 1: BLOCKED ON OWNER** — Partner Center: reserve "CTBrowser"; give the identity name and Store ID (Product identity page). Compare with `identity.json`; change and rerun Task 2's test if needed.
- [ ] **Step 2: BLOCKED ON OWNER** — the Entra values (`MSSTORE_TENANT_ID`, `MSSTORE_CLIENT_ID`, `MSSTORE_CLIENT_SECRET`, `MSSTORE_SELLER_ID`; a new client secret is fine, BIShare's is never replaced), `MSSTORE_PRODUCT_ID`; Snapcraft: register `ctbrowser`, run `snapcraft export-login --snaps ctbrowser --channels stable,edge --acls package_upload,package_release -`. Claude stores each with `gh secret set <NAME> --env store` reading from a file in `~/.appstoreconnect/ctbrowser-stores/` (0600), never echoing it, and deletes nothing of BIShare's.
- [ ] **Step 3: BLOCKED ON OWNER's word** — the first Store submission in Partner Center: free, all markets, age rating questionnaire, the listing CSV (export the template, `tool/msstore_listing.py`, import), screenshots (from the `windows` job's run or the Windows VM if it cannot give 1366×768), the store MSIX from Task 7's run. Claude fills it in the owner's Chrome only if the owner allows it; else hands over each value.
- [ ] **Step 4: BLOCKED ON OWNER's word** — the first snap upload to `edge` (`snapcraft upload --release=edge` with the CI artifact), the snapcraft.io listing screenshots and banner, then `stable` on the owner's word.

---

### Task 10: Records and docs

**Files:**
- Create: `docs/decisions/2026-12-26-msstore-snap.md` (what was decided and measured: approaches, rulings from the ledger, the WebKit sandbox outcome, sizes, the owner steps)
- Modify: `docs/08-timeline.md` (week 36 parts 2 and 3), `docs/09-*.md` §8.5 (packaging), `README.md` (stores, secrets and their renewal), `CHANGELOG.md`, `apps/desktop/README.md` (mode `single`, `tool/build_msix.ps1`, the snap)

- [ ] **Step 1: Write them**; `tool/check.sh docs` passes.
- [ ] **Step 2: Commit; secret scan prints 0; push**

```bash
git add docs README.md CHANGELOG.md apps/desktop/README.md
git commit -m "docs: Microsoft Store and Snap Store packaging, decisions and sizes"
```
