use rusqlite::{params, Connection};
use std::collections::{HashMap, HashSet};
use std::path::Path;

use super::model::{decode_ids, StudentInfo};
use super::sections::load_sections;

pub fn parse_students_csv(path_input: &str) -> Result<Vec<StudentInfo>, String> {
    let trimmed = path_input.trim().trim_matches(|c| c == '"' || c == '\'').trim();
    if trimmed.is_empty() {
        return Err("Enter a CSV/TXT file path.".into());
    }
    let path = Path::new(trimmed);
    let mut rdr = csv::ReaderBuilder::new()
        .has_headers(false)
        .flexible(true)
        .from_path(path)
        .map_err(|e| format!("Could not open file: {e}"))?;

    let mut records: Vec<Vec<String>> = Vec::new();
    for (idx, rec) in rdr.records().enumerate() {
        let rec = rec.map_err(|e| format!("Parse error on line {}: {e}", idx + 1))?;
        let mut fields: Vec<String> = rec.iter().map(|s| s.trim().to_string()).collect();
        if idx == 0 && !fields.is_empty() {
            fields[0] = fields[0].trim_start_matches('\u{feff}').trim().to_string();
        }
        if fields.iter().all(|f| f.is_empty()) {
            continue;
        }
        records.push(fields);
    }
    if records.is_empty() {
        return Err("The roster file is empty.".into());
    }

    let first = &records[0];
    let find_col = |needle: &str| {
        first.iter().position(|h| h.to_ascii_lowercase().contains(needle))
    };
    let detected = (find_col("prn"), find_col("name"), find_col("roll"));
    let matched_count = [detected.0, detected.1, detected.2].into_iter().filter(|c| c.is_some()).count();

    let (prn_col, name_col, roll_col, start_row) = if first.len() == 1 {
        let start = if detected.2.is_some() { 1 } else { 0 };
        (None, None, 0usize, start)
    } else if matched_count >= 2 {
        match detected {
            (Some(p), Some(n), Some(r)) if p != n && p != r && n != r => (Some(p), Some(n), r, 1),
            (None, Some(n), Some(r)) if n != r => (None, Some(n), r, 1),
            (Some(p), None, Some(r)) if p != r => (Some(p), None, r, 1),
            _ => {
                return Err("CSV header must contain distinct Roll (and optional PRN/Name) columns.".into());
            }
        }
    } else if first.len() >= 3 {
        (Some(0), Some(1), 2, 0)
    } else {
        return Err("Expected 1 column (Roll per line) or 3 columns (PRN, Name, Roll Number).".into());
    };

    let need_cols = roll_col
        .max(prn_col.unwrap_or(0))
        .max(name_col.unwrap_or(0))
        + 1;
    let mut out = Vec::new();
    let mut seen_rolls = HashSet::new();
    for (offset, row) in records[start_row..].iter().enumerate() {
        let line_no = start_row + offset + 1;
        if row.len() < need_cols {
            return Err(format!("Row {line_no}: expected at least {need_cols} columns."));
        }
        let prn = prn_col.map(|c| row[c].trim().to_string()).unwrap_or_default();
        let name = name_col.map(|c| row[c].trim().to_string()).unwrap_or_default();
        let roll_number = row[roll_col].trim().to_string();
        if roll_number.is_empty() {
            return Err(format!("Row {line_no}: roll number is empty."));
        }
        if !seen_rolls.insert(roll_number.to_ascii_lowercase()) {
            return Err(format!("Row {line_no}: duplicate roll number {roll_number}."));
        }
        out.push(StudentInfo { prn, name, roll_number });
    }
    if out.is_empty() {
        return Err("No student rows found in the file.".into());
    }
    Ok(out)
}

/// Saves imported students into the shared batch `students` table when PRN/Name metadata is present.
/// Any assessment in the batch whose `marks` rows are still completely blank gets pre-filled roll numbers.
pub fn import_students(conn: &Connection, id: i64, students: &[StudentInfo]) -> rusqlite::Result<bool> {
    let group_id: i64 = conn.query_row("SELECT COALESCE(group_id, 0) FROM batches WHERE id = ?1", [id], |r| r.get(0))?;
    import_students_impl(conn, group_id, Some(id), students)
}

pub fn import_group_students(conn: &Connection, group_id: i64, students: &[StudentInfo]) -> rusqlite::Result<bool> {
    import_students_impl(conn, group_id, None, students)
}

/// Merges the incoming roster into the stored one by roll number (never dropping
/// students), keeps sections/project groups (stored by roll), and fills blank
/// assessments with the merged roster (respecting each exam's section selection).
fn import_students_impl(
    conn: &Connection,
    group_id: i64,
    fallback_batch_id: Option<i64>,
    students: &[StudentInfo],
) -> rusqlite::Result<bool> {
    let assessments: Vec<(i64, usize, String)> = if group_id > 0 {
        conn.prepare("SELECT id, num_questions, section_ids FROM batches WHERE group_id = ?1 ORDER BY id")?
            .query_map([group_id], |r| Ok((r.get(0)?, r.get::<_, i64>(1)? as usize, r.get(2)?)))?
            .collect::<Result<_, _>>()?
    } else if let Some(bid) = fallback_batch_id {
        let (nq, sec): (i64, String) = conn.query_row(
            "SELECT num_questions, section_ids FROM batches WHERE id = ?1",
            [bid],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        vec![(bid, nq as usize, sec)]
    } else {
        Vec::new()
    };
    let anchor_id = fallback_batch_id.or_else(|| assessments.first().map(|a| a.0)).unwrap_or(0);

    let tx = conn.unchecked_transaction()?;
    let has_metadata = students.iter().any(|s| !s.prn.is_empty() || !s.name.is_empty());

    // Merge the incoming roster into the stored one, preserving stored order.
    let mut merged: Vec<StudentInfo> = if group_id > 0 {
        tx.prepare("SELECT prn, name, roll_number FROM students WHERE group_id = ?1 ORDER BY row_idx, id")?
            .query_map([group_id], |r| {
                Ok(StudentInfo { prn: r.get(0)?, name: r.get(1)?, roll_number: r.get(2)? })
            })?
            .collect::<Result<Vec<_>, _>>()?
    } else if anchor_id > 0 {
        tx.prepare("SELECT prn, name, roll_number FROM students WHERE batch_id = ?1 ORDER BY row_idx, id")?
            .query_map([anchor_id], |r| {
                Ok(StudentInfo { prn: r.get(0)?, name: r.get(1)?, roll_number: r.get(2)? })
            })?
            .collect::<Result<Vec<_>, _>>()?
    } else {
        Vec::new()
    };
    let mut index: HashMap<String, usize> = merged
        .iter()
        .enumerate()
        .map(|(i, s)| (s.roll_number.trim().to_ascii_lowercase(), i))
        .filter(|(k, _)| !k.is_empty())
        .collect();
    for s in students {
        let key = s.roll_number.trim().to_ascii_lowercase();
        if key.is_empty() {
            continue;
        }
        if let Some(&i) = index.get(&key) {
            if !s.prn.trim().is_empty() {
                merged[i].prn = s.prn.clone();
            }
            if !s.name.trim().is_empty() {
                merged[i].name = s.name.clone();
            }
        } else {
            index.insert(key, merged.len());
            merged.push(s.clone());
        }
    }

    if has_metadata && anchor_id > 0 {
        if group_id > 0 {
            tx.execute("DELETE FROM students WHERE group_id = ?1", [group_id])?;
        } else {
            tx.execute("DELETE FROM students WHERE batch_id = ?1", [anchor_id])?;
        }
        let mut ins = tx.prepare(
            "INSERT INTO students (batch_id, group_id, row_idx, prn, name, roll_number)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        )?;
        for (ri, s) in merged.iter().enumerate() {
            ins.execute(params![anchor_id, group_id, ri as i64, s.prn, s.name, s.roll_number])?;
        }
    }

    let sections = if group_id > 0 { load_sections(&tx, group_id)? } else { Vec::new() };
    let mut any_prefilled = false;
    if !merged.is_empty() {
        for (bid, nq, sec_raw) in assessments {
            let has_entries: bool = tx
                .prepare(
                    "SELECT 1 FROM marks WHERE batch_id = ?1 AND (marks IS NOT NULL OR absent != 0) LIMIT 1",
                )?
                .exists([bid])?;
            if has_entries {
                continue;
            }
            let ids = decode_ids(&sec_raw);
            let desired: Vec<&StudentInfo> = merged
                .iter()
                .filter(|s| {
                    ids.is_empty()
                        || sections
                            .iter()
                            .filter(|x| ids.contains(&x.id))
                            .any(|x| x.contains(&s.roll_number))
                })
                .collect();
            if desired.is_empty() {
                continue;
            }
            tx.execute("DELETE FROM marks WHERE batch_id = ?1", [bid])?;
            {
                let mut ins = tx.prepare(
                    "INSERT INTO marks (batch_id, row_idx, student_id, question, marks) VALUES (?1, ?2, ?3, ?4, NULL)",
                )?;
                for (ri, s) in desired.iter().enumerate() {
                    for q in 1..=nq {
                        ins.execute(params![bid, ri as i64, s.roll_number, q as i64])?;
                    }
                }
            }
            tx.execute(
                "UPDATE batches SET num_students = ?1 WHERE id = ?2",
                params![desired.len() as i64, bid],
            )?;
            any_prefilled = true;
        }
    }

    tx.commit()?;
    Ok(any_prefilled)
}

/// Adds one student to the shared roster and appends a blank row to every
/// assessment whose section selection covers them.
pub fn add_student(conn: &Connection, group_id: i64, student: &StudentInfo) -> rusqlite::Result<()> {
    let roll = student.roll_number.trim();
    if roll.is_empty() {
        return Ok(());
    }
    let tx = conn.unchecked_transaction()?;
    let anchor: i64 = tx
        .query_row("SELECT COALESCE(MIN(id), 0) FROM batches WHERE group_id = ?1", [group_id], |r| r.get(0))
        .unwrap_or(0);
    let next: i64 = tx
        .query_row(
            "SELECT COALESCE(MAX(row_idx), -1) + 1 FROM students WHERE group_id = ?1",
            [group_id],
            |r| r.get(0),
        )
        .unwrap_or(0);
    tx.execute(
        "INSERT INTO students (batch_id, group_id, row_idx, prn, name, roll_number)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![anchor, group_id, next, student.prn.trim(), student.name.trim(), roll],
    )?;

    let assessments: Vec<(i64, usize, String)> = tx
        .prepare("SELECT id, num_questions, section_ids FROM batches WHERE group_id = ?1 ORDER BY id")?
        .query_map([group_id], |r| Ok((r.get(0)?, r.get::<_, i64>(1)? as usize, r.get(2)?)))?
        .collect::<Result<_, _>>()?;
    let sections = load_sections(&tx, group_id)?;
    for (bid, nq, sec_raw) in assessments {
        let ids = decode_ids(&sec_raw);
        if !ids.is_empty()
            && !sections
                .iter()
                .filter(|s| ids.contains(&s.id))
                .any(|s| s.contains(roll))
        {
            continue;
        }
        let exists: bool = tx
            .prepare("SELECT 1 FROM marks WHERE batch_id = ?1 AND lower(student_id) = lower(?2) LIMIT 1")?
            .exists(params![bid, roll])?;
        if exists {
            continue;
        }
        let row: i64 = tx
            .query_row(
                "SELECT COALESCE(MAX(row_idx), -1) + 1 FROM marks WHERE batch_id = ?1",
                [bid],
                |r| r.get(0),
            )
            .unwrap_or(0);
        {
            let mut ins = tx.prepare(
                "INSERT INTO marks (batch_id, row_idx, student_id, question, marks) VALUES (?1, ?2, ?3, ?4, NULL)",
            )?;
            for q in 1..=nq {
                ins.execute(params![bid, row, roll, q as i64])?;
            }
        }
        tx.execute("UPDATE batches SET num_students = num_students + 1 WHERE id = ?1", [bid])?;
    }
    tx.commit()
}

/// Updates the PRN/name of an existing student (the roll number is the key).
pub fn update_student(conn: &Connection, group_id: i64, roll: &str, prn: &str, name: &str) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE students SET prn = ?1, name = ?2 WHERE group_id = ?3 AND lower(roll_number) = lower(?4)",
        params![prn.trim(), name.trim(), group_id, roll.trim()],
    )?;
    Ok(())
}

/// Removes a student, their marks rows in every assessment, and their project group.
pub fn remove_student(conn: &Connection, group_id: i64, roll: &str) -> rusqlite::Result<()> {
    let roll = roll.trim();
    let tx = conn.unchecked_transaction()?;
    tx.execute(
        "DELETE FROM students WHERE group_id = ?1 AND lower(roll_number) = lower(?2)",
        params![group_id, roll],
    )?;
    tx.execute(
        "DELETE FROM student_project_groups WHERE group_id = ?1 AND roll_key = lower(?2)",
        params![group_id, roll],
    )?;
    let assessments: Vec<i64> = tx
        .prepare("SELECT id FROM batches WHERE group_id = ?1")?
        .query_map([group_id], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    for bid in assessments {
        tx.execute(
            "DELETE FROM marks WHERE batch_id = ?1 AND lower(student_id) = lower(?2)",
            params![bid, roll],
        )?;
        // Compact row indices so no ghost rows remain, then resync the count.
        let rows: Vec<i64> = tx
            .prepare("SELECT DISTINCT row_idx FROM marks WHERE batch_id = ?1 ORDER BY row_idx")?
            .query_map([bid], |r| r.get(0))?
            .collect::<Result<_, _>>()?;
        for (new, old) in rows.iter().enumerate() {
            if new as i64 != *old {
                tx.execute(
                    "UPDATE marks SET row_idx = ?1 WHERE batch_id = ?2 AND row_idx = ?3",
                    params![new as i64, bid, old],
                )?;
            }
        }
        tx.execute(
            "UPDATE batches SET num_students = ?1 WHERE id = ?2",
            params![rows.len() as i64, bid],
        )?;
    }
    tx.commit()
}
