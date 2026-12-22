use rusqlite::{params, Connection};

use super::*;

fn profile_from_row(r: &rusqlite::Row) -> rusqlite::Result<Profile> {
    let mut bands = decode_grade_bands(&r.get::<_, String>(2)?);
    if bands.is_empty() {
        bands = default_grade_bands();
    }
    let target_raw: f64 = r.get(3)?;
    let co_target = if target_raw.is_finite() && (1.0..=100.0).contains(&target_raw) {
        target_raw
    } else {
        DEFAULT_CO_TARGET
    };
    Ok(Profile {
        id: r.get(0)?,
        name: r.get(1)?,
        grade_bands: bands,
        co_target,
        theory_pass: r.get::<_, Option<f64>>(4)?.filter(|v| v.is_finite() && (0.0..=100.0).contains(v)),
        practical_pass: r.get::<_, Option<f64>>(5)?.filter(|v| v.is_finite() && (0.0..=100.0).contains(v)),
    })
}

const PROFILE_SELECT: &str = "SELECT id, name, grade_bands, co_target, theory_pass, practical_pass FROM profiles";

/// Returns the default profile id, creating the `Default` profile if none exists.
pub fn ensure_default_profile(conn: &Connection) -> rusqlite::Result<i64> {
    if let Ok(id) = conn.query_row("SELECT id FROM profiles ORDER BY id LIMIT 1", [], |r| r.get(0)) {
        return Ok(id);
    }
    conn.execute("INSERT INTO profiles (name) VALUES ('Default')", [])?;
    Ok(conn.last_insert_rowid())
}

pub fn load_profiles(conn: &Connection) -> rusqlite::Result<Vec<Profile>> {
    let mut stmt = conn.prepare(&format!("{PROFILE_SELECT} ORDER BY id"))?;
    let rows = stmt.query_map([], profile_from_row)?;
    rows.collect()
}

pub fn load_profile(conn: &Connection, id: i64) -> rusqlite::Result<Option<Profile>> {
    match conn.query_row(&format!("{PROFILE_SELECT} WHERE id = ?1"), [id], profile_from_row) {
        Ok(p) => Ok(Some(p)),
        Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
        Err(e) => Err(e),
    }
}

/// The profile a batch belongs to (falling back to the default one).
pub fn profile_id_for_group(conn: &Connection, group_id: i64) -> rusqlite::Result<i64> {
    let raw: Option<i64> = conn
        .query_row("SELECT profile_id FROM course_batches WHERE id = ?1", [group_id], |r| r.get(0))
        .unwrap_or(None);
    match raw {
        Some(id) => Ok(id),
        None => ensure_default_profile(conn),
    }
}

pub fn profile_for_group(conn: &Connection, group_id: i64) -> rusqlite::Result<Option<Profile>> {
    let id = profile_id_for_group(conn, group_id)?;
    load_profile(conn, id)
}

pub fn set_group_profile(conn: &Connection, group_id: i64, profile_id: i64) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE course_batches SET profile_id = ?1 WHERE id = ?2",
        params![profile_id, group_id],
    )?;
    Ok(())
}

/// Adds (`id` None) or updates a profile and returns its id.
pub fn save_profile(
    conn: &Connection,
    id: Option<i64>,
    name: &str,
    grade_bands: &[GradeBand],
    co_target: f64,
    theory_pass: Option<f64>,
    practical_pass: Option<f64>,
) -> rusqlite::Result<i64> {
    let name = name.trim();
    let bands = encode_grade_bands(grade_bands);
    let target = co_target.clamp(1.0, 100.0);
    if let Some(id) = id {
        conn.execute(
            "UPDATE profiles SET name = ?1, grade_bands = ?2, co_target = ?3, theory_pass = ?4, practical_pass = ?5
             WHERE id = ?6",
            params![name, bands, target, theory_pass, practical_pass, id],
        )?;
        return Ok(id);
    }
    conn.execute(
        "INSERT INTO profiles (name, grade_bands, co_target, theory_pass, practical_pass)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![name, bands, target, theory_pass, practical_pass],
    )?;
    Ok(conn.last_insert_rowid())
}

/// Deletes a profile; batches using it fall back to the default profile.
pub fn delete_profile(conn: &Connection, id: i64) -> rusqlite::Result<()> {
    let fallback = ensure_default_profile(conn)?;
    if fallback == id {
        // Never delete the last/default profile.
        let others: Option<i64> = conn
            .query_row("SELECT id FROM profiles WHERE id != ?1 ORDER BY id LIMIT 1", [id], |r| r.get(0))
            .ok();
        let Some(other) = others else { return Ok(()) };
        conn.execute("UPDATE course_batches SET profile_id = ?1 WHERE profile_id = ?2", params![other, id])?;
        conn.execute("UPDATE subjects SET profile_id = ?1 WHERE profile_id = ?2", params![other, id])?;
        conn.execute("DELETE FROM profiles WHERE id = ?1", [id])?;
        return Ok(());
    }
    conn.execute("UPDATE course_batches SET profile_id = ?1 WHERE profile_id = ?2", params![fallback, id])?;
    conn.execute("UPDATE subjects SET profile_id = ?1 WHERE profile_id = ?2", params![fallback, id])?;
    conn.execute("DELETE FROM profiles WHERE id = ?1", [id])?;
    Ok(())
}
