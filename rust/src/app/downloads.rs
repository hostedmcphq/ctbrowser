//! Download records and file names (docs/04 §8). The transfer itself is Android's
//! DownloadManager (ADR-09).

use std::sync::Arc;

use crate::domain::error::{DomainError, Result};
use crate::domain::model::{DownloadRecord, DownloadStatus};
use crate::domain::ports::{DownloadRepo, NewDownload};
use crate::domain::time::now_ms;

const MAX_NAME: usize = 120;

pub struct DownloadService {
    repo: Arc<dyn DownloadRepo>,
}

impl DownloadService {
    pub fn new(repo: Arc<dyn DownloadRepo>) -> Self {
        DownloadService { repo }
    }

    pub fn create(
        &self,
        url: &str,
        file_name: &str,
        mime: Option<&str>,
        system_id: Option<i64>,
        incognito: bool,
    ) -> Result<DownloadRecord> {
        self.repo.create(&NewDownload {
            url,
            file_name: &sanitize(file_name),
            mime_type: mime,
            system_id,
            incognito,
            now: now_ms(),
        })
    }

    pub fn update_status(
        &self,
        id: i64,
        status: DownloadStatus,
        total: Option<i64>,
        local_uri: Option<&str>,
    ) -> Result<()> {
        self.repo
            .update_status(id, status, total, local_uri, now_ms())
    }

    /// Records the name the file got on disk, cleaned like a new download's name.
    pub fn rename(&self, id: i64, file_name: &str) -> Result<()> {
        let name = sanitize(file_name);
        if name.is_empty() || name == "_" {
            return Err(DomainError::InvalidInput("empty file name".into()));
        }
        self.repo.rename(id, &name)
    }

    pub fn list(&self) -> Result<Vec<DownloadRecord>> {
        self.repo.list()
    }

    pub fn delete(&self, id: i64) -> Result<()> {
        self.repo.delete(id)
    }
}

/// `Content-Disposition` (`filename*=` RFC 5987, then `filename=`), else the last URL path
/// segment, else `download` plus an extension from the MIME type.
pub fn suggest_file_name(
    url: &str,
    content_disposition: Option<&str>,
    mime: Option<&str>,
) -> String {
    let from_header = content_disposition.and_then(|cd| {
        let star = param(cd, "filename*").and_then(|v| {
            let (_charset, rest) = v.split_once('\'')?;
            let (_lang, encoded) = rest.split_once('\'')?;
            Some(percent_decode(encoded))
        });
        star.or_else(|| param(cd, "filename").map(|v| percent_decode(&v)))
    });
    let from_url = || {
        let path = url.split(['?', '#']).next()?.split_once("://")?.1;
        let (_, path) = path.split_once('/')?;
        let last = path.rsplit('/').next()?;
        (!last.is_empty()).then(|| percent_decode(last))
    };
    let name = from_header.or_else(from_url).unwrap_or_default();
    let mut name = sanitize(&name);
    if name.is_empty() || name == "_" {
        name = "download".into();
    }
    if !name.contains('.') {
        if let Some(ext) = mime.and_then(extension_for) {
            name.push('.');
            name.push_str(ext);
        }
    }
    name
}

fn param(header: &str, key: &str) -> Option<String> {
    header.split(';').find_map(|part| {
        let (k, v) = part.trim().split_once('=')?;
        k.trim()
            .eq_ignore_ascii_case(key)
            .then(|| v.trim().trim_matches('"').to_string())
    })
}

fn percent_decode(s: &str) -> String {
    percent_encoding::percent_decode_str(s)
        .decode_utf8_lossy()
        .into_owned()
}

fn sanitize(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| {
            if c.is_control() || "/\\:*?\"<>|".contains(c) {
                '_'
            } else {
                c
            }
        })
        .collect();
    let cleaned = cleaned.trim().trim_start_matches('.').to_string();
    if cleaned.chars().count() <= MAX_NAME {
        return cleaned;
    }
    // Keep the extension when shortening.
    let (stem, ext) = match cleaned.rsplit_once('.') {
        Some((s, e)) if e.len() <= 10 => (s.to_string(), format!(".{e}")),
        _ => (cleaned.clone(), String::new()),
    };
    let keep = MAX_NAME.saturating_sub(ext.chars().count());
    stem.chars().take(keep).collect::<String>() + &ext
}

fn extension_for(mime: &str) -> Option<&'static str> {
    Some(match mime.split(';').next()?.trim() {
        "application/pdf" => "pdf",
        "application/zip" => "zip",
        "application/vnd.android.package-archive" => "apk",
        "image/jpeg" => "jpg",
        "image/png" => "png",
        "image/gif" => "gif",
        "image/webp" => "webp",
        "video/mp4" => "mp4",
        "audio/mpeg" => "mp3",
        "text/plain" => "txt",
        "text/html" => "html",
        "application/json" => "json",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::suggest_file_name as name;

    #[test]
    fn header_then_url_then_mime() {
        assert_eq!(
            name(
                "https://a.com/x",
                Some("attachment; filename*=UTF-8''Laporan%20Q3.pdf; filename=\"r.pdf\""),
                None
            ),
            "Laporan Q3.pdf"
        );
        assert_eq!(
            name(
                "https://a.com/x",
                Some("attachment; filename=\"report.pdf\""),
                None
            ),
            "report.pdf"
        );
        assert_eq!(
            name("https://a.com/files/my%20doc.docx?token=1", None, None),
            "my doc.docx"
        );
        assert_eq!(
            name("https://a.com/", None, Some("application/pdf")),
            "download.pdf"
        );
        assert_eq!(
            name("https://a.com/get", None, Some("image/png")),
            "get.png"
        );
    }

    #[test]
    fn keeps_reserved_characters() {
        assert_eq!(
            name(
                "https://a.com/x",
                Some("attachment; filename*=UTF-8''A%26B%3D1%2B2.txt"),
                None
            ),
            "A&B=1+2.txt"
        );
    }

    #[test]
    fn strips_path_tricks() {
        assert_eq!(
            name(
                "https://a.com/x",
                Some("attachment; filename=\"../../etc/passwd\""),
                None
            ),
            "_.._etc_passwd"
        );
        assert_eq!(
            name(
                "https://a.com/x",
                Some("attachment; filename=\"a<b>|c.txt\""),
                None
            ),
            "a_b__c.txt"
        );
        let long = format!("{}.pdf", "x".repeat(300));
        let n = name(
            "https://a.com/x",
            Some(&format!("attachment; filename=\"{long}\"")),
            None,
        );
        assert_eq!(n.chars().count(), 120);
        assert!(n.ends_with(".pdf"));
    }
}
