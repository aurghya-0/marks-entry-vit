use rusqlite::{params, Connection};

use super::model::{decode_ids, encode_ids, Section};

/// Sections of a batch, in their saved order.
pub fn load_sections(conn: &Connection, group_id: i64) -> rusqlite::Result<Vec<Section>> {
    let mut stmt = conn.prepare(
        "SELECT id, label, start_roll, end_roll FROM sections WHERE group_id = ?1 ORDER BY position, id",
    )?;
    let rows = stmt.query_map([group_id], |r| {
        Ok(Section { id: r.get(0)?, label: r.get(1)?, start_roll: r.get(2)?, end_roll: r.get(3)? })
    })?;
    rows.collect()
}

/// Adds a section (when `id` is `None`) or updates an existing one.
pub fn save_section(
    conn: &Connection,
    group_id: i64,
    id: Option<i64>,
    label: &str,
    start_roll: &str,
    end_roll: &str,
) -> rusqlite::Result<i64> {
    let label = label.trim();
    let start_roll = start_roll.trim();
    let end_roll = end_roll.trim();
    if let Some(id) = id {
        conn.execute(
            "UPDATE sections SET label = ?1, start_roll = ?2, end_roll = ?3 WHERE id = ?4",
            params![label, start_roll, end_roll, id],
        )?;
        return Ok(id);
    }
    let position: i64 = conn
        .query_row(
            "SELECT COALESCE(MAX(position), -1) + 1 FROM sections WHERE group_id = ?1",
            [group_id],
            |r| r.get(0),
        )
        .unwrap_or(0);
    conn.execute(
        "INSERT INTO sections (group_id, label, start_roll, end_roll, position) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![group_id, label, start_roll, end_roll, position],
    )?;
    Ok(conn.last_insert_rowid())
}

pub fn delete_section(conn: &Connection, id: i64) -> rusqlite::Result<()> {
    let group_id: Option<i64> = conn
        .query_row("SELECT group_id FROM sections WHERE id = ?1", [id], |r| r.get(0))
        .ok();
    conn.execute("DELETE FROM sections WHERE id = ?1", [id])?;
    // Exams that had selected this section fall back to the remaining ones (or all).
    if let Some(gid) = group_id {
        let affected: Vec<(i64, String)> = conn
            .prepare("SELECT id, section_ids FROM batches WHERE group_id = ?1 AND section_ids != ''")?
            .query_map([gid], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<Result<_, _>>()?;
        for (bid, raw) in affected {
            let kept: Vec<i64> = decode_ids(&raw).into_iter().filter(|sid| *sid != id).collect();
            conn.execute(
                "UPDATE batches SET section_ids = ?1 WHERE id = ?2",
                params![encode_ids(&kept), bid],
            )?;
        }
    }
    Ok(())
}

/// The section a roll number falls into (the first matching range wins).
pub fn section_for_roll<'a>(sections: &'a [Section], roll: &str) -> Option<&'a Section> {
    sections.iter().find(|s| s.contains(roll))
}
