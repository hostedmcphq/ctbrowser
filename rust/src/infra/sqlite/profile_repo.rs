use rusqlite::params;

use super::Db;
use crate::domain::error::Result;
use crate::domain::model::Profile;
use crate::domain::ports::ProfileRepo;

impl ProfileRepo for Db {
    fn profiles(&self) -> Result<(String, Vec<Profile>)> {
        self.read(|c| {
            let mut st =
                c.prepare("SELECT id, name, color, tabs, active FROM profiles ORDER BY position")?;
            let mut active = String::new();
            let mut rows = st.query([])?;
            let mut out = Vec::new();
            while let Some(r) = rows.next()? {
                let p = Profile {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    color: r.get(2)?,
                    tabs: r.get(3)?,
                };
                if r.get::<_, bool>(4)? {
                    active.clone_from(&p.id);
                }
                out.push(p);
            }
            Ok((active, out))
        })
    }

    fn insert_profile(&self, p: &Profile) -> Result<()> {
        self.write(|c| {
            c.execute(
                "INSERT INTO profiles (id, name, color, position)
                 VALUES (?1, ?2, ?3, (SELECT max(position) + 1 FROM profiles))",
                params![p.id, p.name, p.color],
            )
            .map(drop)
        })
    }

    fn update_profile(&self, id: &str, name: &str, color: u8) -> Result<()> {
        self.write(|c| {
            c.execute(
                "UPDATE profiles SET name = ?2, color = ?3 WHERE id = ?1",
                params![id, name, color],
            )
            .map(drop)
        })
    }

    fn set_profile_tabs(&self, id: &str, tabs: u32) -> Result<()> {
        self.write(|c| {
            c.execute(
                "UPDATE profiles SET tabs = ?2 WHERE id = ?1",
                params![id, tabs],
            )
            .map(drop)
        })
    }

    fn activate_profile(&self, id: &str) -> Result<()> {
        self.write(|c| {
            c.execute("UPDATE profiles SET active = (id = ?1)", [id])
                .map(drop)
        })
    }

    fn remove_profile(&self, id: &str) -> Result<()> {
        self.write(|c| {
            c.execute("DELETE FROM profiles WHERE id = ?1", [id])
                .map(drop)
        })
    }
}
