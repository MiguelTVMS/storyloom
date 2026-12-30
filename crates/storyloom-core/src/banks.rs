use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::memory::Memory;
use crate::paths::AppPaths;
use crate::profiles::{self, copy_name, new_id, Profile};
use crate::settings::app_locale;
use crate::store::{self, now_ms};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MemoryBank {
    pub id: String,
    pub name: String,
    pub created_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BankSummary {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub edited_by: Option<String>,
    pub id: String,
    pub bank_id: String,
    pub text: String,
    pub created_at: i64,
}

pub fn ensure(paths: &AppPaths) -> Result<()> {
    store::open(paths)?;
    let conn = store::open(paths)?;
    let ready: Option<String> = conn
        .query_row(
            "SELECT value FROM meta WHERE key = 'memory_banks_ready'",
            [],
            |row| row.get(0),
        )
        .optional()?;
    if ready.as_deref() != Some("1") {
        let mut profiles = profiles::list_profiles(paths)?;
        for profile in &mut profiles {
            if profile.kind != crate::profiles::ProfileKind::Ai || profile.hidden {
                continue;
            }
            if profile.memory_bank_id.as_deref().unwrap_or("").is_empty() {
                let bank = insert_bank(paths, &profile.name)?;
                assign_profile_memories(paths, &profile.id, &bank.id)?;
                profile.memory_bank_id = Some(bank.id);
            }
        }
        profiles::replace_profiles(paths, &profiles)?;
        conn.execute(
            "INSERT OR REPLACE INTO meta(key, value) VALUES ('memory_banks_ready', '1')",
            [],
        )?;
    }
    strip_human_banks(paths)
}

fn strip_human_banks(paths: &AppPaths) -> Result<()> {
    let mut profiles = profiles::list_profiles(paths)?;
    let mut released = Vec::new();
    let mut changed = false;
    for profile in &mut profiles {
        if profile.kind != crate::profiles::ProfileKind::Ai {
            if let Some(bank_id) = profile.memory_bank_id.take() {
                released.push(bank_id);
                changed = true;
            }
        }
    }
    if changed {
        profiles::replace_profiles(paths, &profiles)?;
    }
    for bank_id in released {
        let still_used = profiles
            .iter()
            .any(|profile| profile.memory_bank_id.as_deref() == Some(bank_id.as_str()));
        if !still_used {
            delete_bank_contents(paths, &bank_id)?;
        }
    }
    let human_names: Vec<String> = profiles
        .iter()
        .filter(|profile| profile.kind != crate::profiles::ProfileKind::Ai)
        .map(|profile| profile.name.clone())
        .collect();
    for bank in stored_banks(paths)? {
        let used = profiles
            .iter()
            .any(|profile| profile.memory_bank_id.as_deref() == Some(bank.id.as_str()));
        if !used && human_names.iter().any(|name| name == &bank.name) {
            delete_bank_contents(paths, &bank.id)?;
        }
    }
    Ok(())
}

fn stored_banks(paths: &AppPaths) -> Result<Vec<MemoryBank>> {
    let conn = store::open(paths)?;
    let mut stmt =
        conn.prepare("SELECT id, name, created_at FROM memory_banks ORDER BY created_at, id")?;
    let rows = stmt.query_map([], |row| {
        Ok(MemoryBank {
            id: row.get(0)?,
            name: row.get(1)?,
            created_at: row.get(2)?,
        })
    })?;
    let mut banks = Vec::new();
    for row in rows {
        banks.push(row?);
    }
    Ok(banks)
}

fn delete_bank_contents(paths: &AppPaths, id: &str) -> Result<()> {
    for memory in store::list_memories(paths, None, None)? {
        if memory.bank_id.as_deref() == Some(id) {
            store::delete_memory(paths, &memory.id)?;
        }
    }
    let conn = store::open(paths)?;
    conn.execute("DELETE FROM bank_summaries WHERE bank_id = ?1", params![id])?;
    conn.execute("DELETE FROM memory_banks WHERE id = ?1", params![id])?;
    Ok(())
}

pub fn list_banks(paths: &AppPaths) -> Result<Vec<MemoryBank>> {
    ensure(paths)?;
    let conn = store::open(paths)?;
    let mut stmt =
        conn.prepare("SELECT id, name, created_at FROM memory_banks ORDER BY created_at, id")?;
    let rows = stmt.query_map([], |row| {
        Ok(MemoryBank {
            id: row.get(0)?,
            name: row.get(1)?,
            created_at: row.get(2)?,
        })
    })?;
    let mut banks = Vec::new();
    for row in rows {
        banks.push(row?);
    }
    Ok(banks)
}

pub fn bank_by_id(paths: &AppPaths, id: &str) -> Result<MemoryBank> {
    list_banks(paths)?
        .into_iter()
        .find(|bank| bank.id == id)
        .ok_or_else(|| Error::msg(format!("memory bank {id} was not found")))
}

pub fn create_bank(paths: &AppPaths, name: &str) -> Result<MemoryBank> {
    ensure(paths)?;
    insert_bank(paths, name)
}

pub fn rename_bank(paths: &AppPaths, id: &str, name: &str) -> Result<MemoryBank> {
    keep_helper_bank(id)?;
    let name = clean_name(name)?;
    bank_by_id(paths, id)?;
    let conn = store::open(paths)?;
    conn.execute(
        "UPDATE memory_banks SET name = ?2 WHERE id = ?1",
        params![id, name],
    )?;
    bank_by_id(paths, id)
}

pub fn ensure_helper_bank(paths: &AppPaths) -> Result<()> {
    let conn = store::open(paths)?;
    conn.execute(
        "INSERT OR IGNORE INTO memory_banks(id, name, created_at) VALUES (?1, 'Setup', ?2)",
        params![crate::helper::HELPER_BANK_ID, now_ms()],
    )?;
    Ok(())
}

fn keep_helper_bank(id: &str) -> Result<()> {
    if id == crate::helper::HELPER_BANK_ID {
        return Err(Error::msg("the helper memory bank stays with the helper"));
    }
    Ok(())
}

pub fn delete_bank(paths: &AppPaths, id: &str) -> Result<()> {
    keep_helper_bank(id)?;
    bank_by_id(paths, id)?;
    for memory in list_bank_memories(paths, id)? {
        store::delete_memory(paths, &memory.id)?;
    }
    let conn = store::open(paths)?;
    conn.execute("DELETE FROM bank_summaries WHERE bank_id = ?1", params![id])?;
    conn.execute("DELETE FROM memory_banks WHERE id = ?1", params![id])?;
    let mut profiles = profiles::list_profiles(paths)?;
    for profile in &mut profiles {
        if profile.memory_bank_id.as_deref() == Some(id) {
            profile.memory_bank_id = None;
        }
    }
    profiles::replace_profiles(paths, &profiles)?;
    Ok(())
}

pub fn copy_bank(paths: &AppPaths, id: &str) -> Result<MemoryBank> {
    keep_helper_bank(id)?;
    let source = bank_by_id(paths, id)?;
    let copied = insert_bank(paths, &copy_name(&source.name, app_locale(paths)))?;
    for mut memory in list_bank_memories(paths, id)? {
        memory.id = new_id("memory");
        memory.bank_id = Some(copied.id.clone());
        store::insert_memory(paths, &memory)?;
    }
    for summary in list_bank_summaries(paths, id)? {
        save_bank_summary(paths, &copied.id, None, &summary.text)?;
    }
    Ok(copied)
}

pub fn attach_new_profile(paths: &AppPaths, profile: &Profile) -> Result<Profile> {
    ensure(paths)?;
    let current = profiles::profile_by_id(paths, &profile.id)?;
    if current.kind != crate::profiles::ProfileKind::Ai || current.hidden {
        return Ok(current);
    }
    if current
        .memory_bank_id
        .as_deref()
        .is_some_and(|id| !id.is_empty())
    {
        return Ok(current);
    }
    let bank = insert_bank(paths, &current.name)?;
    set_profile_bank(paths, &current.id, Some(&bank.id))
}

pub fn set_profile_bank(
    paths: &AppPaths,
    profile_id: &str,
    bank_id: Option<&str>,
) -> Result<Profile> {
    ensure(paths)?;
    if let Some(id) = bank_id.map(str::trim).filter(|id| !id.is_empty()) {
        keep_helper_bank(id)?;
        bank_by_id(paths, id)?;
    }
    let mut profiles = profiles::list_profiles(paths)?;
    let profile = profiles
        .iter_mut()
        .find(|profile| profile.id == profile_id)
        .ok_or_else(|| Error::msg(format!("profile {profile_id} is not in the library")))?;
    if profile.hidden {
        return Err(Error::msg("the helper memory bank stays with the helper"));
    }
    if profile.kind != crate::profiles::ProfileKind::Ai
        && bank_id.map(str::trim).is_some_and(|id| !id.is_empty())
    {
        return Err(Error::msg("only AI profiles can use a memory bank"));
    }
    profile.memory_bank_id = bank_id
        .map(str::trim)
        .filter(|id| !id.is_empty())
        .map(str::to_string);
    let saved = profile.clone();
    profiles::replace_profiles(paths, &profiles)?;
    Ok(saved)
}

pub fn bank_for_profile(paths: &AppPaths, profile_id: &str) -> Result<Option<String>> {
    ensure(paths)?;
    Ok(profiles::profile_by_id(paths, profile_id)?.memory_bank_id)
}

pub fn memories_for_profile(paths: &AppPaths, profile_id: &str) -> Result<Vec<Memory>> {
    match bank_for_profile(paths, profile_id)? {
        Some(bank_id) => list_bank_memories(paths, &bank_id),
        None => Ok(Vec::new()),
    }
}

pub fn list_bank_memories(paths: &AppPaths, bank_id: &str) -> Result<Vec<Memory>> {
    bank_by_id(paths, bank_id)?;
    Ok(store::list_memories(paths, None, None)?
        .into_iter()
        .filter(|memory| memory.bank_id.as_deref() == Some(bank_id))
        .collect())
}

pub fn save_bank_memory(
    paths: &AppPaths,
    bank_id: &str,
    draft: crate::memory::MemoryDraft,
) -> Result<Memory> {
    bank_by_id(paths, bank_id)?;
    let mut memory = crate::memory::save_memory(paths, draft)?;
    memory.bank_id = Some(bank_id.to_string());
    memory.scope = "persona".into();
    store::update_memory(paths, &memory)?;
    Ok(memory)
}

pub fn list_bank_summaries(paths: &AppPaths, bank_id: &str) -> Result<Vec<BankSummary>> {
    bank_by_id(paths, bank_id)?;
    let conn = store::open(paths)?;
    let mut stmt = conn.prepare(
        "SELECT id, bank_id, text, created_at, edited_by FROM bank_summaries WHERE bank_id = ?1 ORDER BY created_at, id",
    )?;
    let rows = stmt.query_map(params![bank_id], |row| {
        Ok(BankSummary {
            id: row.get(0)?,
            bank_id: row.get(1)?,
            text: row.get(2)?,
            created_at: row.get(3)?,
            edited_by: row.get(4)?,
        })
    })?;
    let mut summaries = Vec::new();
    for row in rows {
        summaries.push(row?);
    }
    Ok(summaries)
}

pub fn summaries_for_profile(paths: &AppPaths, profile_id: &str) -> Result<Vec<BankSummary>> {
    match bank_for_profile(paths, profile_id)? {
        Some(bank_id) => list_bank_summaries(paths, &bank_id),
        None => Ok(Vec::new()),
    }
}

pub fn save_bank_summary(
    paths: &AppPaths,
    bank_id: &str,
    id: Option<&str>,
    text: &str,
) -> Result<BankSummary> {
    let text = text.trim();
    if text.is_empty() {
        return Err(Error::msg("summary text is empty"));
    }
    bank_by_id(paths, bank_id)?;
    let conn = store::open(paths)?;
    if let Some(id) = id.map(str::trim).filter(|id| !id.is_empty()) {
        let changed = conn.execute(
            "UPDATE bank_summaries SET text = ?2, edited_by = CASE WHEN text <> ?2 THEN 'user' ELSE edited_by END WHERE id = ?1 AND bank_id = ?3",
            params![id, text, bank_id],
        )?;
        if changed == 0 {
            return Err(Error::msg(format!("summary {id} was not found")));
        }
        return summary_by_id(paths, id);
    }
    let summary = BankSummary {
        edited_by: None,
        id: new_id("summary"),
        bank_id: bank_id.to_string(),
        text: text.to_string(),
        created_at: now_ms(),
    };
    conn.execute(
        "INSERT INTO bank_summaries(id, bank_id, text, created_at) VALUES (?1, ?2, ?3, ?4)",
        params![
            summary.id,
            summary.bank_id,
            summary.text,
            summary.created_at
        ],
    )?;
    Ok(summary)
}

pub fn delete_bank_summary(paths: &AppPaths, id: &str) -> Result<()> {
    let conn = store::open(paths)?;
    let changed = conn.execute("DELETE FROM bank_summaries WHERE id = ?1", params![id])?;
    if changed == 0 {
        return Err(Error::msg(format!("summary {id} was not found")));
    }
    Ok(())
}

fn summary_by_id(paths: &AppPaths, id: &str) -> Result<BankSummary> {
    let conn = store::open(paths)?;
    conn.query_row(
        "SELECT id, bank_id, text, created_at, edited_by FROM bank_summaries WHERE id = ?1",
        params![id],
        |row| {
            Ok(BankSummary {
                id: row.get(0)?,
                bank_id: row.get(1)?,
                text: row.get(2)?,
                created_at: row.get(3)?,
                edited_by: row.get(4)?,
            })
        },
    )
    .map_err(|_| Error::msg(format!("summary {id} was not found")))
}

fn insert_bank(paths: &AppPaths, name: &str) -> Result<MemoryBank> {
    let bank = MemoryBank {
        id: new_id("bank"),
        name: clean_name(name)?,
        created_at: now_ms(),
    };
    let conn = store::open(paths)?;
    conn.execute(
        "INSERT INTO memory_banks(id, name, created_at) VALUES (?1, ?2, ?3)",
        params![bank.id, bank.name, bank.created_at],
    )?;
    Ok(bank)
}

fn assign_profile_memories(paths: &AppPaths, profile_id: &str, bank_id: &str) -> Result<()> {
    let conn = store::open(paths)?;
    conn.execute(
        "UPDATE memories SET bank_id = ?2 WHERE persona_id = ?1 AND (bank_id IS NULL OR bank_id = '')",
        params![profile_id, bank_id],
    )?;
    Ok(())
}

fn clean_name(name: &str) -> Result<String> {
    let name = name.trim();
    if name.is_empty() {
        return Err(Error::msg("memory bank name is empty"));
    }
    Ok(name.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profiles::{save_profile, ProfileDraft, ProfileKind};
    use tempfile::tempdir;

    fn draft(kind: ProfileKind, name: &str) -> ProfileDraft {
        ProfileDraft {
            kind: Some(kind),
            name: name.into(),
            ..ProfileDraft::default()
        }
    }

    #[test]
    fn migrates_profile_memory_and_shares_a_bank_live() {
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        let mara = save_profile(&paths, draft(ProfileKind::Ai, "Mara")).unwrap();
        let nia = save_profile(&paths, draft(ProfileKind::Ai, "Nia")).unwrap();
        let miguel = save_profile(&paths, draft(ProfileKind::User, "Miguel")).unwrap();
        assert!(mara.memory_bank_id.is_some());
        assert!(miguel.memory_bank_id.is_none());
        assert!(set_profile_bank(&paths, &miguel.id, mara.memory_bank_id.as_deref()).is_err());
        store::insert_memory(
            &paths,
            &Memory {
                id: "mem-mara".into(),
                chat_id: None,
                persona_id: Some(mara.id.clone()),
                scope: "persona".into(),
                kind: "fact".into(),
                text: "Mara keeps a lantern.".into(),
                pinned: false,
                user_edited: true,
                origin: "user".into(),
                superseded_by: None,
                stale: false,
                created_at: 1,
                source_message_ids: Vec::new(),
                bank_id: None,
                tense: "current".into(),
                edited_by: None,
            },
        )
        .unwrap();
        // Force a fresh migration by clearing the ready flag after profiles exist.
        let conn = store::open(&paths).unwrap();
        conn.execute("DELETE FROM meta WHERE key = 'memory_banks_ready'", [])
            .unwrap();
        let mut profiles = profiles::list_profiles(&paths).unwrap();
        for profile in &mut profiles {
            profile.memory_bank_id = None;
        }
        profiles::replace_profiles(&paths, &profiles).unwrap();
        conn.execute("DELETE FROM memory_banks", []).unwrap();
        ensure(&paths).unwrap();
        let mara = profiles::profile_by_id(&paths, &mara.id).unwrap();
        let bank_id = mara.memory_bank_id.clone().unwrap();
        assert!(list_bank_memories(&paths, &bank_id)
            .unwrap()
            .iter()
            .any(|memory| memory.text.contains("lantern")));

        set_profile_bank(&paths, &nia.id, Some(&bank_id)).unwrap();
        let added = save_bank_memory(
            &paths,
            &bank_id,
            crate::memory::MemoryDraft {
                text: "The spare key is under the chart table.".into(),
                ..crate::memory::MemoryDraft::default()
            },
        )
        .unwrap();
        assert_eq!(added.bank_id.as_deref(), Some(bank_id.as_str()));
        assert!(added.edited_by.is_none());
        let edited = save_bank_memory(
            &paths,
            &bank_id,
            crate::memory::MemoryDraft {
                id: Some(added.id.clone()),
                text: "The spare key is beside the chart table.".into(),
                ..Default::default()
            },
        )
        .unwrap();
        let stored = store::memory_by_id(&paths, &edited.id).unwrap();
        assert_eq!(stored.origin, "user");
        assert_eq!(stored.edited_by.as_deref(), Some("user"));
        assert!(memories_for_profile(&paths, &nia.id)
            .unwrap()
            .iter()
            .any(|memory| memory.text.contains("spare key")));
        assert!(memories_for_profile(&paths, &mara.id)
            .unwrap()
            .iter()
            .any(|memory| memory.text.contains("spare key")));

        let summary = save_bank_summary(&paths, &bank_id, None, "They met at the harbor.").unwrap();
        assert_eq!(summaries_for_profile(&paths, &nia.id).unwrap().len(), 1);
        save_bank_summary(
            &paths,
            &bank_id,
            Some(&summary.id),
            "They stayed at the harbor.",
        )
        .unwrap();
        assert!(summary.edited_by.is_none());
        assert_eq!(
            summary_by_id(&paths, &summary.id)
                .unwrap()
                .edited_by
                .as_deref(),
            Some("user")
        );
        delete_bank_summary(&paths, &summary.id).unwrap();
        assert!(summaries_for_profile(&paths, &mara.id).unwrap().is_empty());

        let renamed = rename_bank(&paths, &bank_id, "Harbor").unwrap();
        assert_eq!(renamed.name, "Harbor");
        let copied = copy_bank(&paths, &bank_id).unwrap();
        assert_ne!(copied.id, bank_id);
        assert_eq!(
            copied.name,
            copy_name(
                &bank_by_id(&paths, &bank_id).unwrap().name,
                app_locale(&paths)
            )
        );
        assert!(!list_bank_memories(&paths, &copied.id).unwrap().is_empty());

        set_profile_bank(&paths, &nia.id, None).unwrap();
        assert!(profiles::profile_by_id(&paths, &nia.id)
            .unwrap()
            .memory_bank_id
            .is_none());
        assert!(bank_by_id(&paths, &bank_id).is_ok());
        assert!(memories_for_profile(&paths, &nia.id).unwrap().is_empty());

        delete_bank(&paths, &copied.id).unwrap();
        assert!(bank_by_id(&paths, &copied.id).is_err());
        assert!(create_bank(&paths, "  ").is_err());
        assert!(rename_bank(&paths, &bank_id, "").is_err());
        assert!(set_profile_bank(&paths, "missing", Some(&bank_id)).is_err());
        assert!(save_bank_summary(&paths, &bank_id, None, " ").is_err());
        assert!(delete_bank_summary(&paths, "missing").is_err());

        let human_bank = create_bank(&paths, "Miguel").unwrap();
        let mut stored = profiles::list_profiles(&paths).unwrap();
        stored
            .iter_mut()
            .find(|profile| profile.id == miguel.id)
            .unwrap()
            .memory_bank_id = Some(human_bank.id.clone());
        profiles::replace_profiles(&paths, &stored).unwrap();
        ensure(&paths).unwrap();
        assert!(profiles::profile_by_id(&paths, &miguel.id)
            .unwrap()
            .memory_bank_id
            .is_none());
        assert!(bank_by_id(&paths, &human_bank.id).is_err());

        let leftover = create_bank(&paths, "Miguel").unwrap();
        ensure(&paths).unwrap();
        assert!(bank_by_id(&paths, &leftover.id).is_err());
        assert!(profiles::profile_by_id(&paths, &miguel.id)
            .unwrap()
            .memory_bank_id
            .is_none());
    }
}
