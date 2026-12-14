use std::fs;
use std::path::PathBuf;

use super::write_atomic;
use crate::domain::error::Result;
use crate::domain::ports::{EngineMeta, FilterStore};

/// `<data_dir>/filters/{lists/<id>.txt, lists/<id>.parts/, engine.dat, engine.meta.json,
/// my-filters.txt}` (docs/02 §1).
pub struct FsFilterStore {
    root: PathBuf,
}

impl FsFilterStore {
    pub fn new(data_dir: &str) -> Self {
        FsFilterStore {
            root: PathBuf::from(data_dir).join("filters"),
        }
    }

    fn list_path(&self, id: &str) -> PathBuf {
        self.root.join("lists").join(format!("{}.txt", safe(id)))
    }

    fn parts_dir(&self, id: &str) -> PathBuf {
        self.root.join("lists").join(format!("{}.parts", safe(id)))
    }
}

/// File-name-safe form of an id or include path (`filters-2024.txt`, `a/b.txt` → `a__b.txt`).
fn safe(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.') {
                c
            } else {
                '_'
            }
        })
        .collect::<String>()
        .replace("..", "__")
}

fn read_opt(path: PathBuf) -> Result<Option<Vec<u8>>> {
    match fs::read(path) {
        Ok(b) => Ok(Some(b)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}

impl FilterStore for FsFilterStore {
    fn read_list(&self, id: &str) -> Result<Option<String>> {
        Ok(read_opt(self.list_path(id))?.map(|b| String::from_utf8_lossy(&b).into_owned()))
    }

    fn write_list(&self, id: &str, text: &str) -> Result<()> {
        Ok(write_atomic(&self.list_path(id), text.as_bytes())?)
    }

    fn has_any_list(&self) -> Result<bool> {
        match fs::read_dir(self.root.join("lists")) {
            Ok(entries) => Ok(entries
                .flatten()
                .any(|e| e.path().extension().is_some_and(|x| x == "txt"))),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
            Err(e) => Err(e.into()),
        }
    }

    fn write_part(&self, id: &str, name: &str, bytes: &[u8]) -> Result<()> {
        Ok(write_atomic(&self.parts_dir(id).join(safe(name)), bytes)?)
    }

    fn read_part(&self, id: &str, name: &str) -> Result<Option<Vec<u8>>> {
        read_opt(self.parts_dir(id).join(safe(name)))
    }

    fn clear_parts(&self, id: &str) -> Result<()> {
        match fs::remove_dir_all(self.parts_dir(id)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
            _ => Ok(()),
        }
    }

    fn read_engine(&self) -> Result<Option<(Vec<u8>, EngineMeta)>> {
        let Some(meta) = read_opt(self.root.join("engine.meta.json"))? else {
            return Ok(None);
        };
        let Ok(meta) = serde_json::from_slice::<EngineMeta>(&meta) else {
            return Ok(None);
        };
        Ok(read_opt(self.root.join("engine.dat"))?.map(|b| (b, meta)))
    }

    fn write_engine(&self, bytes: &[u8], meta: &EngineMeta) -> Result<()> {
        // Data first, metadata last: a crash in between leaves a meta/data checksum mismatch,
        // which load_engine treats as "rebuild".
        write_atomic(&self.root.join("engine.dat"), bytes)?;
        write_atomic(
            &self.root.join("engine.meta.json"),
            &serde_json::to_vec(meta)?,
        )?;
        Ok(())
    }

    fn read_my_filters(&self) -> Result<Option<String>> {
        Ok(read_opt(self.root.join("my-filters.txt"))?
            .map(|b| String::from_utf8_lossy(&b).into_owned()))
    }

    fn write_my_filters(&self, text: &str) -> Result<()> {
        Ok(write_atomic(
            &self.root.join("my-filters.txt"),
            text.as_bytes(),
        )?)
    }
}
