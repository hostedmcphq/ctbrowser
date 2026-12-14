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
) -> Result<DownloadRecord, CtError> {
    Ok(ctx()?
        .downloads
        .create(&url, &file_name, mime.as_deref(), system_id, incognito)?)
}

pub fn update_download_status(
    id: i64,
    status: DownloadStatus,
    total: Option<i64>,
    local_uri: Option<String>,
) -> Result<(), CtError> {
    Ok(ctx()?
        .downloads
        .update_status(id, status, total, local_uri.as_deref())?)
}

pub fn rename_download(id: i64, file_name: String) -> Result<(), CtError> {
    Ok(ctx()?.downloads.rename(id, &file_name)?)
}

pub fn list_downloads() -> Result<Vec<DownloadRecord>, CtError> {
    Ok(ctx()?.downloads.list()?)
}

pub fn delete_download(id: i64) -> Result<(), CtError> {
    Ok(ctx()?.downloads.delete(id)?)
}
