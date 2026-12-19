use super::dto::{ctx, CtError};
use crate::domain::model::BookmarkNode;

/// `parent_id = None` is the root folder.
pub fn list_children(parent_id: Option<i64>) -> Result<Vec<BookmarkNode>, CtError> {
    Ok(ctx()?.profile().bookmarks.children(parent_id)?)
}

pub fn add_bookmark(
    parent_id: Option<i64>,
    url: String,
    title: String,
) -> Result<BookmarkNode, CtError> {
    Ok(ctx()?
        .profile()
        .bookmarks
        .add_bookmark(parent_id, &url, &title)?)
}

pub fn add_folder(parent_id: Option<i64>, title: String) -> Result<BookmarkNode, CtError> {
    Ok(ctx()?.profile().bookmarks.add_folder(parent_id, &title)?)
}

pub fn update_bookmark(id: i64, title: String, url: Option<String>) -> Result<(), CtError> {
    Ok(ctx()?
        .profile()
        .bookmarks
        .update(id, &title, url.as_deref())?)
}

pub fn move_bookmark(id: i64, new_parent: Option<i64>, new_index: u32) -> Result<(), CtError> {
    Ok(ctx()?
        .profile()
        .bookmarks
        .move_to(id, new_parent, new_index)?)
}

pub fn delete_bookmark(id: i64) -> Result<(), CtError> {
    Ok(ctx()?.profile().bookmarks.delete(id)?)
}

pub fn is_bookmarked(url: String) -> bool {
    ctx()
        .map(|c| c.profile().bookmarks.is_bookmarked(&url))
        .unwrap_or(false)
}

/// The bookmark for this page, if there is one (omnibox star → edit).
pub fn find_bookmark(url: String) -> Result<Option<BookmarkNode>, CtError> {
    Ok(ctx()?.profile().bookmarks.find(&url)?)
}

/// All folders, root included; the root has `parent_id = None`.
pub fn list_folders() -> Result<Vec<BookmarkNode>, CtError> {
    Ok(ctx()?.profile().bookmarks.folders()?)
}

/// Reading list (docs/03 §6.5): made on first use; a URL bookmarked elsewhere is refused.
pub fn add_to_reading_list(url: String, title: String) -> Result<BookmarkNode, CtError> {
    Ok(ctx()?
        .profile()
        .bookmarks
        .add_to_reading_list(&url, &title)?)
}

/// Unread first, then newest.
pub fn list_reading_list() -> Result<Vec<BookmarkNode>, CtError> {
    Ok(ctx()?.profile().bookmarks.reading_list()?)
}

pub fn set_read(id: i64, read: bool) -> Result<(), CtError> {
    Ok(ctx()?.profile().bookmarks.set_read(id, read)?)
}

pub fn export_html() -> Result<String, CtError> {
    Ok(ctx()?.profile().bookmarks.export_html()?)
}

pub fn import_html(html: String) -> Result<u32, CtError> {
    Ok(ctx()?.profile().bookmarks.import_html(&html)?)
}
