//! The part of ct_core the Windows engine uses, with the real signatures (rust/src/api/adblock.rs,
//! rust/src/domain/model.rs).
pub mod domain {
    pub mod model {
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
    }
}
pub mod api {
    pub mod adblock {
        use crate::domain::model::{RequestInfo, Verdict};
        pub fn check_request(_req: RequestInfo) -> Verdict {
            Verdict::Allow
        }
    }
}
