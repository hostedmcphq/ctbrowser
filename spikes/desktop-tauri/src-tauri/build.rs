fn main() {
    // App commands get permissions of their own, so only the chrome capability can call them.
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(
        tauri_build::AppManifest::new().commands(&["ct_call", "open_tab", "activate_tab", "close_tab"]),
    ))
    .expect("tauri build");
}
