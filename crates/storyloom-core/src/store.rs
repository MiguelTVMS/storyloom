use std::sync::Once;
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::chats::{Chat, ChatMessage};
use crate::error::{Error, Result};
use crate::memory::Memory;
use crate::paths::AppPaths;

static VEC_INIT: Once = Once::new();

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredMessage {
    pub id: String,
    pub chat_id: String,
    pub role: String,
    pub speaker_id: String,
    pub text: String,
    pub created_at: i64,
    pub seq: i64,
    pub active: bool,
    #[serde(default)]
    pub hidden: bool,
    #[serde(default)]
    pub image_path: Option<String>,
    #[serde(default)]
    pub media_source: Option<String>,
    #[serde(default)]
    pub image_accepted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Summary {
    pub id: String,
    pub chat_id: String,
    pub text: String,
    pub level: i64,
    pub parent_id: Option<String>,
    pub stale: bool,
    pub created_at: i64,
    pub token_estimate: i64,
    pub source_message_ids: Vec<String>,
    pub source_summary_ids: Vec<String>,
}

pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|value| value.as_millis() as i64)
        .unwrap_or(0)
}

pub fn register_vec() {
    VEC_INIT.call_once(|| unsafe {
        rusqlite::ffi::sqlite3_auto_extension(Some(std::mem::transmute(
            sqlite_vec::sqlite3_vec_init as *const (),
        )));
    });
}

pub fn open(paths: &AppPaths) -> Result<Connection> {
    paths.ensure_layout()?;
    register_vec();
    let conn = Connection::open(paths.db_path())?;
    conn.pragma_update(None, "foreign_keys", true)?;
    migrate(&conn)?;
    ensure_conversation_columns(&conn)?;
    import_chats_json(paths, &conn)?;
    Ok(conn)
}

pub fn vec_available(conn: &Connection) -> bool {
    conn.query_row("select vec_version()", [], |row| row.get::<_, String>(0))
        .is_ok()
}

fn migrate(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        r#"
        CREATE TABLE IF NOT EXISTS meta (
            key TEXT PRIMARY KEY,
            value TEXT NOT NULL
        );
        CREATE TABLE IF NOT EXISTS chats (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            user_profile_ids TEXT NOT NULL,
            ai_profile_ids TEXT NOT NULL
        );
        CREATE TABLE IF NOT EXISTS messages (
            id TEXT PRIMARY KEY,
            chat_id TEXT NOT NULL,
            role TEXT NOT NULL,
            speaker_id TEXT NOT NULL,
            text TEXT NOT NULL,
            created_at INTEGER NOT NULL,
            seq INTEGER NOT NULL,
            active INTEGER NOT NULL DEFAULT 1,
            revision INTEGER NOT NULL DEFAULT 1
        );
        CREATE TABLE IF NOT EXISTS message_history (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            message_id TEXT NOT NULL,
            chat_id TEXT NOT NULL,
            text TEXT NOT NULL,
            created_at INTEGER NOT NULL,
            reason TEXT NOT NULL
        );
        CREATE TABLE IF NOT EXISTS summaries (
            id TEXT PRIMARY KEY,
            chat_id TEXT NOT NULL,
            text TEXT NOT NULL,
            level INTEGER NOT NULL,
            parent_id TEXT,
            stale INTEGER NOT NULL DEFAULT 0,
            created_at INTEGER NOT NULL,
            token_estimate INTEGER NOT NULL
        );
        CREATE TABLE IF NOT EXISTS summary_sources (
            summary_id TEXT NOT NULL,
            source_kind TEXT NOT NULL,
            source_id TEXT NOT NULL
        );
        CREATE TABLE IF NOT EXISTS memories (
            id TEXT PRIMARY KEY,
            chat_id TEXT,
            persona_id TEXT,
            scope TEXT NOT NULL,
            kind TEXT NOT NULL,
            text TEXT NOT NULL,
            pinned INTEGER NOT NULL DEFAULT 0,
            user_edited INTEGER NOT NULL DEFAULT 0,
            superseded_by TEXT,
            stale INTEGER NOT NULL DEFAULT 0,
            created_at INTEGER NOT NULL,
            source_message_ids TEXT NOT NULL
        );
        CREATE TABLE IF NOT EXISTS gallery (
            id TEXT PRIMARY KEY,
            profile_id TEXT NOT NULL,
            path TEXT NOT NULL,
            kind TEXT NOT NULL,
            prompt TEXT NOT NULL,
            chat_id TEXT,
            chat_name TEXT,
            created_at INTEGER NOT NULL,
            UNIQUE (profile_id, path)
        );
        CREATE TABLE IF NOT EXISTS gallery_removed (
            profile_id TEXT NOT NULL,
            path TEXT NOT NULL,
            PRIMARY KEY (profile_id, path)
        );
        CREATE TABLE IF NOT EXISTS embeddings (
            owner_kind TEXT NOT NULL,
            owner_id TEXT NOT NULL,
            model_id TEXT NOT NULL,
            dim INTEGER NOT NULL,
            vector BLOB NOT NULL,
            PRIMARY KEY (owner_kind, owner_id, model_id)
        );
        CREATE VIRTUAL TABLE IF NOT EXISTS messages_fts USING fts5(
            text,
            message_id UNINDEXED,
            chat_id UNINDEXED,
            tokenize = 'unicode61 remove_diacritics 2'
        );
        CREATE VIRTUAL TABLE IF NOT EXISTS memories_fts USING fts5(
            text,
            memory_id UNINDEXED,
            tokenize = 'unicode61 remove_diacritics 2'
        );
        CREATE VIRTUAL TABLE IF NOT EXISTS summaries_fts USING fts5(
            text,
            summary_id UNINDEXED,
            chat_id UNINDEXED,
            tokenize = 'unicode61 remove_diacritics 2'
        );
        "#,
    )?;
    Ok(())
}

fn ensure_conversation_columns(conn: &Connection) -> Result<()> {
    add_column(conn, "chats", "conversation_style", "TEXT")?;
    add_column(conn, "chats", "scene_descriptions", "INTEGER")?;
    add_column(conn, "chats", "media_frequency", "TEXT")?;
    add_column(conn, "chats", "helper", "INTEGER NOT NULL DEFAULT 0")?;
    add_column(conn, "messages", "hidden", "INTEGER NOT NULL DEFAULT 0")?;
    add_column(conn, "messages", "image_path", "TEXT")?;
    add_column(conn, "messages", "media_source", "TEXT")?;
    add_column(
        conn,
        "messages",
        "image_accepted",
        "INTEGER NOT NULL DEFAULT 0",
    )?;
    add_column(conn, "memories", "origin", "TEXT NOT NULL DEFAULT ''")?;
    add_column(conn, "memories", "bank_id", "TEXT")?;
    add_column(conn, "memories", "tense", "TEXT NOT NULL DEFAULT 'current'")?;
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS memory_banks (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            created_at INTEGER NOT NULL
        );
        CREATE TABLE IF NOT EXISTS bank_summaries (
            id TEXT PRIMARY KEY,
            bank_id TEXT NOT NULL,
            text TEXT NOT NULL,
            created_at INTEGER NOT NULL
        );",
    )?;
    add_column(conn, "memories", "edited_by", "TEXT")?;
    add_column(conn, "bank_summaries", "edited_by", "TEXT")?;
    conn.execute(
        "UPDATE memories SET origin = CASE WHEN user_edited = 1 THEN 'user' ELSE 'model' END WHERE origin = ''",
        [],
    )?;
    Ok(())
}

fn add_column(conn: &Connection, table: &str, column: &str, decl: &str) -> Result<()> {
    let mut stmt = conn.prepare(&format!("PRAGMA table_info({table})"))?;
    let names = stmt.query_map([], |row| row.get::<_, String>(1))?;
    for name in names {
        if name? == column {
            return Ok(());
        }
    }
    conn.execute(
        &format!("ALTER TABLE {table} ADD COLUMN {column} {decl}"),
        [],
    )?;
    Ok(())
}

fn import_chats_json(paths: &AppPaths, conn: &Connection) -> Result<()> {
    let imported: Option<String> = conn
        .query_row(
            "SELECT value FROM meta WHERE key = 'chats_json_imported'",
            [],
            |row| row.get(0),
        )
        .optional()?;
    if imported.as_deref() == Some("1") {
        return Ok(());
    }
    let path = paths.chats_path();
    if path.exists() {
        let chats: Vec<Chat> = serde_json::from_str(&std::fs::read_to_string(path)?)?;
        for chat in chats {
            insert_chat(conn, &chat)?;
            for (index, message) in chat.messages.iter().enumerate() {
                insert_message_row(
                    conn,
                    &chat.id,
                    message,
                    (index as i64) + 1,
                    if message.created_at == 0 {
                        now_ms()
                    } else {
                        message.created_at
                    },
                    true,
                )?;
            }
        }
    }
    conn.execute(
        "INSERT OR REPLACE INTO meta(key, value) VALUES ('chats_json_imported', '1')",
        [],
    )?;
    Ok(())
}

fn insert_chat(conn: &Connection, chat: &Chat) -> Result<()> {
    conn.execute(
        "INSERT OR IGNORE INTO chats(id, name, user_profile_ids, ai_profile_ids, conversation_style, scene_descriptions, media_frequency) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            chat.id,
            chat.name,
            serde_json::to_string(&chat.user_profile_ids)?,
            serde_json::to_string(&chat.ai_profile_ids)?,
            chat.conversation_style,
            chat.scene_descriptions.map(|value| if value { 1 } else { 0 }),
            chat.media_frequency
        ],
    )?;
    Ok(())
}

fn insert_message_row(
    conn: &Connection,
    chat_id: &str,
    message: &ChatMessage,
    seq: i64,
    created_at: i64,
    active: bool,
) -> Result<()> {
    conn.execute(
        "INSERT OR IGNORE INTO messages(id, chat_id, role, speaker_id, text, created_at, seq, active, revision, hidden, image_path, media_source, image_accepted)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 1, ?9, ?10, ?11, ?12)",
        params![
            message.id,
            chat_id,
            message.role,
            message.speaker_id,
            message.text,
            created_at,
            seq,
            if active { 1 } else { 0 },
            if message.hidden { 1 } else { 0 },
            message.image_path,
            message.media_source,
            if message.image_accepted { 1 } else { 0 }
        ],
    )?;
    if !message.hidden {
        index_message(conn, &message.id, chat_id, &message.text)?;
    }
    Ok(())
}

pub fn index_message(conn: &Connection, message_id: &str, chat_id: &str, text: &str) -> Result<()> {
    conn.execute(
        "DELETE FROM messages_fts WHERE message_id = ?1",
        params![message_id],
    )?;
    conn.execute(
        "INSERT INTO messages_fts(text, message_id, chat_id) VALUES (?1, ?2, ?3)",
        params![text, message_id, chat_id],
    )?;
    Ok(())
}

pub fn index_memory(conn: &Connection, memory_id: &str, text: &str) -> Result<()> {
    conn.execute(
        "DELETE FROM memories_fts WHERE memory_id = ?1",
        params![memory_id],
    )?;
    conn.execute(
        "INSERT INTO memories_fts(text, memory_id) VALUES (?1, ?2)",
        params![text, memory_id],
    )?;
    Ok(())
}

pub fn index_summary(conn: &Connection, summary_id: &str, chat_id: &str, text: &str) -> Result<()> {
    conn.execute(
        "DELETE FROM summaries_fts WHERE summary_id = ?1",
        params![summary_id],
    )?;
    conn.execute(
        "INSERT INTO summaries_fts(text, summary_id, chat_id) VALUES (?1, ?2, ?3)",
        params![text, summary_id, chat_id],
    )?;
    Ok(())
}

pub fn list_chats(paths: &AppPaths) -> Result<Vec<Chat>> {
    let conn = open(paths)?;
    let mut stmt = conn.prepare(
        "SELECT id, name, user_profile_ids, ai_profile_ids, conversation_style, scene_descriptions, media_frequency, helper FROM chats",
    )?;
    let rows = stmt.query_map([], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, String>(2)?,
            row.get::<_, String>(3)?,
            row.get::<_, Option<String>>(4)?,
            row.get::<_, Option<i64>>(5)?,
            row.get::<_, Option<String>>(6)?,
            row.get::<_, i64>(7)?,
        ))
    })?;
    let mut chats = Vec::new();
    for row in rows {
        let (id, name, users, ais, style, scenes, media, helper) = row?;
        chats.push(Chat {
            messages: active_messages(&conn, &id)?,
            id,
            name,
            user_profile_ids: serde_json::from_str(&users)?,
            ai_profile_ids: serde_json::from_str(&ais)?,
            conversation_style: style.filter(|value| !value.trim().is_empty()),
            scene_descriptions: scenes.map(|value| value != 0),
            media_frequency: media.filter(|value| !value.trim().is_empty()),
            helper: helper != 0,
        });
    }
    Ok(chats)
}

pub fn chat_by_id(paths: &AppPaths, id: &str) -> Result<Chat> {
    list_chats(paths)?
        .into_iter()
        .find(|chat| chat.id == id)
        .ok_or_else(|| Error::msg(format!("chat {id} was not found")))
}

pub fn save_new_chat(paths: &AppPaths, chat: &Chat) -> Result<()> {
    let conn = open(paths)?;
    conn.execute(
        "INSERT INTO chats(id, name, user_profile_ids, ai_profile_ids, conversation_style, scene_descriptions, media_frequency, helper) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            chat.id,
            chat.name,
            serde_json::to_string(&chat.user_profile_ids)?,
            serde_json::to_string(&chat.ai_profile_ids)?,
            chat.conversation_style,
            chat.scene_descriptions.map(|value| if value { 1 } else { 0 }),
            chat.media_frequency,
            if chat.helper { 1 } else { 0 }
        ],
    )?;
    for (index, message) in chat.messages.iter().enumerate() {
        insert_message_row(
            &conn,
            &chat.id,
            message,
            (index as i64) + 1,
            if message.created_at == 0 {
                now_ms()
            } else {
                message.created_at
            },
            true,
        )?;
    }
    Ok(())
}

pub fn update_chat_conversation(
    paths: &AppPaths,
    chat_id: &str,
    conversation_style: Option<&str>,
    scene_descriptions: Option<bool>,
    media_frequency: Option<&str>,
) -> Result<Chat> {
    let conn = open(paths)?;
    let changed = conn.execute(
        "UPDATE chats SET conversation_style = ?1, scene_descriptions = ?2, media_frequency = ?3 WHERE id = ?4",
        params![
            conversation_style,
            scene_descriptions.map(|value| if value { 1 } else { 0 }),
            media_frequency,
            chat_id
        ],
    )?;
    if changed == 0 {
        return Err(Error::msg(format!("chat {chat_id} was not found")));
    }
    drop(conn);
    chat_by_id(paths, chat_id)
}

pub fn accept_chat_image(paths: &AppPaths, chat_id: &str, message_id: &str) -> Result<Chat> {
    let conn = open(paths)?;
    let path: Option<String> = conn
        .query_row(
            "SELECT image_path FROM messages WHERE chat_id = ?1 AND id = ?2 AND active = 1",
            params![chat_id, message_id],
            |row| row.get(0),
        )
        .optional()?;
    match path {
        Some(value) if !value.trim().is_empty() => {}
        Some(_) | None => {
            return Err(Error::msg("that message has no image to accept"));
        }
    }
    conn.execute(
        "UPDATE messages SET image_accepted = 1 WHERE chat_id = ?1 AND id = ?2",
        params![chat_id, message_id],
    )?;
    drop(conn);
    chat_by_id(paths, chat_id)
}

pub fn rename_chat(paths: &AppPaths, id: &str, name: &str) -> Result<Chat> {
    let conn = open(paths)?;
    let changed = conn.execute(
        "UPDATE chats SET name = ?1 WHERE id = ?2",
        params![name, id],
    )?;
    if changed == 0 {
        return Err(Error::msg(format!("chat {id} was not found")));
    }
    drop(conn);
    chat_by_id(paths, id)
}

pub fn delete_chat(paths: &AppPaths, id: &str, delete_memories: bool) -> Result<()> {
    chat_by_id(paths, id)?;
    let conn = open(paths)?;
    let message_ids: Vec<String> = {
        let mut stmt = conn.prepare("SELECT id FROM messages WHERE chat_id = ?1")?;
        let rows = stmt.query_map(params![id], |row| row.get(0))?;
        rows.collect::<std::result::Result<Vec<_>, _>>()?
    };
    for message_id in &message_ids {
        conn.execute(
            "DELETE FROM messages_fts WHERE message_id = ?1",
            params![message_id],
        )?;
    }
    conn.execute("DELETE FROM messages WHERE chat_id = ?1", params![id])?;
    conn.execute(
        "DELETE FROM message_history WHERE chat_id = ?1",
        params![id],
    )?;
    let summary_ids: Vec<String> = {
        let mut stmt = conn.prepare("SELECT id FROM summaries WHERE chat_id = ?1")?;
        let rows = stmt.query_map(params![id], |row| row.get(0))?;
        rows.collect::<std::result::Result<Vec<_>, _>>()?
    };
    for summary_id in &summary_ids {
        conn.execute(
            "DELETE FROM summary_sources WHERE summary_id = ?1",
            params![summary_id],
        )?;
        conn.execute(
            "DELETE FROM summaries_fts WHERE summary_id = ?1",
            params![summary_id],
        )?;
        conn.execute(
            "DELETE FROM embeddings WHERE owner_kind = 'summary' AND owner_id = ?1",
            params![summary_id],
        )?;
    }
    conn.execute("DELETE FROM summaries WHERE chat_id = ?1", params![id])?;
    if delete_memories {
        let memory_ids: Vec<String> = {
            let mut stmt = conn.prepare("SELECT id FROM memories WHERE chat_id = ?1")?;
            let rows = stmt.query_map(params![id], |row| row.get(0))?;
            rows.collect::<std::result::Result<Vec<_>, _>>()?
        };
        for memory_id in &memory_ids {
            conn.execute(
                "DELETE FROM memories_fts WHERE memory_id = ?1",
                params![memory_id],
            )?;
            conn.execute(
                "DELETE FROM embeddings WHERE owner_kind = 'memory' AND owner_id = ?1",
                params![memory_id],
            )?;
        }
        conn.execute("DELETE FROM memories WHERE chat_id = ?1", params![id])?;
    }
    conn.execute("DELETE FROM chats WHERE id = ?1", params![id])?;
    Ok(())
}

pub fn append_message(paths: &AppPaths, chat_id: &str, message: &ChatMessage) -> Result<Chat> {
    let conn = open(paths)?;
    chat_exists(&conn, chat_id)?;
    let seq: i64 = conn.query_row(
        "SELECT COALESCE(MAX(seq), 0) + 1 FROM messages WHERE chat_id = ?1",
        params![chat_id],
        |row| row.get(0),
    )?;
    insert_message_row(
        &conn,
        chat_id,
        message,
        seq,
        if message.created_at == 0 {
            now_ms()
        } else {
            message.created_at
        },
        true,
    )?;
    drop(conn);
    chat_by_id(paths, chat_id)
}

pub fn edit_message(paths: &AppPaths, chat_id: &str, message_id: &str, text: &str) -> Result<Chat> {
    let conn = open(paths)?;
    chat_exists(&conn, chat_id)?;
    let current: Option<String> = conn
        .query_row(
            "SELECT text FROM messages WHERE chat_id = ?1 AND id = ?2 AND active = 1",
            params![chat_id, message_id],
            |row| row.get(0),
        )
        .optional()?;
    let current =
        current.ok_or_else(|| Error::msg(format!("message {message_id} was not found")))?;
    conn.execute(
        "INSERT INTO message_history(message_id, chat_id, text, created_at, reason) VALUES (?1, ?2, ?3, ?4, 'edit')",
        params![message_id, chat_id, current, now_ms()],
    )?;
    conn.execute(
        "UPDATE messages SET text = ?1, revision = revision + 1 WHERE id = ?2",
        params![text, message_id],
    )?;
    index_message(&conn, message_id, chat_id, text)?;
    drop(conn);
    chat_by_id(paths, chat_id)
}

pub fn deactivate_after(
    paths: &AppPaths,
    chat_id: &str,
    keep_seq: i64,
    reason: &str,
) -> Result<Chat> {
    let conn = open(paths)?;
    chat_exists(&conn, chat_id)?;
    let mut stmt = conn
        .prepare("SELECT id, text FROM messages WHERE chat_id = ?1 AND active = 1 AND seq > ?2")?;
    let rows = stmt.query_map(params![chat_id, keep_seq], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
    })?;
    let mut dropped = Vec::new();
    for row in rows {
        dropped.push(row?);
    }
    drop(stmt);
    for (id, text) in dropped {
        conn.execute(
            "INSERT INTO message_history(message_id, chat_id, text, created_at, reason) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![id, chat_id, text, now_ms(), reason],
        )?;
        conn.execute("UPDATE messages SET active = 0 WHERE id = ?1", params![id])?;
    }
    drop(conn);
    chat_by_id(paths, chat_id)
}

pub fn message_seq(paths: &AppPaths, chat_id: &str, message_id: &str) -> Result<i64> {
    let conn = open(paths)?;
    conn.query_row(
        "SELECT seq FROM messages WHERE chat_id = ?1 AND id = ?2 AND active = 1",
        params![chat_id, message_id],
        |row| row.get(0),
    )
    .optional()?
    .ok_or_else(|| Error::msg(format!("message {message_id} was not found")))
}

pub fn all_messages(paths: &AppPaths, chat_id: &str) -> Result<Vec<StoredMessage>> {
    let conn = open(paths)?;
    load_messages(&conn, chat_id, false)
}

pub fn active_stored_messages(paths: &AppPaths, chat_id: &str) -> Result<Vec<StoredMessage>> {
    let conn = open(paths)?;
    load_messages(&conn, chat_id, true)
}

fn active_messages(conn: &Connection, chat_id: &str) -> Result<Vec<ChatMessage>> {
    Ok(load_messages(conn, chat_id, true)?
        .into_iter()
        .map(|message| ChatMessage {
            id: message.id,
            role: message.role,
            speaker_id: message.speaker_id,
            text: message.text,
            created_at: message.created_at,
            hidden: message.hidden,
            image_path: message.image_path,
            media_source: message.media_source,
            image_accepted: message.image_accepted,
        })
        .collect())
}

fn load_messages(
    conn: &Connection,
    chat_id: &str,
    active_only: bool,
) -> Result<Vec<StoredMessage>> {
    let sql = if active_only {
        "SELECT id, chat_id, role, speaker_id, text, created_at, seq, active, hidden, image_path, media_source, image_accepted FROM messages WHERE chat_id = ?1 AND active = 1 ORDER BY seq"
    } else {
        "SELECT id, chat_id, role, speaker_id, text, created_at, seq, active, hidden, image_path, media_source, image_accepted FROM messages WHERE chat_id = ?1 ORDER BY seq"
    };
    let mut stmt = conn.prepare(sql)?;
    let rows = stmt.query_map(params![chat_id], |row| {
        Ok(StoredMessage {
            id: row.get(0)?,
            chat_id: row.get(1)?,
            role: row.get(2)?,
            speaker_id: row.get(3)?,
            text: row.get(4)?,
            created_at: row.get(5)?,
            seq: row.get(6)?,
            active: row.get::<_, i64>(7)? == 1,
            hidden: row.get::<_, i64>(8)? == 1,
            image_path: row.get(9)?,
            media_source: row.get(10)?,
            image_accepted: row.get::<_, i64>(11)? == 1,
        })
    })?;
    let mut messages = Vec::new();
    for row in rows {
        messages.push(row?);
    }
    Ok(messages)
}

fn chat_exists(conn: &Connection, chat_id: &str) -> Result<()> {
    let found: Option<String> = conn
        .query_row(
            "SELECT id FROM chats WHERE id = ?1",
            params![chat_id],
            |row| row.get(0),
        )
        .optional()?;
    if found.is_none() {
        return Err(Error::msg(format!("chat {chat_id} was not found")));
    }
    Ok(())
}

pub fn insert_summary(paths: &AppPaths, summary: &Summary) -> Result<()> {
    let conn = open(paths)?;
    conn.execute(
        "INSERT INTO summaries(id, chat_id, text, level, parent_id, stale, created_at, token_estimate)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            summary.id,
            summary.chat_id,
            summary.text,
            summary.level,
            summary.parent_id,
            if summary.stale { 1 } else { 0 },
            summary.created_at,
            summary.token_estimate
        ],
    )?;
    for id in &summary.source_message_ids {
        conn.execute(
            "INSERT INTO summary_sources(summary_id, source_kind, source_id) VALUES (?1, 'message', ?2)",
            params![summary.id, id],
        )?;
    }
    for id in &summary.source_summary_ids {
        conn.execute(
            "INSERT INTO summary_sources(summary_id, source_kind, source_id) VALUES (?1, 'summary', ?2)",
            params![summary.id, id],
        )?;
        conn.execute(
            "UPDATE summaries SET parent_id = ?1 WHERE id = ?2",
            params![summary.id, id],
        )?;
    }
    index_summary(&conn, &summary.id, &summary.chat_id, &summary.text)?;
    Ok(())
}

pub fn list_summaries(paths: &AppPaths, chat_id: &str) -> Result<Vec<Summary>> {
    let conn = open(paths)?;
    let mut stmt = conn.prepare(
        "SELECT id, chat_id, text, level, parent_id, stale, created_at, token_estimate FROM summaries WHERE chat_id = ?1 ORDER BY created_at, id",
    )?;
    let rows = stmt.query_map(params![chat_id], |row| {
        Ok(Summary {
            id: row.get(0)?,
            chat_id: row.get(1)?,
            text: row.get(2)?,
            level: row.get(3)?,
            parent_id: row.get(4)?,
            stale: row.get::<_, i64>(5)? == 1,
            created_at: row.get(6)?,
            token_estimate: row.get(7)?,
            source_message_ids: Vec::new(),
            source_summary_ids: Vec::new(),
        })
    })?;
    let mut summaries = Vec::new();
    for row in rows {
        let mut summary = row?;
        summary.source_message_ids = source_ids(&conn, &summary.id, "message")?;
        summary.source_summary_ids = source_ids(&conn, &summary.id, "summary")?;
        summaries.push(summary);
    }
    Ok(summaries)
}

fn source_ids(conn: &Connection, summary_id: &str, kind: &str) -> Result<Vec<String>> {
    let mut stmt = conn.prepare(
        "SELECT source_id FROM summary_sources WHERE summary_id = ?1 AND source_kind = ?2",
    )?;
    let rows = stmt.query_map(params![summary_id, kind], |row| row.get(0))?;
    let mut ids = Vec::new();
    for row in rows {
        ids.push(row?);
    }
    Ok(ids)
}

pub fn mark_summaries_stale(paths: &AppPaths, chat_id: &str, message_ids: &[String]) -> Result<()> {
    let conn = open(paths)?;
    for message_id in message_ids {
        conn.execute(
            "UPDATE summaries SET stale = 1 WHERE chat_id = ?1 AND id IN (
                SELECT summary_id FROM summary_sources WHERE source_kind = 'message' AND source_id = ?2
            )",
            params![chat_id, message_id],
        )?;
    }
    Ok(())
}

pub fn delete_stale_summaries(paths: &AppPaths, chat_id: &str) -> Result<()> {
    let conn = open(paths)?;
    let mut stmt = conn.prepare("SELECT id FROM summaries WHERE chat_id = ?1 AND stale = 1")?;
    let ids: Vec<String> = stmt
        .query_map(params![chat_id], |row| row.get(0))?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    drop(stmt);
    for id in ids {
        conn.execute(
            "DELETE FROM summary_sources WHERE summary_id = ?1",
            params![id],
        )?;
        conn.execute(
            "DELETE FROM summaries_fts WHERE summary_id = ?1",
            params![id],
        )?;
        conn.execute("DELETE FROM summaries WHERE id = ?1", params![id])?;
        conn.execute(
            "UPDATE summaries SET parent_id = NULL WHERE parent_id = ?1",
            params![id],
        )?;
    }
    Ok(())
}

pub fn insert_memory(paths: &AppPaths, memory: &Memory) -> Result<()> {
    let conn = open(paths)?;
    conn.execute(
        "INSERT INTO memories(id, chat_id, persona_id, scope, kind, text, pinned, user_edited, superseded_by, stale, created_at, source_message_ids, origin, bank_id, tense, edited_by)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16)",
        params![
            memory.id,
            memory.chat_id,
            memory.persona_id,
            memory.scope,
            memory.kind,
            memory.text,
            if memory.pinned { 1 } else { 0 },
            if memory.user_edited { 1 } else { 0 },
            memory.superseded_by,
            if memory.stale { 1 } else { 0 },
            memory.created_at,
            serde_json::to_string(&memory.source_message_ids)?,
            if memory.origin.trim().is_empty() {
                if memory.user_edited { "user" } else { "model" }
            } else {
                memory.origin.as_str()
            },
            memory.bank_id,
            if memory.tense.trim().is_empty() {
                "current"
            } else {
                memory.tense.as_str()
            },
            memory.edited_by,
        ],
    )?;
    index_memory(&conn, &memory.id, &memory.text)?;
    Ok(())
}

pub fn update_memory(paths: &AppPaths, memory: &Memory) -> Result<()> {
    let conn = open(paths)?;
    let changed = conn.execute(
        "UPDATE memories SET chat_id = ?2, persona_id = ?3, scope = ?4, kind = ?5, text = ?6, pinned = ?7, user_edited = ?8, superseded_by = ?9, stale = ?10, source_message_ids = ?11, origin = ?12, bank_id = ?13, tense = ?14,
        edited_by = CASE WHEN text <> ?6 THEN CASE WHEN ?12 = 'model' THEN 'model' ELSE 'user' END ELSE edited_by END
        WHERE id = ?1",
        params![
            memory.id,
            memory.chat_id,
            memory.persona_id,
            memory.scope,
            memory.kind,
            memory.text,
            if memory.pinned { 1 } else { 0 },
            if memory.user_edited { 1 } else { 0 },
            memory.superseded_by,
            if memory.stale { 1 } else { 0 },
            serde_json::to_string(&memory.source_message_ids)?,
            if memory.origin.trim().is_empty() {
                if memory.user_edited { "user" } else { "model" }
            } else {
                memory.origin.as_str()
            },
            memory.bank_id,
            if memory.tense.trim().is_empty() {
                "current"
            } else {
                memory.tense.as_str()
            },
        ],
    )?;
    if changed == 0 {
        return Err(Error::msg(format!("memory {} was not found", memory.id)));
    }
    index_memory(&conn, &memory.id, &memory.text)?;
    Ok(())
}

pub fn delete_memory(paths: &AppPaths, id: &str) -> Result<()> {
    let conn = open(paths)?;
    conn.execute("DELETE FROM memories_fts WHERE memory_id = ?1", params![id])?;
    conn.execute(
        "DELETE FROM embeddings WHERE owner_kind = 'memory' AND owner_id = ?1",
        params![id],
    )?;
    let changed = conn.execute("DELETE FROM memories WHERE id = ?1", params![id])?;
    if changed == 0 {
        return Err(Error::msg(format!("memory {id} was not found")));
    }
    Ok(())
}

pub fn memory_by_id(paths: &AppPaths, id: &str) -> Result<Memory> {
    list_memories(paths, None, None)?
        .into_iter()
        .find(|memory| memory.id == id)
        .ok_or_else(|| Error::msg(format!("memory {id} was not found")))
}

pub fn list_memories(
    paths: &AppPaths,
    chat_id: Option<&str>,
    persona_id: Option<&str>,
) -> Result<Vec<Memory>> {
    let conn = open(paths)?;
    let mut stmt = conn.prepare(
        "SELECT id, chat_id, persona_id, scope, kind, text, pinned, user_edited, superseded_by, stale, created_at, source_message_ids, origin, bank_id, tense, edited_by FROM memories ORDER BY created_at, id",
    )?;
    let rows = stmt.query_map([], |row| {
        Ok(Memory {
            id: row.get(0)?,
            chat_id: row.get(1)?,
            persona_id: row.get(2)?,
            scope: row.get(3)?,
            kind: row.get(4)?,
            text: row.get(5)?,
            pinned: row.get::<_, i64>(6)? == 1,
            user_edited: row.get::<_, i64>(7)? == 1,
            superseded_by: row.get(8)?,
            stale: row.get::<_, i64>(9)? == 1,
            created_at: row.get(10)?,
            source_message_ids: serde_json::from_str(&row.get::<_, String>(11)?)
                .unwrap_or_default(),
            origin: {
                let origin: String = row.get(12)?;
                if origin.trim().is_empty() {
                    if row.get::<_, i64>(7)? == 1 {
                        "user".into()
                    } else {
                        "model".into()
                    }
                } else {
                    origin
                }
            },
            bank_id: row.get(13)?,
            edited_by: row.get(15)?,
            tense: {
                let tense: String = row.get(14).unwrap_or_else(|_| "current".into());
                if tense.trim().is_empty() {
                    if row.get::<_, Option<String>>(8)?.is_some() {
                        "past".into()
                    } else {
                        "current".into()
                    }
                } else {
                    tense
                }
            },
        })
    })?;
    let mut memories = Vec::new();
    for row in rows {
        let memory = row?;
        let chat_ok = chat_id
            .map(|id| {
                memory.chat_id.as_deref() == Some(id)
                    || (memory.scope == "persona" && persona_id.is_some())
            })
            .unwrap_or(true);
        let persona_ok = persona_id
            .map(|id| memory.persona_id.as_deref() == Some(id) || chat_id.is_some())
            .unwrap_or(true);
        if chat_id.is_none() && persona_id.is_none() {
            memories.push(memory);
            continue;
        }
        if chat_id.is_some() && memory.chat_id.as_deref() == chat_id {
            memories.push(memory);
            continue;
        }
        if persona_id.is_some()
            && memory.scope == "persona"
            && memory.persona_id.as_deref() == persona_id
        {
            memories.push(memory);
            continue;
        }
        let _ = (chat_ok, persona_ok);
    }
    Ok(memories)
}

pub fn mark_memories_stale(paths: &AppPaths, chat_id: &str, message_ids: &[String]) -> Result<()> {
    let memories = list_memories(paths, Some(chat_id), None)?;
    for mut memory in memories {
        if memory.user_edited {
            continue;
        }
        if memory
            .source_message_ids
            .iter()
            .any(|id| message_ids.iter().any(|changed| changed == id))
        {
            memory.stale = true;
            update_memory(paths, &memory)?;
        }
    }
    Ok(())
}

pub fn delete_stale_memories(paths: &AppPaths, chat_id: &str) -> Result<()> {
    for memory in list_memories(paths, Some(chat_id), None)? {
        if memory.stale && !memory.user_edited {
            delete_memory(paths, &memory.id)?;
        }
    }
    Ok(())
}

pub fn copy_memories_for_branch(
    paths: &AppPaths,
    source_chat: &str,
    dest_chat: &str,
    id_map: &[(String, String)],
) -> Result<()> {
    let kept: Vec<String> = id_map.iter().map(|(old, _)| old.clone()).collect();
    for memory in list_memories(paths, Some(source_chat), None)? {
        if memory.source_message_ids.is_empty()
            || memory
                .source_message_ids
                .iter()
                .all(|id| kept.iter().any(|kept_id| kept_id == id))
        {
            let mut copied = memory.clone();
            copied.id = crate::profiles::new_id("memory");
            copied.chat_id = Some(dest_chat.to_string());
            copied.source_message_ids = memory
                .source_message_ids
                .iter()
                .map(|id| {
                    id_map
                        .iter()
                        .find(|(old, _)| old == id)
                        .map(|(_, new)| new.clone())
                        .unwrap_or_else(|| id.clone())
                })
                .collect();
            insert_memory(paths, &copied)?;
        }
    }
    Ok(())
}

pub fn copy_summaries_for_branch(
    paths: &AppPaths,
    source_chat: &str,
    dest_chat: &str,
    id_map: &[(String, String)],
) -> Result<()> {
    let kept: Vec<String> = id_map.iter().map(|(old, _)| old.clone()).collect();
    let mut summary_map = Vec::new();
    for summary in list_summaries(paths, source_chat)? {
        if summary.stale {
            continue;
        }
        if !summary.source_message_ids.is_empty()
            && summary
                .source_message_ids
                .iter()
                .all(|id| kept.iter().any(|kept_id| kept_id == id))
        {
            let new_id = crate::profiles::new_id("summary");
            summary_map.push((summary.id.clone(), new_id.clone()));
            let copied = Summary {
                id: new_id,
                chat_id: dest_chat.to_string(),
                text: summary.text,
                level: summary.level,
                parent_id: None,
                stale: false,
                created_at: summary.created_at,
                token_estimate: summary.token_estimate,
                source_message_ids: summary
                    .source_message_ids
                    .iter()
                    .map(|id| {
                        id_map
                            .iter()
                            .find(|(old, _)| old == id)
                            .map(|(_, new)| new.clone())
                            .unwrap_or_else(|| id.clone())
                    })
                    .collect(),
                source_summary_ids: Vec::new(),
            };
            insert_summary(paths, &copied)?;
        }
    }
    let _ = summary_map;
    Ok(())
}

pub fn put_embedding(
    paths: &AppPaths,
    owner_kind: &str,
    owner_id: &str,
    model_id: &str,
    vector: &[f32],
) -> Result<()> {
    let conn = open(paths)?;
    let blob: Vec<u8> = vector
        .iter()
        .flat_map(|value| value.to_le_bytes())
        .collect();
    conn.execute(
        "INSERT OR REPLACE INTO embeddings(owner_kind, owner_id, model_id, dim, vector) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![owner_kind, owner_id, model_id, vector.len() as i64, blob],
    )?;
    Ok(())
}

pub fn embedding_model(paths: &AppPaths) -> Result<Option<String>> {
    let conn = open(paths)?;
    Ok(conn
        .query_row(
            "SELECT value FROM meta WHERE key = 'embedding_model'",
            [],
            |row| row.get(0),
        )
        .optional()?)
}

pub fn set_embedding_model(paths: &AppPaths, model_id: &str) -> Result<()> {
    let conn = open(paths)?;
    conn.execute(
        "INSERT OR REPLACE INTO meta(key, value) VALUES ('embedding_model', ?1)",
        params![model_id],
    )?;
    Ok(())
}

pub fn set_embedding_error(paths: &AppPaths, error: Option<&str>) -> Result<()> {
    let conn = open(paths)?;
    match error {
        Some(error) => conn.execute(
            "INSERT OR REPLACE INTO meta(key, value) VALUES ('embedding_error', ?1)",
            params![error],
        )?,
        None => conn.execute("DELETE FROM meta WHERE key = 'embedding_error'", [])?,
    };
    Ok(())
}

pub fn embedding_error(paths: &AppPaths) -> Result<Option<String>> {
    let conn = open(paths)?;
    let mut statement = conn.prepare("SELECT value FROM meta WHERE key = 'embedding_error'")?;
    let mut rows = statement.query([])?;
    match rows.next()? {
        Some(row) => Ok(Some(row.get(0)?)),
        None => Ok(None),
    }
}

pub fn clear_embeddings(paths: &AppPaths) -> Result<()> {
    let conn = open(paths)?;
    conn.execute("DELETE FROM embeddings", [])?;
    Ok(())
}

pub fn nearest_embeddings(
    paths: &AppPaths,
    owner_kind: &str,
    model_id: &str,
    query: &[f32],
    limit: usize,
) -> Result<Vec<(String, f64)>> {
    let conn = open(paths)?;
    if !vec_available(&conn) {
        return Ok(Vec::new());
    }
    let blob: Vec<u8> = query.iter().flat_map(|value| value.to_le_bytes()).collect();
    let mut stmt = conn.prepare(
        "SELECT owner_id, vec_distance_cosine(vector, ?1) FROM embeddings
         WHERE owner_kind = ?2 AND model_id = ?3 AND dim = ?4
         ORDER BY 2 LIMIT ?5",
    )?;
    let rows = stmt.query_map(
        params![blob, owner_kind, model_id, query.len() as i64, limit as i64],
        |row| Ok((row.get::<_, String>(0)?, row.get::<_, f64>(1)?)),
    )?;
    let mut hits = Vec::new();
    for row in rows {
        hits.push(row?);
    }
    Ok(hits)
}

pub fn search_messages_fts(
    paths: &AppPaths,
    chat_id: Option<&str>,
    query: &str,
) -> Result<Vec<(String, String, String)>> {
    let conn = open(paths)?;
    if query.trim().is_empty() {
        return Ok(Vec::new());
    }
    let mut hits = Vec::new();
    if let Some(chat_id) = chat_id {
        let mut stmt = conn.prepare(
            "SELECT message_id, chat_id, text FROM messages_fts WHERE chat_id = ?1 AND messages_fts MATCH ?2",
        )?;
        let rows = stmt.query_map(params![chat_id, query], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?))
        })?;
        for row in rows {
            hits.push(row?);
        }
    } else {
        let mut stmt = conn.prepare(
            "SELECT message_id, chat_id, text FROM messages_fts WHERE messages_fts MATCH ?1",
        )?;
        let rows = stmt.query_map(params![query], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?))
        })?;
        for row in rows {
            hits.push(row?);
        }
    }
    Ok(hits)
}

pub fn search_memories_fts(paths: &AppPaths, query: &str) -> Result<Vec<String>> {
    let conn = open(paths)?;
    if query.trim().is_empty() {
        return Ok(Vec::new());
    }
    let mut stmt =
        conn.prepare("SELECT memory_id FROM memories_fts WHERE memories_fts MATCH ?1")?;
    let rows = stmt.query_map(params![query], |row| row.get(0))?;
    let mut ids = Vec::new();
    for row in rows {
        ids.push(row?);
    }
    Ok(ids)
}

pub fn message_history_count(paths: &AppPaths, chat_id: &str) -> Result<i64> {
    let conn = open(paths)?;
    Ok(conn.query_row(
        "SELECT COUNT(*) FROM message_history WHERE chat_id = ?1",
        params![chat_id],
        |row| row.get(0),
    )?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::memory::Memory;
    use tempfile::tempdir;

    #[test]
    fn opens_schema_and_reports_vec() {
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        let conn = open(&paths).unwrap();
        assert!(vec_available(&conn));
        assert!(paths.db_path().is_file());
        let again = open(&paths).unwrap();
        assert!(vec_available(&again));
    }

    #[test]
    fn imports_chats_json_once() {
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        paths.ensure_layout().unwrap();
        std::fs::write(
            paths.chats_path(),
            r#"[{"id":"chat-1","name":"Imported","user_profile_ids":["u"],"ai_profile_ids":["a"],"messages":[{"id":"msg-1","role":"user","speaker_id":"u","text":"Olá coração"}]}]"#,
        )
        .unwrap();
        let chats = list_chats(&paths).unwrap();
        assert_eq!(chats.len(), 1);
        assert_eq!(chats[0].messages[0].text, "Olá coração");
        std::fs::write(paths.chats_path(), "[]").unwrap();
        assert_eq!(list_chats(&paths).unwrap().len(), 1);
    }

    #[test]
    fn keeps_history_when_messages_change() {
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        let chat = Chat {
            id: "chat-1".into(),
            name: "Harbor".into(),
            user_profile_ids: vec!["u".into()],
            ai_profile_ids: vec!["a".into()],
            messages: Vec::new(),
            ..Chat::default()
        };
        save_new_chat(&paths, &chat).unwrap();
        append_message(
            &paths,
            "chat-1",
            &ChatMessage {
                id: "msg-1".into(),
                role: "user".into(),
                speaker_id: "u".into(),
                text: "Hello".into(),
                created_at: 1,
                ..ChatMessage::default()
            },
        )
        .unwrap();
        append_message(
            &paths,
            "chat-1",
            &ChatMessage {
                id: "msg-2".into(),
                role: "assistant".into(),
                speaker_id: "a".into(),
                text: "Hi".into(),
                created_at: 2,
                ..ChatMessage::default()
            },
        )
        .unwrap();
        edit_message(&paths, "chat-1", "msg-1", "Hello again").unwrap();
        deactivate_after(&paths, "chat-1", 1, "rollback").unwrap();
        assert_eq!(chat_by_id(&paths, "chat-1").unwrap().messages.len(), 1);
        assert_eq!(all_messages(&paths, "chat-1").unwrap().len(), 2);
        assert!(message_history_count(&paths, "chat-1").unwrap() >= 2);
        assert!(chat_by_id(&paths, "missing").is_err());
        assert!(rename_chat(&paths, "missing", "X").is_err());
        assert!(append_message(
            &paths,
            "missing",
            &ChatMessage {
                id: "m".into(),
                role: "user".into(),
                speaker_id: "u".into(),
                text: "x".into(),
                created_at: 0,
                ..ChatMessage::default()
            }
        )
        .is_err());
        assert!(edit_message(&paths, "chat-1", "missing", "x").is_err());
        assert!(message_seq(&paths, "chat-1", "missing").is_err());
    }

    #[test]
    fn stores_summaries_memories_and_embeddings() {
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        save_new_chat(
            &paths,
            &Chat {
                id: "chat-1".into(),
                name: "Harbor".into(),
                user_profile_ids: vec!["u".into()],
                ai_profile_ids: vec!["a".into()],
                messages: Vec::new(),
                ..Chat::default()
            },
        )
        .unwrap();
        insert_summary(
            &paths,
            &Summary {
                id: "sum-1".into(),
                chat_id: "chat-1".into(),
                text: "They met at the harbor.".into(),
                level: 0,
                parent_id: None,
                stale: false,
                created_at: 1,
                token_estimate: 8,
                source_message_ids: vec!["msg-1".into()],
                source_summary_ids: Vec::new(),
            },
        )
        .unwrap();
        insert_summary(
            &paths,
            &Summary {
                id: "sum-2".into(),
                chat_id: "chat-1".into(),
                text: "Harbor evening.".into(),
                level: 1,
                parent_id: None,
                stale: false,
                created_at: 2,
                token_estimate: 4,
                source_message_ids: Vec::new(),
                source_summary_ids: vec!["sum-1".into()],
            },
        )
        .unwrap();
        assert_eq!(list_summaries(&paths, "chat-1").unwrap().len(), 2);
        mark_summaries_stale(&paths, "chat-1", &["msg-1".into()]).unwrap();
        delete_stale_summaries(&paths, "chat-1").unwrap();
        let memory = Memory {
            id: "mem-1".into(),
            chat_id: Some("chat-1".into()),
            persona_id: Some("a".into()),
            scope: "chat".into(),
            kind: "fact".into(),
            text: "Mara keeps a lantern.".into(),
            pinned: true,
            user_edited: false,
            origin: "model".into(),
            superseded_by: None,
            stale: false,
            created_at: 3,
            source_message_ids: vec!["msg-1".into()],
            bank_id: None,
            tense: "current".into(),
            edited_by: None,
        };
        insert_memory(&paths, &memory).unwrap();
        assert_eq!(memory_by_id(&paths, "mem-1").unwrap().text, memory.text);
        let mut edited = memory.clone();
        edited.text = "Mara keeps a brass lantern.".into();
        edited.user_edited = true;
        update_memory(&paths, &edited).unwrap();
        mark_memories_stale(&paths, "chat-1", &["msg-1".into()]).unwrap();
        delete_stale_memories(&paths, "chat-1").unwrap();
        assert_eq!(
            list_memories(&paths, Some("chat-1"), Some("a"))
                .unwrap()
                .len(),
            1
        );
        copy_memories_for_branch(
            &paths,
            "chat-1",
            "chat-2",
            &[("msg-1".into(), "msg-9".into())],
        )
        .unwrap();
        copy_summaries_for_branch(
            &paths,
            "chat-1",
            "chat-2",
            &[("msg-1".into(), "msg-9".into())],
        )
        .unwrap();
        put_embedding(
            &paths,
            "memory",
            "mem-1",
            "mock-embed",
            &[1.0, 0.0, 0.0, 0.0],
        )
        .unwrap();
        put_embedding(
            &paths,
            "memory",
            "mem-2",
            "mock-embed",
            &[0.0, 1.0, 0.0, 0.0],
        )
        .unwrap();
        let nearest =
            nearest_embeddings(&paths, "memory", "mock-embed", &[1.0, 0.0, 0.0, 0.0], 2).unwrap();
        assert_eq!(nearest[0].0, "mem-1");
        set_embedding_model(&paths, "mock-embed").unwrap();
        assert_eq!(
            embedding_model(&paths).unwrap().as_deref(),
            Some("mock-embed")
        );
        clear_embeddings(&paths).unwrap();
        assert!(
            nearest_embeddings(&paths, "memory", "mock-embed", &[1.0, 0.0, 0.0, 0.0], 2)
                .unwrap()
                .is_empty()
        );
        delete_memory(&paths, "mem-1").unwrap();
        assert!(delete_memory(&paths, "mem-1").is_err());
        assert!(memory_by_id(&paths, "missing").is_err());
        let missing = Memory {
            id: "nope".into(),
            ..edited
        };
        assert!(update_memory(&paths, &missing).is_err());
        assert!(search_messages_fts(&paths, Some("chat-1"), "")
            .unwrap()
            .is_empty());
        assert!(search_memories_fts(&paths, "").unwrap().is_empty());
        assert_eq!(list_memories(&paths, None, None).unwrap().len(), 1);
        assert!(active_stored_messages(&paths, "chat-1").unwrap().is_empty());
    }
}
