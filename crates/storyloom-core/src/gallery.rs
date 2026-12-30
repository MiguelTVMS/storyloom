use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};

use crate::chats::Chat;
use crate::conversation::SCENE_IMAGE_PROMPT;
use crate::error::{Error, Result};
use crate::media::MediaResult;
use crate::paths::AppPaths;
use crate::profiles::new_id;
use crate::store::{self, now_ms};

/// Holds its own copy of the chat name and prompt, so it stays readable after the chat is gone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct GalleryRecord {
    pub id: String,
    pub profile_id: String,
    pub path: String,
    pub kind: String,
    pub prompt: String,
    pub chat_id: Option<String>,
    pub chat_name: Option<String>,
    pub created_at: i64,
    /// The model and settings that generated this image, when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub generation: Option<crate::image_generation::ImageGeneration>,
}

/// Newest first. Images on stored chats that have no record yet are recorded before listing.
pub fn list_gallery(paths: &AppPaths, profile_id: &str) -> Result<Vec<GalleryRecord>> {
    let mut conn = store::open(paths)?;
    record_stored_chat_images(&mut conn)?;
    let mut stmt = conn.prepare(
        "SELECT id, profile_id, path, kind, prompt, chat_id, chat_name, created_at FROM gallery WHERE profile_id = ?1 ORDER BY created_at DESC, rowid DESC",
    )?;
    let rows = stmt.query_map(params![profile_id], |row| {
        Ok(GalleryRecord {
            id: row.get(0)?,
            profile_id: row.get(1)?,
            path: row.get(2)?,
            kind: row.get(3)?,
            prompt: row.get(4)?,
            chat_id: row.get(5)?,
            chat_name: row.get(6)?,
            created_at: row.get(7)?,
            generation: None,
        })
    })?;
    let mut records = rows.collect::<std::result::Result<Vec<_>, _>>()?;
    for record in &mut records {
        record.generation = crate::image_generation::for_gallery(paths, &conn, &record.path)?;
    }
    Ok(records)
}

pub fn record_chat_image(paths: &AppPaths, chat: &Chat, image: &MediaResult) -> Result<()> {
    let conn = store::open(paths)?;
    let created_at = now_ms();
    for profile_id in chat.user_profile_ids.iter().chain(&chat.ai_profile_ids) {
        insert_record(
            &conn,
            &GalleryRecord {
                id: new_id("gallery"),
                profile_id: profile_id.clone(),
                path: image.path.to_string_lossy().into(),
                kind: image.kind.clone(),
                prompt: image.prompt.clone(),
                chat_id: Some(chat.id.clone()),
                chat_name: Some(chat.name.clone()),
                created_at,
                generation: None,
            },
        )?;
    }
    Ok(())
}

/// `prompt` is what the user typed. The prompt sent to the model also carries the profile.
pub fn record_profile_image(
    paths: &AppPaths,
    profile_id: &str,
    image: &MediaResult,
    prompt: &str,
) -> Result<GalleryRecord> {
    let mut record = GalleryRecord {
        id: new_id("gallery"),
        profile_id: profile_id.to_string(),
        path: image.path.to_string_lossy().into(),
        kind: image.kind.clone(),
        prompt: prompt.to_string(),
        chat_id: None,
        chat_name: None,
        created_at: now_ms(),
        generation: None,
    };
    let conn = store::open(paths)?;
    insert_record(&conn, &record)?;
    record.generation = crate::image_generation::for_gallery(paths, &conn, &record.path)?;
    Ok(record)
}

pub(crate) fn record_upload(paths: &AppPaths, record: &GalleryRecord) -> Result<()> {
    insert_record(&store::open(paths)?, record)
}

// A branch repeats the image paths of its source chat, so one file is kept once per profile.
fn insert_record(conn: &Connection, record: &GalleryRecord) -> Result<()> {
    conn.execute(
        "INSERT INTO gallery(id, profile_id, path, kind, prompt, chat_id, chat_name, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
         ON CONFLICT(profile_id, path) DO NOTHING",
        params![
            record.id,
            record.profile_id,
            record.path,
            record.kind,
            record.prompt,
            record.chat_id,
            record.chat_name,
            record.created_at
        ],
    )?;
    Ok(())
}

// Messages do not store the image prompt. The button always used one prompt and a user request
// used the user's last message. A prompt written by the model was not kept, so it stays empty.
fn record_stored_chat_images(conn: &mut Connection) -> Result<()> {
    let tx = conn.transaction()?;
    let mut stmt = tx.prepare(
        "SELECT c.user_profile_ids, c.ai_profile_ids, m.image_path,
            CASE m.media_source
                WHEN 'button' THEN ?1
                WHEN 'user' THEN COALESCE((
                    SELECT u.text FROM messages u
                    WHERE u.chat_id = m.chat_id AND u.role = 'user' AND u.hidden = 0
                        AND u.seq < m.seq AND (u.active = 1 OR m.active = 0)
                    ORDER BY u.seq DESC LIMIT 1
                ), ?1)
                ELSE ''
            END,
            c.id, c.name, m.created_at
         FROM messages m JOIN chats c ON c.id = m.chat_id
         WHERE TRIM(COALESCE(m.image_path, '')) <> ''
         ORDER BY m.created_at, m.rowid",
    )?;
    let found: Vec<(String, String, GalleryRecord)> = stmt
        .query_map(params![SCENE_IMAGE_PROMPT], |row| {
            Ok((
                row.get(0)?,
                row.get(1)?,
                GalleryRecord {
                    path: row.get(2)?,
                    kind: "image".into(),
                    prompt: row.get(3)?,
                    chat_id: row.get(4)?,
                    chat_name: row.get(5)?,
                    created_at: row.get(6)?,
                    ..GalleryRecord::default()
                },
            ))
        })?
        .collect::<std::result::Result<Vec<_>, _>>()?;
    drop(stmt);
    for (users, ais, image) in found {
        let users: Vec<String> = serde_json::from_str(&users)?;
        let ais: Vec<String> = serde_json::from_str(&ais)?;
        for profile_id in users.into_iter().chain(ais) {
            if was_removed(&tx, &profile_id, &image.path)? {
                continue;
            }
            insert_record(
                &tx,
                &GalleryRecord {
                    id: new_id("gallery"),
                    profile_id,
                    ..image.clone()
                },
            )?;
        }
    }
    tx.commit()?;
    Ok(())
}

fn was_removed(conn: &Connection, profile_id: &str, path: &str) -> Result<bool> {
    let count: i64 = conn.query_row(
        "SELECT COUNT(*) FROM gallery_removed WHERE profile_id = ?1 AND path = ?2",
        params![profile_id, path],
        |row| row.get(0),
    )?;
    Ok(count > 0)
}

fn gallery_by_id(conn: &Connection, id: &str) -> Result<GalleryRecord> {
    conn.query_row(
        "SELECT id, profile_id, path, kind, prompt, chat_id, chat_name, created_at FROM gallery WHERE id = ?1",
        params![id],
        |row| {
            Ok(GalleryRecord {
                id: row.get(0)?,
                profile_id: row.get(1)?,
                path: row.get(2)?,
                kind: row.get(3)?,
                prompt: row.get(4)?,
                chat_id: row.get(5)?,
                chat_name: row.get(6)?,
                created_at: row.get(7)?,
            generation: None,
            })
        },
    )
    .map_err(|_| Error::msg(format!("gallery item {id} was not found")))
}

fn path_is_inside_home(paths: &AppPaths, path: &str) -> bool {
    let home = paths
        .home
        .canonicalize()
        .unwrap_or_else(|_| paths.home.clone());
    let candidate = std::path::Path::new(path);
    let resolved = candidate
        .canonicalize()
        .unwrap_or_else(|_| candidate.to_path_buf());
    resolved.starts_with(&home)
}

/// Removes one gallery item. The file is deleted when no other gallery item still uses it.
pub fn delete_gallery_item(paths: &AppPaths, id: &str) -> Result<()> {
    let conn = store::open(paths)?;
    let record = gallery_by_id(&conn, id)?;
    conn.execute("DELETE FROM gallery WHERE id = ?1", params![record.id])?;
    conn.execute(
        "INSERT OR IGNORE INTO gallery_removed(profile_id, path) VALUES (?1, ?2)",
        params![record.profile_id, record.path],
    )?;
    let remaining: i64 = conn.query_row(
        "SELECT COUNT(*) FROM gallery WHERE path = ?1",
        params![record.path],
        |row| row.get(0),
    )?;
    drop(conn);
    crate::profiles::forget_gallery_reference(paths, &record.id, &record.path, remaining == 0)?;
    if remaining == 0 {
        crate::image_generation::forget(paths, std::path::Path::new(&record.path))?;
        let conn = store::open(paths)?;
        conn.execute(
            "UPDATE messages SET image_path = NULL WHERE image_path = ?1",
            params![record.path],
        )?;
        if path_is_inside_home(paths, &record.path) {
            crate::image_mark::forget(paths, std::path::Path::new(&record.path));
            let _ = std::fs::remove_file(&record.path);
        }
    }
    Ok(())
}

/// The app has no command that deletes a chat, so tests remove its rows directly.
#[cfg(test)]
pub(crate) fn remove_chat_rows(paths: &AppPaths, chat_id: &str) {
    let conn = store::open(paths).unwrap();
    conn.execute("DELETE FROM messages WHERE chat_id = ?1", params![chat_id])
        .unwrap();
    conn.execute("DELETE FROM chats WHERE id = ?1", params![chat_id])
        .unwrap();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chats::{branch_chat, chat_by_id, rollback_chat, ChatMessage};
    use tempfile::tempdir;

    fn message(
        id: &str,
        role: &str,
        text: &str,
        image: Option<(&str, &str)>,
        at: i64,
    ) -> ChatMessage {
        ChatMessage {
            id: id.into(),
            role: role.into(),
            speaker_id: role.into(),
            text: text.into(),
            created_at: at,
            image_path: image.map(|(path, _)| path.into()),
            media_source: image.map(|(_, source)| source.into()),
            ..ChatMessage::default()
        }
    }

    fn older_chat() -> Chat {
        Chat {
            id: "chat-1".into(),
            name: "Harbor".into(),
            user_profile_ids: vec!["u".into()],
            ai_profile_ids: vec!["a".into()],
            messages: vec![
                message("m1", "user", "Show me the boat", None, 1),
                message("m2", "assistant", "", Some(("boat.png", "user")), 2),
                message("m3", "assistant", "", Some(("scene.png", "button")), 3),
                message(
                    "m4",
                    "assistant",
                    "Look.",
                    Some(("lantern.png", "model")),
                    4,
                ),
            ],
            ..Chat::default()
        }
    }

    fn images(paths: &AppPaths, profile_id: &str) -> Vec<(String, String)> {
        list_gallery(paths, profile_id)
            .unwrap()
            .into_iter()
            .map(|record| (record.path, record.prompt))
            .collect()
    }

    #[test]
    fn lists_images_from_older_chats_and_keeps_them_after_the_chat_is_removed() {
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        store::save_new_chat(&paths, &older_chat()).unwrap();
        let expected: Vec<(String, String)> = [
            ("lantern.png", ""),
            ("scene.png", "current scene"),
            ("boat.png", "Show me the boat"),
        ]
        .map(|(path, prompt)| (path.to_string(), prompt.to_string()))
        .to_vec();
        assert_eq!(images(&paths, "u"), expected);
        assert_eq!(images(&paths, "a"), expected);
        assert!(images(&paths, "someone-else").is_empty());
        let before = list_gallery(&paths, "a").unwrap();
        assert_eq!(before[0].chat_id.as_deref(), Some("chat-1"));
        assert_eq!(before[0].chat_name.as_deref(), Some("Harbor"));
        assert_eq!(before[0].created_at, 4);
        assert_eq!(before[0].kind, "image");

        remove_chat_rows(&paths, "chat-1");
        assert!(chat_by_id(&paths, "chat-1").is_err());
        assert_eq!(list_gallery(&paths, "a").unwrap(), before);
        assert_eq!(images(&paths, "u"), expected);
    }

    #[test]
    fn a_branch_does_not_repeat_images_and_a_rollback_does_not_drop_them() {
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        store::save_new_chat(&paths, &older_chat()).unwrap();
        branch_chat(&paths, "chat-1", "m4").unwrap();
        rollback_chat(&paths, "chat-1", "m1").unwrap();
        let records = list_gallery(&paths, "a").unwrap();
        assert_eq!(records.len(), 3);
        assert!(records
            .iter()
            .all(|record| record.chat_id.as_deref() == Some("chat-1")));
        assert_eq!(records[2].prompt, "Show me the boat");
    }

    #[test]
    fn deleting_a_gallery_item_removes_the_file_only_after_the_last_copy() {
        let dir = tempdir().unwrap();
        let paths = AppPaths::from_home(dir.path());
        paths.ensure_layout().unwrap();
        let photo = paths.home.join("outputs").join("boat.png");
        std::fs::create_dir_all(photo.parent().unwrap()).unwrap();
        std::fs::write(&photo, b"png").unwrap();
        let path = photo.to_string_lossy().to_string();
        let mut chat = older_chat();
        chat.messages[1].image_path = Some(path.clone());
        chat.messages[2].image_path = None;
        chat.messages[3].image_path = None;
        store::save_new_chat(&paths, &chat).unwrap();
        let first = list_gallery(&paths, "u").unwrap();
        let second = list_gallery(&paths, "a").unwrap();
        assert_eq!(first.len(), 1);
        assert_eq!(second.len(), 1);
        crate::profiles::save_profile(
            &paths,
            serde_json::from_value(serde_json::json!({
                "id": "a",
                "kind": "ai",
                "name": "Mara",
                "base_image_ids": [second[0].id.clone()],
            }))
            .unwrap(),
        )
        .unwrap();
        delete_gallery_item(&paths, &second[0].id).unwrap();
        assert!(photo.exists());
        assert!(list_gallery(&paths, "a").unwrap().is_empty());
        assert_eq!(list_gallery(&paths, "u").unwrap().len(), 1);
        assert_eq!(
            chat_by_id(&paths, "chat-1").unwrap().messages[1]
                .image_path
                .as_deref(),
            Some(path.as_str())
        );
        assert!(crate::profiles::profile_by_id(&paths, "a")
            .unwrap()
            .base_image_ids
            .is_empty());
        delete_gallery_item(&paths, &first[0].id).unwrap();
        assert!(!photo.exists());
        assert!(list_gallery(&paths, "u").unwrap().is_empty());
        assert!(chat_by_id(&paths, "chat-1").unwrap().messages[1]
            .image_path
            .is_none());
        assert!(delete_gallery_item(&paths, "missing").is_err());
    }
}
