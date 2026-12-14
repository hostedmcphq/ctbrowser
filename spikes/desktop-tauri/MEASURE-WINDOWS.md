# Measuring gate G-DESKTOP on Windows

The Windows engine (`src-tauri/src/engine/windows.rs`, WebView2 `WebResourceRequested` through the
core's `check_request`) is type-checked from the Mac (`wincheck/`, `cargo check --target
x86_64-pc-windows-msvc`), but it has not run yet. The numbers need a Windows 10 1809+ or 11 machine.

## Once, on the Windows machine

1. Install Rust (rustup, MSVC toolchain), the Visual Studio Build Tools with "Desktop development
   with C++", and the WebView2 Runtime (already on Windows 11).
2. `cargo install tauri-cli --version "^2" --locked`
3. Copy this repository over (the branch is not pushed; a zip of the folder is enough).

## The runs (PowerShell, in `spikes\desktop-tauri\src-tauri`)

```
cargo build --release
$env:CT_SPIKE="block";    .\target\release\ct-desktop-spike.exe   # gate 1, run 3 times
$env:CT_SPIKE="ipc";      .\target\release\ct-desktop-spike.exe   # a page's IPC is refused
$env:CT_SPIKE="ram";      .\target\release\ct-desktop-spike.exe   # gate 3, twice
$env:CT_SPIKE="baseline"; .\target\release\ct-desktop-spike.exe   # gate 3, twice
$env:CT_SPIKE="measure";  .\target\release\ct-desktop-spike.exe   # gates 2 and 4, cookies, resize
cargo tauri build --bundles msi                                    # gate 5
```

Each run prints `CT_SPIKE {json}` lines. Save them all, with the MSI size, as
`results\windows.json` (the shape of `results\macos.json`).

Memory on Windows: the measure code sums processes named `msedgewebview2` from `ps`, which Windows
does not have. Before the `ram` and `baseline` runs, replace `rss_kb` and `footprint_kb` in
`src-tauri/src/measure.rs` with the private working set of this app plus its `msedgewebview2.exe`
child processes (Task Manager "Memory" column, or `Get-Process msedgewebview2,ct-desktop-spike |
Measure-Object PrivateMemorySize64 -Sum`), taken the same way before and after the ten tabs.
