//! The part of ct_core the Windows engine and pagekit use, with the real signatures
//! (rust/src/api/adblock.rs, rust/src/domain/model.rs).
pub mod app {
    pub mod adblock {
        pub fn procedural_runner() -> String {
            String::new()
        }
    }
}
pub mod domain {
    pub mod url {
        pub fn registrable_domain(_url_or_host: &str) -> Option<String> {
            None
        }
    }
    pub mod model {
        pub const MAIN_PROFILE: &str = "main";
        /// The settings fields the Windows build reads.
        #[derive(Default)]
        pub struct Settings {
            pub secure_dns: String,
            pub secure_dns_strict: bool,
            pub trending: bool,
            pub https_first: bool,
            pub do_not_track: bool,
            pub gpc: bool,
            pub block_webrtc: bool,
        }
        #[derive(Default)]
        pub struct DisplayUrl {
            pub sub: String,
            pub domain: String,
            pub rest: String,
            pub secure: bool,
        }
        pub struct RequestInfo {
            pub url: String,
            pub source_url: String,
            pub is_main_frame: bool,
            pub accept: Option<String>,
            pub tab_id: u32,
        }
        pub enum Verdict {
            Allow,
            Block,
            Redirect { data_url: String },
            Rewrite { url: String },
        }
        #[derive(Default, serde::Serialize)]
        pub struct CosmeticPayload {
            pub css: String,
            pub script: String,
            pub generichide: bool,
        }
        impl CosmeticPayload {
            pub fn is_empty(&self) -> bool {
                self.css.is_empty() && self.script.is_empty()
            }
        }
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum SitePermission {
            Javascript,
            Popups,
            ThirdPartyCookies,
            Sound,
            Camera,
            Microphone,
            Location,
            ProtectedMedia,
            Images,
        }
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
        pub enum PermissionState {
            #[default]
            Default,
            Allow,
            Block,
        }
    }
}
pub mod api {
    /// The person's own scripts (rust/src/api/scripts.rs).
    pub mod scripts {
        pub fn for_url(_url: String) -> Result<Vec<String>, String> {
            Ok(Vec::new())
        }
    }
    /// Site settings (rust/src/api/sites.rs).
    pub mod sites {
        use crate::domain::model::{PermissionState, SitePermission};
        pub fn site_permission(_url: String, _permission: SitePermission) -> PermissionState {
            PermissionState::Default
        }
        /// A site's row, as far as the desktop reads it.
        pub struct SiteSettings {
            pub user_agent: String,
        }
        pub fn get_site_settings(_url_or_host: String) -> Result<SiteSettings, String> {
            Err(String::new())
        }
        pub fn user_agent_presets() -> serde_json::Value {
            serde_json::Value::Null
        }
        pub fn set_site_permission(
            _url_or_host: String,
            _permission: SitePermission,
            _state: PermissionState,
        ) -> Result<(), String> {
            Ok(())
        }
    }
    /// The omnibox calls the suggestions make, with the real shapes.
    pub mod omnibox {
        pub fn suggest_request_url(_text: String) -> Option<String> {
            None
        }
        pub fn parse_remote_suggestions(_body: String) -> Vec<String> {
            Vec::new()
        }
        pub fn display_url(_url: String) -> crate::domain::model::DisplayUrl {
            crate::domain::model::DisplayUrl::default()
        }
    }
    /// The settings, with the real call's shape.
    pub mod settings {
        pub use crate::domain::model::Settings;
        pub fn get_settings() -> Result<Settings, String> {
            Err(String::new())
        }
    }
    pub mod adblock {
        use crate::domain::model::{CosmeticPayload, RequestInfo, Verdict};
        pub fn check_request(_req: RequestInfo) -> Verdict {
            Verdict::Allow
        }
        pub fn check_navigation(_url: String) -> Verdict {
            Verdict::Allow
        }
        pub fn cosmetic_for_url(_url: String) -> CosmeticPayload {
            CosmeticPayload::default()
        }
        pub fn host_script(_url: String) -> String {
            String::new()
        }
        pub fn hidden_selectors(_url: String, _classes: Vec<String>, _ids: Vec<String>) -> String {
            String::new()
        }
        pub fn is_site_enabled(_url_or_host: String) -> bool {
            true
        }
    }
}
