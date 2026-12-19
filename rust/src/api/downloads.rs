use super::dto::{ctx, CtError};
use crate::domain::model::{DownloadRecord, DownloadStatus};

pub fn suggest_file_name(
    url: String,
    content_disposition: Option<String>,
    mime: Option<String>,
) -> String {
    crate::app::downloads::suggest_file_name(&url, content_disposition.as_deref(), mime.as_deref())
}

pub fn create_download(
    url: String,
    file_name: String,
    mime: Option<String>,
    system_id: Option<i64>,
    incognito: bool,
    profile: Option<String>,
) -> Result<DownloadRecord, CtError> {
    Ok(ctx()?.with_downloads(profile.as_deref(), |d| {
        d.create(&url, &file_name, mime.as_deref(), system_id, incognito)
    })?)
}

pub fn update_download_status(
    id: i64,
    status: DownloadStatus,
    total: Option<i64>,
    local_uri: Option<String>,
    profile: Option<String>,
) -> Result<(), CtError> {
    Ok(ctx()?.with_downloads(profile.as_deref(), |d| {
        d.update_status(id, status, total, local_uri.as_deref())
    })?)
}

pub fn rename_download(id: i64, file_name: String, profile: Option<String>) -> Result<(), CtError> {
    Ok(ctx()?.with_downloads(profile.as_deref(), |d| d.rename(id, &file_name))?)
}

pub fn list_downloads(profile: Option<String>) -> Result<Vec<DownloadRecord>, CtError> {
    Ok(ctx()?.with_downloads(profile.as_deref(), |d| d.list())?)
}

pub fn delete_download(id: i64) -> Result<(), CtError> {
    Ok(ctx()?.profile().downloads.delete(id)?)
}
