//! Bookmark tree, the in-memory URL set behind the omnibox star, Netscape import/export
//! (docs/04 §6), and the Reading list: a folder under the root made on first use and kept out of
//! the tree, the star and the export (docs/02 §2.3, docs/03 §6.5).

use std::collections::HashSet;
use std::sync::Arc;

use parking_lot::RwLock;

use crate::domain::error::{DomainError, Result};
use crate::domain::model::BookmarkNode;
use crate::domain::ports::BookmarkRepo;
use crate::domain::time::now_ms;
use crate::domain::url::normalize;

pub const ROOT_ID: i64 = 1;
/// The folder's stored name; the app shows its own translated title.
const READING_LIST_TITLE: &str = "Reading list";

pub struct BookmarkService {
    repo: Arc<dyn BookmarkRepo>,
    urls: RwLock<HashSet<String>>,
    reading: RwLock<Option<i64>>,
}

impl BookmarkService {
    pub fn new(repo: Arc<dyn BookmarkRepo>) -> Result<Self> {
        let reading = repo.reading_list_folder(None)?;
        let urls = repo.all_urls(reading)?.into_iter().collect();
        Ok(BookmarkService {
            repo,
            urls: RwLock::new(urls),
            reading: RwLock::new(reading),
        })
    }

    fn reload(&self) -> Result<()> {
        let reading = self.repo.reading_list_folder(None)?;
        *self.reading.write() = reading;
        *self.urls.write() = self.repo.all_urls(reading)?.into_iter().collect();
        Ok(())
    }

    fn reading_id(&self) -> Option<i64> {
        *self.reading.read()
    }

    /// The Reading list never shows as a folder of the tree.
    pub fn children(&self, parent_id: Option<i64>) -> Result<Vec<BookmarkNode>> {
        let reading = self.reading_id();
        let mut out = self.repo.children(parent_id.unwrap_or(ROOT_ID))?;
        out.retain(|n| Some(n.id) != reading);
        Ok(out)
    }

    /// A URL waiting in the Reading list moves into [parent_id] when it is bookmarked: one URL
    /// stays one row.
    pub fn add_bookmark(
        &self,
        parent_id: Option<i64>,
        url: &str,
        title: &str,
    ) -> Result<BookmarkNode> {
        let url = normalize(url)
            .ok_or_else(|| DomainError::InvalidInput(format!("not a web URL: {url}")))?;
        let parent = parent_id.unwrap_or(ROOT_ID);
        let reading = self.reading_id();
        if parent_id.is_some() && parent_id == reading {
            return Err(DomainError::InvalidInput(
                "use add_to_reading_list for the Reading list".into(),
            ));
        }
        if let Some(waiting) = self.repo.by_url(&url)?.filter(|n| n.parent_id == reading) {
            let now = now_ms();
            self.repo.move_to(waiting.id, parent, u32::MAX, now)?;
            self.repo.update(waiting.id, title, None, now)?;
            self.repo.set_unread(waiting.id, false, now)?;
            self.urls.write().insert(url);
            return self.repo.get(waiting.id)?.ok_or_else(|| {
                DomainError::InvalidInput(format!("bookmark {} not found", waiting.id))
            });
        }
        let node = self.repo.insert(parent, Some(&url), title, now_ms())?;
        self.urls.write().insert(url);
        Ok(node)
    }

    /// Adds [url] to the top of the Reading list, unread; a URL already there goes back to the
    /// top as unread. A URL bookmarked elsewhere is refused ("Already bookmarked").
    pub fn add_to_reading_list(&self, url: &str, title: &str) -> Result<BookmarkNode> {
        let url = normalize(url)
            .ok_or_else(|| DomainError::InvalidInput(format!("not a web URL: {url}")))?;
        let now = now_ms();
        let folder = match self.reading_id() {
            Some(id) => id,
            None => {
                let id = self
                    .repo
                    .reading_list_folder(Some((READING_LIST_TITLE, now)))?
                    .ok_or_else(|| DomainError::Storage("reading list folder".into()))?;
                *self.reading.write() = Some(id);
                id
            }
        };
        let id = match self.repo.by_url(&url)? {
            Some(n) if n.parent_id == Some(folder) => n.id,
            Some(_) => return Err(DomainError::InvalidInput("already bookmarked".into())),
            None => self.repo.insert(folder, Some(&url), title, now)?.id,
        };
        self.repo.move_to(id, folder, 0, now)?;
        self.repo.set_unread(id, true, now)?;
        self.repo
            .get(id)?
            .ok_or_else(|| DomainError::InvalidInput(format!("bookmark {id} not found")))
    }

    /// Unread first, then newest first.
    pub fn reading_list(&self) -> Result<Vec<BookmarkNode>> {
        let Some(folder) = self.reading_id() else {
            return Ok(Vec::new());
        };
        let mut out = self.repo.children(folder)?;
        out.sort_by_key(|n| !n.unread); // stable: newest first within each half
        Ok(out)
    }

    pub fn set_read(&self, id: i64, read: bool) -> Result<()> {
        self.repo.set_unread(id, !read, now_ms())
    }

    pub fn add_folder(&self, parent_id: Option<i64>, title: &str) -> Result<BookmarkNode> {
        self.repo
            .insert(parent_id.unwrap_or(ROOT_ID), None, title, now_ms())
    }

    pub fn update(&self, id: i64, title: &str, url: Option<&str>) -> Result<()> {
        let url = match url {
            Some(u) => Some(
                normalize(u)
                    .ok_or_else(|| DomainError::InvalidInput(format!("not a web URL: {u}")))?,
            ),
            None => None,
        };
        self.repo.update(id, title, url.as_deref(), now_ms())?;
        self.reload()
    }

    /// `index` counts the places [children] shows: at the top level the hidden Reading list
    /// folder is skipped, so a move lands where the person dropped it.
    pub fn move_to(&self, id: i64, new_parent: Option<i64>, index: u32) -> Result<()> {
        let parent = new_parent.unwrap_or(ROOT_ID);
        let mut at = index;
        if let Some(reading) = self.reading_id().filter(|_| parent == ROOT_ID) {
            let reading_at = self
                .repo
                .children(ROOT_ID)?
                .into_iter()
                .filter(|n| n.id != id)
                .position(|n| n.id == reading);
            if reading_at.is_some_and(|r| r <= index as usize) {
                at = index.saturating_add(1);
            }
        }
        self.repo.move_to(id, parent, at, now_ms())
    }

    pub fn delete(&self, id: i64) -> Result<()> {
        self.repo.delete(id)?;
        self.reload()
    }

    /// The bookmark saved for this page, oldest first when it was saved twice (the omnibox star
    /// edits that one).
    pub fn find(&self, url: &str) -> Result<Option<BookmarkNode>> {
        let Some(url) = normalize(url) else {
            return Ok(None);
        };
        if !self.urls.read().contains(&url) {
            return Ok(None);
        }
        Ok(self
            .repo
            .all()?
            .into_iter()
            .filter(|n| n.url.as_deref() == Some(url.as_str()))
            .min_by_key(|n| n.id))
    }

    /// Every folder, the root first (the "Move to" picker builds the tree).
    pub fn folders(&self) -> Result<Vec<BookmarkNode>> {
        let reading = self.reading_id();
        Ok(self
            .repo
            .all()?
            .into_iter()
            .filter(|n| n.is_folder && Some(n.id) != reading)
            .collect())
    }

    pub fn is_bookmarked(&self, url: &str) -> bool {
        normalize(url).is_some_and(|u| self.urls.read().contains(&u))
    }

    /// Netscape Bookmark File, the format every browser imports.
    pub fn export_html(&self) -> Result<String> {
        let reading = self.reading_id();
        let all: Vec<BookmarkNode> = self
            .repo
            .all()?
            .into_iter()
            .filter(|n| Some(n.id) != reading)
            .collect();
        let mut out = String::from(
            "<!DOCTYPE NETSCAPE-Bookmark-file-1>\n<META HTTP-EQUIV=\"Content-Type\" CONTENT=\"text/html; charset=UTF-8\">\n<TITLE>Bookmarks</TITLE>\n<H1>Bookmarks</H1>\n",
        );
        write_folder(&all, ROOT_ID, 0, &mut out);
        Ok(out)
    }

    /// Imports `<DT><H3>` folders and `<DT><A HREF>` links under the root. Returns links added;
    /// URLs that are already bookmarked or not http(s) are skipped; one that waits in the Reading
    /// list becomes a bookmark.
    pub fn import_html(&self, html: &str) -> Result<u32> {
        let mut stack = vec![ROOT_ID];
        let mut pending_folder: Option<i64> = None;
        let mut added = 0;
        let now = now_ms();
        let lower = html.to_ascii_lowercase();
        let mut i = 0;
        while let Some(off) = lower[i..].find('<') {
            let at = i + off;
            let rest = &lower[at..];
            if rest.starts_with("<h3") {
                let title = tag_text(html, at);
                let parent = *stack.last().unwrap_or(&ROOT_ID);
                // A folder that is there already takes the links, so a second import adds nothing.
                let there =
                    self.repo.children(parent)?.into_iter().find(|n| {
                        n.is_folder && n.title == title && Some(n.id) != self.reading_id()
                    });
                pending_folder = Some(match there {
                    Some(folder) => folder.id,
                    None => self.repo.insert(parent, None, &title, now)?.id,
                });
            } else if rest.starts_with("<dl") {
                stack.push(
                    pending_folder
                        .take()
                        .unwrap_or(*stack.last().unwrap_or(&ROOT_ID)),
                );
            } else if rest.starts_with("</dl") {
                if stack.len() > 1 {
                    stack.pop();
                }
            } else if rest.starts_with("<a ") {
                let tag_end = lower[at..].find('>').map(|e| at + e).unwrap_or(lower.len());
                if let Some(href) = attr(&html[at..tag_end], "href") {
                    if let Some(url) = normalize(&href) {
                        if !self.urls.read().contains(&url) {
                            // Not a plain insert: the page may wait in the Reading list.
                            let parent = *stack.last().unwrap_or(&ROOT_ID);
                            self.add_bookmark(Some(parent), &url, &tag_text(html, at))?;
                            added += 1;
                        }
                    }
                }
            }
            i = at + 1;
        }
        Ok(added)
    }
}

fn write_folder(all: &[BookmarkNode], parent: i64, depth: usize, out: &mut String) {
    let pad = "    ".repeat(depth);
    out.push_str(&format!("{pad}<DL><p>\n"));
    for n in all.iter().filter(|n| n.parent_id == Some(parent)) {
        if n.is_folder {
            out.push_str(&format!("{pad}    <DT><H3>{}</H3>\n", escape(&n.title)));
            write_folder(all, n.id, depth + 1, out);
        } else if let Some(url) = &n.url {
            out.push_str(&format!(
                "{pad}    <DT><A HREF=\"{}\">{}</A>\n",
                escape(url),
                escape(&n.title)
            ));
        }
    }
    out.push_str(&format!("{pad}</DL><p>\n"));
}

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn unescape(s: &str) -> String {
    s.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&amp;", "&")
}

/// Text between the end of the tag starting at `at` and the next `<`.
fn tag_text(html: &str, at: usize) -> String {
    let start = html[at..]
        .find('>')
        .map(|e| at + e + 1)
        .unwrap_or(html.len());
    let end = html[start..]
        .find('<')
        .map(|e| start + e)
        .unwrap_or(html.len());
    unescape(html[start..end].trim())
}

fn attr(tag: &str, name: &str) -> Option<String> {
    let lower = tag.to_ascii_lowercase();
    let at = lower.find(&format!("{name}=\""))? + name.len() + 2;
    let end = tag[at..].find('"')? + at;
    Some(unescape(&tag[at..end]))
}
