use super::dto::{ctx, CtError};

/// The text of a backup file locked with `password` (docs/09 §11.5). Takes up to a second.
pub fn create(password: String) -> Result<String, CtError> {
    Ok(crate::app::backup::create(
        ctx()?,
        &password,
        crate::domain::seal::ROUNDS,
    )?)
}

/// Puts back what `file` holds; refused, with nothing changed, for another password or file.
/// The platform then reads the settings again and refreshes the filter lists.
pub fn restore(file: String, password: String) -> Result<(), CtError> {
    Ok(crate::app::backup::restore(ctx()?, &file, &password)?)
}
