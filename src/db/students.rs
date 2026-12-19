use rusqlite::{params, Connection};
use std::collections::HashSet;
use std::path::Path;

use super::model::StudentInfo;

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

fn import_students_impl(
    conn: &Connection,
    group_id: i64,
    fallback_batch_id: Option<i64>,
    students: &[StudentInfo],
) -> rusqlite::Result<bool> {
    let assessments: Vec<(i64, usize)> = if group_id > 0 {
        let mut stmt = conn.prepare("SELECT id, num_questions FROM batches WHERE group_id = ?1 ORDER BY id")?;
        let rows = stmt
            .query_map([group_id], |r| Ok((r.get(0)?, r.get::<_, i64>(1)? as usize)))?
            .collect::<Result<Vec<_>, _>>()?;
        rows
    } else if let Some(bid) = fallback_batch_id {
        let nq: usize = conn.query_row("SELECT num_questions FROM batches WHERE id = ?1", [bid], |r| {
            Ok(r.get::<_, i64>(0)? as usize)
        })?;
        vec![(bid, nq)]
    } else {
        Vec::new()
    };
    let anchor_id = fallback_batch_id.or_else(|| assessments.first().map(|a| a.0)).unwrap_or(0);

    let tx = conn.unchecked_transaction()?;
    let has_metadata = students.iter().any(|s| !s.prn.is_empty() || !s.name.is_empty());
    if has_metadata && anchor_id > 0 {
        if group_id > 0 {
            tx.execute("DELETE FROM students WHERE group_id = ?1", [group_id])?;
        } else {
            tx.execute("DELETE FROM students WHERE batch_id = ?1", [anchor_id])?;
        }
        let mut ins = tx.prepare(
            "INSERT INTO students (batch_id, group_id, row_idx, prn, name, roll_number) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        )?;
        for (ri, s) in students.iter().enumerate() {
            ins.execute(params![anchor_id, group_id, ri as i64, s.prn, s.name, s.roll_number])?;
        }
    }

    let mut any_prefilled = false;
    if !students.is_empty() {
        for (bid, nq) in assessments {
            let has_entries: bool = tx
                .prepare(
                    "SELECT 1 FROM marks WHERE batch_id = ?1 AND (student_id != '' OR marks IS NOT NULL OR absent != 0) LIMIT 1",
                )?
                .exists([bid])?;
            if !has_entries {
                tx.execute("DELETE FROM marks WHERE batch_id = ?1", [bid])?;
                {
                    let mut ins = tx.prepare(
                        "INSERT INTO marks (batch_id, row_idx, student_id, question, marks) VALUES (?1, ?2, ?3, ?4, NULL)",
                    )?;
                    for (ri, s) in students.iter().enumerate() {
                        for q in 1..=nq {
                            ins.execute(params![bid, ri as i64, s.roll_number, q as i64])?;
                        }
                    }
                }
                tx.execute(
                    "UPDATE batches SET num_students = ?1 WHERE id = ?2",
                    params![students.len() as i64, bid],
                )?;
                any_prefilled = true;
            }
        }
    }

    tx.commit()?;
    Ok(any_prefilled)
}

