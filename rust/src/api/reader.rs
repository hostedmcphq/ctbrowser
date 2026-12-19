//! Reader mode helpers shared by the platforms.

use super::dto::CtError;

/// The article's paragraphs for read aloud, each at most 1000 characters.
pub fn speech_chunks(html: String) -> Result<Vec<String>, CtError> {
    Ok(crate::app::speech::chunks(&html))
}
