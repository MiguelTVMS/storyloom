use std::collections::HashSet;

use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::paths::AppPaths;
use crate::settings::Settings;
use crate::store;

pub const SMS: &str = "sms";
pub const LONG_TEXT: &str = "long-text";
pub const LENGTHS: [&str; 4] = ["short", "normal", "long", "longest"];
pub const MAX_CHARACTERS: u32 = 10_000;
pub const SPLIT_INSTRUCTION: &str =
    "You may send several short messages in a row, separated by a blank line.";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResponseLength {
    pub length: String,
    pub characters: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResponseFormat {
    pub id: String,
    pub name: String,
    pub style: String,
    pub built_in: bool,
    pub split_messages: bool,
    pub lengths: Vec<ResponseLength>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResponseSettings {
    pub formats: Vec<ResponseFormat>,
    pub selected_format: String,
    pub selected_length: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResponseChoice {
    pub format_id: String,
    pub style: String,
    pub characters: u32,
    pub split_messages: bool,
}

impl ResponseChoice {
    pub fn instructions(&self) -> String {
        let mut text = format!(
            "Response style: {}\nResponse length: Write about {} characters, including spaces. Finish the last sentence.\n",
            self.style, self.characters
        );
        if self.split_messages {
            text.push_str(SPLIT_INSTRUCTION);
            text.push('\n');
        }
        text
    }

    /// Leave room beyond the character target so the model can finish its sentence.
    pub fn token_allowance(&self, configured: u32) -> u32 {
        configured.max(self.characters.saturating_add(128))
    }
}

pub fn format_for_legacy(style: &str) -> &'static str {
    if style == "short" {
        SMS
    } else {
        LONG_TEXT
    }
}

fn initialize(paths: &AppPaths) -> Result<Connection> {
    let mut conn = store::open(paths)?;
    let seeded: Option<String> = conn
        .query_row(
            "SELECT value FROM meta WHERE key = 'response_formats_seeded'",
            [],
            |row| row.get(0),
        )
        .optional()?;
    if seeded.is_some() {
        return Ok(conn);
    }
    let legacy = Settings::load(paths)?.conversation_style;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS response_formats (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            style TEXT NOT NULL,
            built_in INTEGER NOT NULL DEFAULT 0,
            split_messages INTEGER NOT NULL DEFAULT 0,
            position INTEGER NOT NULL DEFAULT 0
        );
        CREATE TABLE IF NOT EXISTS response_lengths (
            format_id TEXT NOT NULL REFERENCES response_formats(id) ON DELETE CASCADE,
            length TEXT NOT NULL,
            characters INTEGER NOT NULL CHECK (characters > 0),
            position INTEGER NOT NULL DEFAULT 0,
            PRIMARY KEY (format_id, length)
        );
        CREATE TABLE IF NOT EXISTS response_selection (
            id INTEGER PRIMARY KEY CHECK (id = 1),
            format_id TEXT NOT NULL REFERENCES response_formats(id),
            length TEXT NOT NULL
        );",
    )?;
    let already: Option<String> = tx
        .query_row(
            "SELECT value FROM meta WHERE key = 'response_formats_seeded'",
            [],
            |row| row.get(0),
        )
        .optional()?;
    if already.is_none() {
        let seeds = [
            (
                SMS,
                "SMS style text",
                "Write like a short phone message: brief, direct, no scene description.",
                true,
                [80_u32, 160, 280, 360],
            ),
            (
                LONG_TEXT,
                "Long text style",
                "Write a fuller reply with dialogue and a little scene detail.",
                false,
                [400, 900, 1600, 2200],
            ),
        ];
        for (position, (id, name, style, split, lengths)) in seeds.iter().enumerate() {
            tx.execute(
                "INSERT OR IGNORE INTO response_formats(id, name, style, built_in, split_messages, position) VALUES (?1, ?2, ?3, 1, ?4, ?5)",
                params![id, name, style, split, position as i64],
            )?;
            for (index, length) in LENGTHS.iter().enumerate() {
                tx.execute(
                    "INSERT OR IGNORE INTO response_lengths(format_id, length, characters, position) VALUES (?1, ?2, ?3, ?4)",
                    params![id, length, lengths[index], index as i64],
                )?;
            }
        }
        tx.execute(
            "INSERT OR IGNORE INTO response_selection(id, format_id, length) VALUES (1, ?1, 'normal')",
            params![format_for_legacy(&legacy)],
        )?;
        tx.execute(
            "INSERT INTO meta(key, value) VALUES ('response_formats_seeded', '1')",
            [],
        )?;
    }
    tx.commit()?;
    Ok(conn)
}

fn read(conn: &Connection) -> Result<ResponseSettings> {
    let mut formats = {
        let mut stmt = conn.prepare(
            "SELECT id, name, style, built_in, split_messages FROM response_formats ORDER BY position, rowid",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(ResponseFormat {
                id: row.get(0)?,
                name: row.get(1)?,
                style: row.get(2)?,
                built_in: row.get(3)?,
                split_messages: row.get(4)?,
                lengths: Vec::new(),
            })
        })?;
        rows.collect::<rusqlite::Result<Vec<_>>>()?
    };
    for format in &mut formats {
        let mut stmt = conn.prepare(
            "SELECT length, characters FROM response_lengths WHERE format_id = ?1 ORDER BY position",
        )?;
        let rows = stmt.query_map(params![format.id], |row| {
            Ok(ResponseLength {
                length: row.get(0)?,
                characters: row.get(1)?,
            })
        })?;
        format.lengths = rows.collect::<rusqlite::Result<Vec<_>>>()?;
    }
    let (selected_format, selected_length) = conn.query_row(
        "SELECT format_id, length FROM response_selection WHERE id = 1",
        [],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?;
    Ok(ResponseSettings {
        formats,
        selected_format,
        selected_length,
    })
}

pub fn load(paths: &AppPaths) -> Result<ResponseSettings> {
    read(&initialize(paths)?)
}

pub fn save(paths: &AppPaths, value: &ResponseSettings) -> Result<ResponseSettings> {
    let mut conn = initialize(paths)?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let existing = read(&tx)?;
    let mut seen = HashSet::new();
    for format in &value.formats {
        if format.id.trim().is_empty() || !seen.insert(format.id.as_str()) {
            return Err(Error::msg("response format id is empty or duplicated"));
        }
        if format.name.trim().is_empty() {
            return Err(Error::msg("response format name cannot be blank"));
        }
        if format.style.trim().is_empty() {
            return Err(Error::msg("response style cannot be blank"));
        }
        let lengths: HashSet<&str> = format
            .lengths
            .iter()
            .map(|item| item.length.as_str())
            .collect();
        if lengths.len() != format.lengths.len()
            || lengths.len() != LENGTHS.len()
            || !LENGTHS.iter().all(|length| lengths.contains(length))
        {
            return Err(Error::msg(
                "each response format needs Short, Normal, Long, and Longest",
            ));
        }
        if format
            .lengths
            .iter()
            .any(|item| item.characters == 0 || item.characters > MAX_CHARACTERS)
        {
            return Err(Error::msg(format!(
                "response length must be between 1 and {MAX_CHARACTERS} characters"
            )));
        }
        if let Some(old) = existing.formats.iter().find(|old| old.id == format.id) {
            let name = if old.built_in {
                old.name.as_str()
            } else {
                format.name.trim()
            };
            tx.execute(
                "UPDATE response_formats SET name = ?1, style = ?2 WHERE id = ?3",
                params![name, format.style.trim(), format.id],
            )?;
        } else {
            tx.execute(
                "INSERT INTO response_formats(id, name, style, built_in, split_messages, position) VALUES (?1, ?2, ?3, 0, ?4, (SELECT COALESCE(MAX(position), 0) + 1 FROM response_formats))",
                params![
                    format.id,
                    format.name.trim(),
                    format.style.trim(),
                    format.split_messages
                ],
            )?;
        }
        for (index, length) in LENGTHS.iter().enumerate() {
            let characters = format
                .lengths
                .iter()
                .find(|item| item.length == *length)
                .map(|item| item.characters)
                .unwrap_or(1);
            tx.execute(
                "INSERT INTO response_lengths(format_id, length, characters, position) VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT(format_id, length) DO UPDATE SET characters = excluded.characters",
                params![format.id, length, characters, index as i64],
            )?;
        }
    }
    let available = read(&tx)?;
    let selected = available
        .formats
        .iter()
        .find(|format| format.id == value.selected_format)
        .ok_or_else(|| Error::msg("unknown response format"))?;
    if !selected
        .lengths
        .iter()
        .any(|length| length.length == value.selected_length)
    {
        return Err(Error::msg("unknown response length"));
    }
    tx.execute(
        "UPDATE response_selection SET format_id = ?1, length = ?2 WHERE id = 1",
        params![value.selected_format, value.selected_length],
    )?;
    let saved = read(&tx)?;
    tx.commit()?;
    Ok(saved)
}

/// Keeps the selected response format aligned when the older Conversation style setting changes.
pub fn select_legacy(paths: &AppPaths, style: &str) -> Result<()> {
    let conn = initialize(paths)?;
    conn.execute(
        "UPDATE response_selection SET format_id = ?1 WHERE id = 1",
        params![format_for_legacy(style)],
    )?;
    Ok(())
}

pub fn choose(paths: &AppPaths, override_style: Option<&str>) -> Result<ResponseChoice> {
    let settings = load(paths)?;
    let id = override_style
        .map(str::trim)
        .filter(|style| !style.is_empty())
        .map(format_for_legacy)
        .unwrap_or(settings.selected_format.as_str());
    let format = settings
        .formats
        .iter()
        .find(|format| format.id == id)
        .ok_or_else(|| Error::msg("unknown response format"))?;
    let length = format
        .lengths
        .iter()
        .find(|length| length.length == settings.selected_length)
        .ok_or_else(|| Error::msg("unknown response length"))?;
    Ok(ResponseChoice {
        format_id: format.id.clone(),
        style: format.style.clone(),
        characters: length.characters,
        split_messages: format.split_messages,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn counts(format: &ResponseFormat) -> Vec<u32> {
        format.lengths.iter().map(|item| item.characters).collect()
    }

    #[test]
    fn seeds_formats_and_persists_edits_and_custom_formats() {
        let dir = tempfile::tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        let initial = load(&paths).unwrap();
        assert_eq!(initial.formats.len(), 2);
        assert_eq!(initial.selected_format, LONG_TEXT);
        assert_eq!(initial.selected_length, "normal");
        assert_eq!(initial.formats[0].name, "SMS style text");
        assert_eq!(
            initial.formats[0].style,
            "Write like a short phone message: brief, direct, no scene description."
        );
        assert_eq!(
            initial.formats[1].style,
            "Write a fuller reply with dialogue and a little scene detail."
        );
        assert_eq!(counts(&initial.formats[0]), [80, 160, 280, 360]);
        assert_eq!(counts(&initial.formats[1]), [400, 900, 1600, 2200]);

        for format in &initial.formats {
            for length in &format.lengths {
                let mut selected = initial.clone();
                selected.selected_format = format.id.clone();
                selected.selected_length = length.length.clone();
                save(&paths, &selected).unwrap();
                let choice = choose(&paths, None).unwrap();
                assert_eq!(choice.characters, length.characters);
                assert!(choice.instructions().contains(&format.style));
                assert!(choice
                    .instructions()
                    .contains(&format!("about {} characters", length.characters)));
                assert!(choice.token_allowance(0) > length.characters);
                assert_eq!(choice.token_allowance(20_000), 20_000);
            }
        }

        let mut edited = initial.clone();
        edited.formats[0].style = "  Send a brief note.  ".into();
        edited.formats[0].name = "Ignored rename".into();
        edited.formats[0].lengths[0].characters = 90;
        let mut custom = edited.formats[1].clone();
        custom.id = "letter".into();
        custom.name = "Letter".into();
        custom.style = "Write a friendly letter.".into();
        custom.built_in = true;
        edited.formats.push(custom);
        edited.selected_format = "letter".into();
        edited.selected_length = "short".into();
        let saved = save(&paths, &edited).unwrap();
        assert_eq!(saved.formats[0].style, "Send a brief note.");
        assert_eq!(saved.formats[0].name, "SMS style text");
        assert_eq!(saved.formats[0].lengths[0].characters, 90);
        assert!(!saved.formats[2].built_in);
        assert_eq!(load(&AppPaths::from_home(dir.path())).unwrap(), saved);

        let mut custom_edit = saved.clone();
        custom_edit.formats.remove(0);
        custom_edit.formats[1].name = "Personal letter".into();
        let saved = save(&paths, &custom_edit).unwrap();
        assert_eq!(saved.formats.len(), 3);
        assert_eq!(saved.formats[2].name, "Personal letter");
        assert_eq!(choose(&paths, None).unwrap().format_id, "letter");
        assert_eq!(choose(&paths, Some("short")).unwrap().format_id, SMS);
        assert_eq!(choose(&paths, Some("long")).unwrap().format_id, LONG_TEXT);
        assert_eq!(choose(&paths, Some(" ")).unwrap().format_id, "letter");

        select_legacy(&paths, "short").unwrap();
        assert_eq!(load(&paths).unwrap().selected_format, SMS);
        assert_eq!(load(&paths).unwrap().selected_length, "short");
    }

    #[test]
    fn rejects_invalid_edits_without_changing_saved_data() {
        let dir = tempfile::tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        let mut legacy = Settings::load(&paths).unwrap();
        legacy.conversation_style = "short".into();
        legacy.save(&paths).unwrap();
        let initial = load(&paths).unwrap();
        assert_eq!(initial.selected_format, SMS);

        let changes: Vec<Box<dyn Fn(&mut ResponseSettings)>> = vec![
            Box::new(|v| v.formats[0].id = " ".into()),
            Box::new(|v| v.formats[1].id = SMS.into()),
            Box::new(|v| v.formats[0].name = "".into()),
            Box::new(|v| v.formats[0].style = "  ".into()),
            Box::new(|v| {
                v.formats[0].lengths.pop();
            }),
            Box::new(|v| v.formats[0].lengths[1].length = "short".into()),
            Box::new(|v| v.formats[0].lengths[1].length = "huge".into()),
            Box::new(|v| v.formats[0].lengths[0].characters = 0),
            Box::new(|v| v.formats[0].lengths[0].characters = 10_001),
            Box::new(|v| v.selected_format = "missing".into()),
            Box::new(|v| v.selected_length = "missing".into()),
        ];
        for change in changes {
            let mut invalid = initial.clone();
            invalid.formats[1].style = "Changed before the error.".into();
            change(&mut invalid);
            assert!(save(&paths, &invalid).is_err());
            assert_eq!(load(&paths).unwrap(), initial);
        }

        let conn = store::open(&paths).unwrap();
        conn.execute("UPDATE response_selection SET length = 'missing'", [])
            .unwrap();
        assert!(choose(&paths, None).is_err());
        conn.pragma_update(None, "foreign_keys", false).unwrap();
        conn.execute("UPDATE response_selection SET format_id = 'missing'", [])
            .unwrap();
        assert!(choose(&paths, None).is_err());
    }
}
