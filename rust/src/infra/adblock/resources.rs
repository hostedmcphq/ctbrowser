//! uBlock Origin scriptlets and redirect resources, built by tool/make_resources.mjs from a
//! pinned uBO release (ADR-15). Parsed once, then handed to every engine that gets installed.

use std::sync::OnceLock;

use adblock::resources::{PermissionMask, Resource};
use base64::engine::general_purpose::STANDARD;
use base64::Engine as _;
use serde_json::Value;

const RESOURCES_JSON: &str = include_str!("../../../assets/resources.json");

/// Permission bit of uBO's `requiresTrust` scriptlets; FilterService grants it to uBO's own
/// lists only, as uBO does.
pub const TRUSTED: PermissionMask = PermissionMask::from_bits(1);

pub fn resources() -> &'static [Resource] {
    static PARSED: OnceLock<Vec<Resource>> = OnceLock::new();
    PARSED.get_or_init(|| {
        let items: Vec<Value> =
            serde_json::from_str(RESOURCES_JSON).expect("rust/assets/resources.json is valid");
        items.into_iter().map(decode).collect()
    })
}

/// Scriptlets come as plain `text`, redirects as base64 `content`, which is what `Resource` wants.
fn decode(mut item: Value) -> Resource {
    if let Some(Value::String(text)) = item.as_object_mut().and_then(|o| o.remove("text")) {
        item["content"] = Value::String(STANDARD.encode(text));
    }
    serde_json::from_value(item).expect("rust/assets/resources.json entries are resources")
}

/// True for the lists whose `+js(trusted-...)` rules may run.
pub fn is_trusted_list(id: &str) -> bool {
    id.starts_with("ublock-")
}
