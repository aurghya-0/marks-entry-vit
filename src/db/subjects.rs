use rusqlite::{params, Connection};

use super::model::Subject;

/// Subjects of a batch, in their saved order.
pub fn load_subjects(conn: &Connection, group_id: i64) -> rusqlite::Result<Vec<Subject>> {
    let mut stmt = conn.prepare(
        "SELECT id, name, code FROM subjects WHERE group_id = ?1 ORDER BY position, id",
    )?;
    let rows = stmt.query_map([group_id], |r| {
        Ok(Subject { id: r.get(0)?, name: r.get(1)?, code: r.get(2)? })
    })?;
    rows.collect()
}

/// Adds a subject (when `id` is `None`) or updates one. Codes are stored uppercase.
pub fn save_subject(
    conn: &Connection,
    group_id: i64,
    id: Option<i64>,
    name: &str,
    code: &str,
) -> rusqlite::Result<i64> {
    let name = name.trim();
    let code = code.trim().to_ascii_uppercase();
    if let Some(id) = id {
        conn.execute(
            "UPDATE subjects SET name = ?1, code = ?2 WHERE id = ?3",
            params![name, code, id],
        )?;
        return Ok(id);
    }
    let position: i64 = conn
        .query_row(
            "SELECT COALESCE(MAX(position), -1) + 1 FROM subjects WHERE group_id = ?1",
            [group_id],
            |r| r.get(0),
        )
        .unwrap_or(0);
    conn.execute(
        "INSERT INTO subjects (group_id, name, code, position) VALUES (?1, ?2, ?3, ?4)",
        params![group_id, name, code, position],
    )?;
    Ok(conn.last_insert_rowid())
}

/// Deletes a subject; its assessments keep their marks but lose the subject link.
pub fn delete_subject(conn: &Connection, id: i64) -> rusqlite::Result<()> {
    conn.execute("DELETE FROM subjects WHERE id = ?1", [id])?;
    Ok(())
}

/// Finds a subject by code or name (case-insensitive), creating it when `raw`
/// is a new non-empty name. Empty input means "no subject". `Name (CODE)` labels
/// are understood too.
pub fn resolve_subject(conn: &Connection, group_id: i64, raw: &str) -> rusqlite::Result<Option<i64>> {
    let raw = raw.trim();
    if raw.is_empty() || group_id <= 0 {
        return Ok(None);
    }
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
    for candidate in &candidates {
        let by_code: Option<i64> = conn
            .query_row(
                "SELECT id FROM subjects WHERE group_id = ?1 AND lower(code) = lower(?2) LIMIT 1",
                params![group_id, candidate],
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
                "SELECT id FROM subjects WHERE group_id = ?1 AND lower(name) = lower(?2) LIMIT 1",
                params![group_id, candidate],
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
