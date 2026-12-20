//! Backup and restore (docs/09 §11.5): what the person set up, in one file locked with a password.
//! Shared data (settings, filters, scripts) and the active profile's bookmarks, reading list and
//! site settings. History, tabs, cookies and downloads are not in it.
//!
//! A restore adds to what is there: settings and a site's settings are replaced, everything else
//! is put beside what the device has, so restoring twice changes nothing.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::AppContext;
use crate::domain::error::{DomainError, Result};
use crate::domain::model::SiteSettings;
use crate::domain::seal;

/// Settings that say what happened on a device, not what the person chose.
const DEVICE_ONLY: [&str; 2] = ["onboarding_done", "rate_card_done"];

/// Every part has a default, so a file of an older or newer version still gives what it holds.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Backup {
    settings: Map<String, Value>,
    my_filters: String,
    lists: Vec<List>,
    scripts: Vec<Script>,
    sites: Vec<Value>,
    bookmarks: String,
    reading_list: Vec<Reading>,
}

#[derive(Serialize, Deserialize)]
struct List {
    id: String,
    /// Only for a list the person added.
    url: Option<String>,
    enabled: bool,
}

#[derive(Serialize, Deserialize)]
struct Script {
    source: String,
    enabled: bool,
}

#[derive(Serialize, Deserialize)]
struct Reading {
    url: String,
    title: String,
    unread: bool,
}

/// The text of a backup file locked with `password`.
pub fn create(c: &AppContext, password: &str, rounds: u32) -> Result<String> {
    if password.trim().is_empty() {
        return Err(DomainError::InvalidInput("password".into()));
    }
    let profile = c.profile();
    let mut settings = match serde_json::to_value(c.settings.get())? {
        Value::Object(map) => map,
        _ => Map::new(),
    };
    settings.retain(|k, _| !DEVICE_ONLY.contains(&k.as_str()));
    let backup = Backup {
        settings,
        my_filters: c.my_filters.get()?.text,
        lists: c
            .filters
            .list()?
            .into_iter()
            .map(|l| List {
                url: (!l.builtin).then_some(l.url),
                id: l.id,
                enabled: l.enabled,
            })
            .collect(),
        scripts: c
            .scripts
            .list()?
            .into_iter()
            .map(|s| Script {
                source: s.source,
                enabled: s.enabled,
            })
            .collect(),
        sites: profile
            .sites
            .list()
            .iter()
            .map(serde_json::to_value)
            .collect::<std::result::Result<_, _>>()?,
        bookmarks: profile.bookmarks.export_html()?,
        reading_list: profile
            .bookmarks
            .reading_list()?
            .into_iter()
            .filter_map(|n| {
                Some(Reading {
                    url: n.url?,
                    title: n.title,
                    unread: n.unread,
                })
            })
            .collect(),
    };
    Ok(seal::seal(
        &serde_json::to_string(&backup)?,
        password,
        rounds,
    ))
}

/// Puts back what `file` holds. Nothing changes when the password is not its own. An entry that
/// this version refuses is left out, the rest is restored.
pub fn restore(c: &AppContext, file: &str, password: &str) -> Result<()> {
    let backup: Backup = seal::open(file, password)
        .and_then(|text| serde_json::from_str(&text).ok())
        .ok_or_else(|| DomainError::InvalidInput("not this password's backup".into()))?;

    for list in &backup.lists {
        let id = match &list.url {
            Some(url) => c.filters.add_custom(url).map(|l| l.id),
            None => Ok(list.id.clone()),
        };
        let _ = id.and_then(|id| c.filters.set_enabled(&id, list.enabled));
    }
    c.settings.restore(backup.settings)?;
    let settings = c.settings.get();
    c.adblock.set_enabled(settings.adblock, settings.cosmetic);

    let mut mine = c.my_filters.get()?.text;
    let there: std::collections::HashSet<String> = mine.lines().map(str::to_string).collect();
    for line in backup.my_filters.lines() {
        if !there.contains(line) {
            if !mine.is_empty() && !mine.ends_with('\n') {
                mine.push('\n');
            }
            mine.push_str(line);
        }
    }
    let _ = c.my_filters.set(&mine);

    let have = c.scripts.list()?;
    for script in &backup.scripts {
        if !have.iter().any(|s| s.source == script.source) {
            let _ = c
                .scripts
                .save_as(None, &script.source, Some(script.enabled));
        }
    }

    let profile = c.profile();
    for site in backup.sites {
        if let Ok(site) = serde_json::from_value::<SiteSettings>(site) {
            let _ = profile.sites.put(site);
        }
    }
    c.adblock
        .set_allowlist(profile.sites.disabled().into_iter().collect());

    profile.bookmarks.import_html(&backup.bookmarks)?;
    let reading = profile.bookmarks.reading_list()?;
    // Oldest first: each one goes to the top of the list.
    for page in backup.reading_list.iter().rev() {
        if reading
            .iter()
            .any(|n| n.url.as_deref() == Some(page.url.as_str()))
        {
            continue;
        }
        if let Ok(node) = profile
            .bookmarks
            .add_to_reading_list(&page.url, &page.title)
        {
            profile.bookmarks.set_read(node.id, !page.unread)?;
        }
    }
    Ok(())
}
