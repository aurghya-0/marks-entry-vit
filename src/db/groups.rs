use std::collections::HashMap;

use rusqlite::{params, Connection};

use super::model::ProjectGroup;

/// Project groups of a batch with their member counts, ordered by group number.
pub fn load_project_groups(conn: &Connection, group_id: i64) -> rusqlite::Result<Vec<ProjectGroup>> {
    let mut stmt = conn.prepare(
        "SELECT pg.id, pg.number, pg.title,
                (SELECT COUNT(*) FROM student_project_groups s
                 WHERE s.group_id = pg.group_id AND s.group_number = pg.number)
         FROM project_groups pg WHERE pg.group_id = ?1 ORDER BY pg.id",
    )?;
    let rows = stmt.query_map([group_id], |r| {
        Ok(ProjectGroup { id: r.get(0)?, number: r.get(1)?, title: r.get(2)?, members: r.get::<_, i64>(3)? as usize })
    })?;
    rows.collect()
}

/// Adds a project group (when `old_number` is `None`) or updates one, moving its
/// student assignments along when the group number changes.
pub fn save_project_group(
    conn: &Connection,
    group_id: i64,
    old_number: Option<&str>,
    number: &str,
    title: &str,
) -> rusqlite::Result<()> {
    let number = number.trim().to_ascii_uppercase();
    let title = title.trim();
    let tx = conn.unchecked_transaction()?;
    match old_number {
        Some(old) if old != number.as_str() => {
            tx.execute(
                "UPDATE project_groups SET number = ?1, title = ?2 WHERE group_id = ?3 AND number = ?4",
                params![number, title, group_id, old],
            )?;
            tx.execute(
                "UPDATE student_project_groups SET group_number = ?1 WHERE group_id = ?2 AND group_number = ?3",
                params![number, group_id, old],
            )?;
        }
        Some(_) => {
            tx.execute(
                "UPDATE project_groups SET title = ?1 WHERE group_id = ?2 AND number = ?3",
                params![title, group_id, number],
            )?;
        }
        None => {
            tx.execute(
                "INSERT INTO project_groups (group_id, number, title) VALUES (?1, ?2, ?3)",
                params![group_id, number, title],
            )?;
        }
    }
    tx.commit()
}

/// Removes a project group and clears the group number of its students.
pub fn delete_project_group(conn: &Connection, group_id: i64, number: &str) -> rusqlite::Result<()> {
    let tx = conn.unchecked_transaction()?;
    tx.execute(
        "UPDATE student_project_groups SET group_number = '' WHERE group_id = ?1 AND group_number = ?2",
        params![group_id, number],
    )?;
    tx.execute(
        "DELETE FROM project_groups WHERE group_id = ?1 AND number = ?2",
        params![group_id, number],
    )?;
    tx.commit()
}

/// Roll number (lowercased) -> project group number, for a batch.
pub fn load_student_groups(conn: &Connection, group_id: i64) -> rusqlite::Result<HashMap<String, String>> {
    let mut stmt = conn.prepare(
        "SELECT roll_key, group_number FROM student_project_groups WHERE group_id = ?1 AND group_number != ''",
    )?;
    let rows = stmt.query_map([group_id], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
    rows.collect()
}

/// Sets (or clears, when `number` is empty) one student's project group.
pub fn set_student_group(
    conn: &Connection,
    group_id: i64,
    roll: &str,
    number: &str,
) -> rusqlite::Result<()> {
    let key = roll.trim().to_ascii_lowercase();
    if key.is_empty() {
        return Ok(());
    }
    let number = number.trim().to_ascii_uppercase();
    if number.is_empty() {
        conn.execute(
            "DELETE FROM student_project_groups WHERE group_id = ?1 AND roll_key = ?2",
            params![group_id, key],
        )?;
    } else {
        conn.execute(
            "INSERT INTO student_project_groups (group_id, roll_key, group_number) VALUES (?1, ?2, ?3)
             ON CONFLICT(group_id, roll_key) DO UPDATE SET group_number = excluded.group_number",
            params![group_id, key, number],
        )?;
    }
    Ok(())
}

/// Project title for a group number, if the group exists.
pub fn project_title<'a>(groups: &'a [ProjectGroup], number: &str) -> Option<&'a str> {
    groups
        .iter()
        .find(|g| g.number == number.trim())
        .map(|g| g.title.as_str())
        .filter(|t| !t.trim().is_empty())
}
