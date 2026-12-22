use rusqlite::{params, Connection};

use super::model::Subject;

/// The subject catalog of a batch: every subject of its semester profile is
/// shared across all batches of that profile.
pub fn load_subjects(conn: &Connection, group_id: i64) -> rusqlite::Result<Vec<Subject>> {
    let profile_id = super::profiles::profile_id_for_group(conn, group_id).unwrap_or(0);
    let mut out = Vec::new();
    if profile_id > 0 {
        let mut stmt = conn.prepare(
            "SELECT id, name, code FROM subjects WHERE profile_id = ?1 ORDER BY position, id",
        )?;
        out = stmt
            .query_map([profile_id], |r| Ok(Subject { id: r.get(0)?, name: r.get(1)?, code: r.get(2)? }))?
            .collect::<Result<_, _>>()?;
    }
    if out.is_empty() {
        let mut stmt = conn.prepare(
            "SELECT id, name, code FROM subjects WHERE group_id = ?1 ORDER BY position, id",
        )?;
        out = stmt
            .query_map([group_id], |r| Ok(Subject { id: r.get(0)?, name: r.get(1)?, code: r.get(2)? }))?
            .collect::<Result<_, _>>()?;
    }
    Ok(out)
}

/// Adds a subject (when `id` is `None`) or updates one. Codes are stored uppercase.
/// Adding a subject that already exists in the profile returns the existing one.
pub fn save_subject(
    conn: &Connection,
    group_id: i64,
    id: Option<i64>,
    name: &str,
    code: &str,
) -> rusqlite::Result<i64> {
    let name = name.trim();
    let code = code.trim().to_ascii_uppercase();
    let profile_id = super::profiles::profile_id_for_group(conn, group_id).unwrap_or(0);
    if let Some(id) = id {
        conn.execute(
            "UPDATE subjects SET name = ?1, code = ?2, profile_id = NULLIF(?3, 0) WHERE id = ?4",
            params![name, code, profile_id, id],
        )?;
        return Ok(id);
    }
    if profile_id > 0 {
        let existing: Option<i64> = conn
            .query_row(
                "SELECT id FROM subjects WHERE profile_id = ?1
                   AND ((code != '' AND lower(code) = lower(?2)) OR (?2 = '' AND lower(name) = lower(?3)))
                 ORDER BY id LIMIT 1",
                params![profile_id, code, name],
                |r| r.get(0),
            )
            .ok();
        if let Some(id) = existing {
            conn.execute(
                "UPDATE subjects SET name = ?1, code = ?2 WHERE id = ?3 AND (code = '' OR name = '')",
                params![name, code, id],
            )?;
            return Ok(id);
        }
    }
    let position: i64 = conn
        .query_row(
            "SELECT COALESCE(MAX(position), -1) + 1 FROM subjects WHERE profile_id = NULLIF(?1, 0) OR group_id = ?2",
            params![profile_id, group_id],
            |r| r.get(0),
        )
        .unwrap_or(0);
    conn.execute(
        "INSERT INTO subjects (group_id, profile_id, name, code, position) VALUES (?1, NULLIF(?2, 0), ?3, ?4, ?5)",
        params![group_id, profile_id, name, code, position],
    )?;
    Ok(conn.last_insert_rowid())
}

/// Deletes a subject; its assessments keep their marks but lose the subject link.
pub fn delete_subject(conn: &Connection, id: i64) -> rusqlite::Result<()> {
    conn.execute("DELETE FROM subjects WHERE id = ?1", [id])?;
    Ok(())
}

/// Finds a subject by code or name (case-insensitive) in the batch's shared
/// catalog, creating it when `raw` is a new non-empty name. Empty input means
/// "no subject". `Name (CODE)` labels are understood too.
pub fn resolve_subject(conn: &Connection, group_id: i64, raw: &str) -> rusqlite::Result<Option<i64>> {
    let raw = raw.trim();
    if raw.is_empty() || group_id <= 0 {
        return Ok(None);
    }
    let profile_id = super::profiles::profile_id_for_group(conn, group_id).unwrap_or(0);
    let mut candidates = vec![raw.to_string()];
    if raw.ends_with(')') {
        if let Some(open) = raw.rfind('(') {
            let code = raw[open + 1..raw.len() - 1].trim();
            let name = raw[..open].trim();
            if !code.is_empty() {
                candidates.push(code.to_string());
            }
            if !name.is_empty() {
                candidates.push(name.to_string());
            }
        }
    }
    let scope = if profile_id > 0 {
        "(profile_id = ?1)".to_string()
    } else {
        "(group_id = ?1)".to_string()
    };
    let scope_id = if profile_id > 0 { profile_id } else { group_id };
    for candidate in &candidates {
        let by_code: Option<i64> = conn
            .query_row(
                &format!("SELECT id FROM subjects WHERE {scope} AND lower(code) = lower(?2) LIMIT 1"),
                params![scope_id, candidate],
                |r| r.get(0),
            )
            .ok();
        if let Some(id) = by_code {
            return Ok(Some(id));
        }
    }
    for candidate in &candidates {
        let by_name: Option<i64> = conn
            .query_row(
                &format!("SELECT id FROM subjects WHERE {scope} AND lower(name) = lower(?2) LIMIT 1"),
                params![scope_id, candidate],
                |r| r.get(0),
            )
            .ok();
        if let Some(id) = by_name {
            return Ok(Some(id));
        }
    }
    let id = save_subject(conn, group_id, None, raw, "")?;
    Ok(Some(id))
}
