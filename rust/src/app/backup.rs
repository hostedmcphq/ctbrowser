//! Backup and restore (docs/09 §11.5): what the person set up, in one file locked with a password.
//! Shared data (settings, filters, scripts) and the active profile's bookmarks, reading list and
//! site settings. History, tabs, cookies and downloads are not in it.
//!
//! A restore adds to what is there: settings and a site's settings are replaced, everything else
//! is put beside what the device has, so restoring twice changes nothing.

use serde_json::{json, Value};

use super::AppContext;
use crate::domain::error::{DomainError, Result};
use crate::domain::model::SiteSettings;
use crate::domain::seal;

/// Settings that say what happened on a device, not what the person chose.
const DEVICE_ONLY: [&str; 2] = ["onboarding_done", "rate_card_done"];

/// The text of a backup file locked with `password`.
pub fn create(c: &AppContext, password: &str, rounds: u32) -> Result<String> {
    if password.trim().is_empty() {
        return Err(DomainError::InvalidInput("password".into()));
    }
    let profile = c.profile();
    // Values, not structs of their own: the core already carries the code that reads and writes
    // them, and a derived struct made the library 27 KB larger.
    let mut settings = serde_json::to_value(c.settings.get())?;
    if let Some(map) = settings.as_object_mut() {
        map.retain(|k, _| !DEVICE_ONLY.contains(&k.as_str()));
    }
    let lists: Vec<Value> = c
        .filters
        .list()?
        .into_iter()
        .map(|l| {
            // An address only for a list the person added.
            let url = (!l.builtin).then_some(l.url);
            json!({ "id": l.id, "url": url, "enabled": l.enabled })
        })
        .collect();
    let scripts: Vec<Value> = c
        .scripts
        .list()?
        .into_iter()
        .map(|s| json!({ "source": s.source, "enabled": s.enabled }))
        .collect();
    let reading_list: Vec<Value> = profile
        .bookmarks
        .reading_list()?
        .into_iter()
        .filter_map(|n| Some(json!({ "url": n.url?, "title": n.title, "unread": n.unread })))
        .collect();
    let backup = json!({
        "settings": settings,
        "my_filters": c.my_filters.get()?.text,
        "lists": lists,
        "scripts": scripts,
        "sites": profile.sites.list(),
        "bookmarks": profile.bookmarks.export_html()?,
        "reading_list": reading_list,
    });
    Ok(seal::seal(&backup.to_string(), password, rounds))
}

/// Puts back what `file` holds. Nothing changes when the password is not its own. An entry that
/// this version refuses is left out, the rest is restored.
pub fn restore(c: &AppContext, file: &str, password: &str) -> Result<()> {
    let mut backup: Value = seal::open(file, password)
        .and_then(|text| serde_json::from_str(&text).ok())
        .ok_or_else(|| DomainError::InvalidInput("not this password's backup".into()))?;

    for list in items(&backup, "lists") {
        let id = match list["url"].as_str() {
            Some(url) => c.filters.add_custom(url).map(|l| l.id),
            None => Ok(text(list, "id").to_string()),
        };
        let _ = id.and_then(|id| c.filters.set_enabled(&id, list["enabled"] == true));
    }
    if let Value::Object(fields) = backup["settings"].take() {
        c.settings.restore(fields)?;
    }
    let settings = c.settings.get();
    c.adblock.set_enabled(settings.adblock, settings.cosmetic);

    let mut mine = c.my_filters.get()?.text;
    let there: std::collections::HashSet<String> = mine.lines().map(str::to_string).collect();
    for line in text(&backup, "my_filters").lines() {
        if !there.contains(line) {
            if !mine.is_empty() && !mine.ends_with('\n') {
                mine.push('\n');
            }
            mine.push_str(line);
        }
    }
    let _ = c.my_filters.set(&mine);

    let have = c.scripts.list()?;
    for script in items(&backup, "scripts") {
        let source = text(script, "source");
        if !have.iter().any(|s| s.source == source) {
            let _ = c
                .scripts
                .save_as(None, source, Some(script["enabled"] == true));
        }
    }

    let profile = c.profile();
    for site in items(&backup, "sites") {
        if let Ok(site) = serde_json::from_value::<SiteSettings>(site.clone()) {
            let _ = profile.sites.put(site);
        }
    }
    c.adblock
        .set_allowlist(profile.sites.disabled().into_iter().collect());

    profile.bookmarks.import_html(text(&backup, "bookmarks"))?;
    let reading = profile.bookmarks.reading_list()?;
    // Oldest first: each one goes to the top of the list.
    for page in items(&backup, "reading_list").iter().rev() {
        let url = text(page, "url");
        if reading.iter().any(|n| n.url.as_deref() == Some(url)) {
            continue;
        }
        if let Ok(node) = profile
            .bookmarks
            .add_to_reading_list(url, text(page, "title"))
        {
            profile
                .bookmarks
                .set_read(node.id, page["unread"] == false)?;
        }
    }
    Ok(())
}

/// A part of the file, empty when an older or newer version left it out.
fn items<'a>(part: &'a Value, name: &str) -> &'a [Value] {
    part[name].as_array().map_or(&[], Vec::as_slice)
}

fn text<'a>(part: &'a Value, name: &str) -> &'a str {
    part[name].as_str().unwrap_or_default()
}
