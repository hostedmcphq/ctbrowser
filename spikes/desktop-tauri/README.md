# Desktop Tauri spike (throwaway)

Gate G-DESKTOP of ADR-31 (`docs/decisions/2026-12-07-desktop-tauri.md` §4, plan
`docs/superpowers/plans/2026-12-07-desktop-tauri.md`). Not shipped and not in `tool/check.sh`; the
product app will live in `apps/desktop`.

```
cd spikes/desktop-tauri/src-tauri
cargo run                      # the window: chrome on top, a webview per tab
CT_SPIKE=chrome cargo run -q   # the chrome reaches ct_call and opens a tab
CT_SPIKE=ipc cargo run -q      # a page's attempt at the app's IPC is refused
```

Each check prints `CT_SPIKE {json}` with `"pass"` and exits 0 when it passes. A local fixture
server (`src/fixture.rs`) writes down every request that reaches it; a blocked request is one that
never arrives. The core runs on a fresh temporary folder with My filters `/ads728x90.`.
