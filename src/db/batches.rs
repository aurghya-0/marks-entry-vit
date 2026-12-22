use rusqlite::{params, Connection};
use std::collections::{HashMap, HashSet};

use super::*;

const BATCH_SELECT: &str = "SELECT b.id, COALESCE(cb.name, b.name), b.num_students, b.num_questions, b.created_at,
    (SELECT COUNT(*) FROM marks m WHERE m.batch_id = b.id AND m.marks IS NULL AND m.absent = 0)
  + (SELECT COUNT(DISTINCT m.row_idx) FROM marks m WHERE m.batch_id = b.id AND m.student_id = ''),
    b.pass_marks, b.max_marks, b.co_map, b.co_target,
    COALESCE(b.group_id, 0), COALESCE(NULLIF(b.exam_name, ''), 'Assessment 1'), b.weight_marks,
    b.exam_date, b.exam_from, b.exam_to, b.section_ids, b.exam_type,
    b.subject_id, COALESCE(sub.name, ''), COALESCE(sub.code, '')
    FROM batches b
    LEFT JOIN course_batches cb ON cb.id = b.group_id
    LEFT JOIN subjects sub ON sub.id = b.subject_id";

const GROUP_SELECT: &str = "SELECT cb.id, cb.name, cb.created_at,
    (SELECT COUNT(*) FROM batches b WHERE b.group_id = cb.id),
    COALESCE(
        NULLIF((SELECT COUNT(*) FROM students s WHERE s.group_id = cb.id), 0),
        (SELECT COALESCE(MAX(b.num_students), 0) FROM batches b WHERE b.group_id = cb.id),
        0
    ),
    COALESCE((SELECT SUM(
        (SELECT COUNT(*) FROM marks m WHERE m.batch_id = b.id AND m.marks IS NULL AND m.absent = 0)
      + (SELECT COUNT(DISTINCT m.row_idx) FROM marks m WHERE m.batch_id = b.id AND m.student_id = '')
    ) FROM batches b WHERE b.group_id = cb.id), 0),
    cb.pass_marks, cb.co_target
    FROM course_batches cb";

pub fn decode_max_marks(raw: &str, nq: usize) -> Vec<Option<f64>> {
    let mut out = vec![None; nq];
    if raw.trim().is_empty() {
        return out;
    }
    for (i, part) in raw.split(',').take(nq).enumerate() {
        let p = part.trim();
        if !p.is_empty() {
            if let Ok(v) = p.parse::<f64>() {
                if v > 0.0 && v.is_finite() {
                    out[i] = Some(v);
                }
            }
        }
    }
    out
}

pub fn encode_max_marks(max_marks: &[Option<f64>]) -> String {
    if max_marks.iter().all(|m| m.is_none()) {
        return String::new();
    }
    max_marks
        .iter()
        .map(|m| m.map(fmt).unwrap_or_default())
        .collect::<Vec<_>>()
        .join(",")
}

/// Normalizes a user-entered CO tag (e.g. `"1"` -> `"CO1"`, `"co2"` -> `"CO2"`).
pub fn normalize_co(raw: &str) -> Result<Option<String>, String> {
    let compact: String = raw.chars().filter(|c| !c.is_whitespace()).collect();
    if compact.is_empty() {
        return Ok(None);
    }
    if !compact.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
        return Err("Use letters/digits only (e.g. CO1 or 1).".into());
    }
    if !compact.chars().any(|c| c.is_ascii_alphanumeric()) {
        return Err("Use letters/digits (e.g. CO1 or 1).".into());
    }
    let normalized = if compact.chars().all(|c| c.is_ascii_digit()) {
        let n = compact.parse::<u32>().unwrap_or(0);
        if n == 0 {
            return Err("CO number must be >= 1 (e.g. CO1 or 1).".into());
        }
        format!("CO{n}")
    } else {
        compact.to_ascii_uppercase()
    };
    if normalized.len() > 10 {
        return Err("CO label must be at most 10 characters.".into());
    }
    Ok(Some(normalized))
}

pub fn decode_co_map(raw: &str, nq: usize) -> Vec<Option<String>> {
    let mut out = vec![None; nq];
    if raw.trim().is_empty() {
        return out;
    }
    for (i, part) in raw.split(',').take(nq).enumerate() {
        if let Ok(Some(tag)) = normalize_co(part) {
            out[i] = Some(tag);
        }
    }
    out
}

pub fn encode_co_map(co_map: &[Option<String>]) -> String {
    if co_map.iter().all(|c| c.is_none()) {
        return String::new();
    }
    co_map
        .iter()
        .map(|c| c.as_deref().unwrap_or(""))
        .collect::<Vec<_>>()
        .join(",")
}

fn batch_from_row(r: &rusqlite::Row) -> rusqlite::Result<BatchInfo> {
    let questions = r.get::<_, i64>(3)? as usize;
    let max_raw: String = r.get(7)?;
    let co_raw: String = r.get(8)?;
    let target_raw: f64 = r.get(9)?;
    let co_target = if target_raw.is_finite() && (1.0..=100.0).contains(&target_raw) {
        target_raw
    } else {
        DEFAULT_CO_TARGET
    };
    let weight_raw: Option<f64> = r.get(12)?;
    let weight_marks = weight_raw.filter(|w| w.is_finite() && *w > 0.0);
    let section_raw: String = r.get(16)?;
    Ok(BatchInfo {
        id: r.get(0)?,
        group_id: r.get(10)?,
        name: r.get(1)?,
        exam_name: r.get(11)?,
        students: r.get::<_, i64>(2)? as usize,
        questions,
        missing: r.get::<_, i64>(5)? as usize,
        pass_marks: r.get(6)?,
        max_marks: decode_max_marks(&max_raw, questions),
        co_map: decode_co_map(&co_raw, questions),
        co_target,
        weight_marks,
        exam_date: r.get(13)?,
        exam_from: r.get(14)?,
        exam_to: r.get(15)?,
        section_ids: decode_ids(&section_raw),
        subject: r.get(19)?,
        subject_code: r.get(20)?,
        subject_id: r.get(18)?,
        exam_type: ExamType::parse(&r.get::<_, String>(17)?).unwrap_or_default(),
    })
}

fn group_from_row(r: &rusqlite::Row) -> rusqlite::Result<BatchGroupInfo> {
    let target_raw: f64 = r.get(7)?;
    let co_target = if target_raw.is_finite() && (1.0..=100.0).contains(&target_raw) {
        target_raw
    } else {
        DEFAULT_CO_TARGET
    };
    Ok(BatchGroupInfo {
        id: r.get(0)?,
        name: r.get(1)?,
        created: r.get(2)?,
        assessments: r.get::<_, i64>(3)? as usize,
        students: r.get::<_, i64>(4)? as usize,
        missing: r.get::<_, i64>(5)? as usize,
        pass_marks: r.get(6)?,
        co_target,
    })
}

pub fn list(conn: &Connection) -> rusqlite::Result<Vec<BatchInfo>> {
    let mut stmt = conn.prepare(&format!("{BATCH_SELECT} ORDER BY b.id DESC"))?;
    let rows = stmt.query_map([], batch_from_row)?;
    rows.collect()
}

pub fn list_groups(conn: &Connection) -> rusqlite::Result<Vec<BatchGroupInfo>> {
    let mut stmt = conn.prepare(&format!("{GROUP_SELECT} ORDER BY cb.id DESC"))?;
    let rows = stmt.query_map([], group_from_row)?;
    rows.collect()
}

pub fn load_group(conn: &Connection, group_id: i64) -> rusqlite::Result<Option<(BatchGroupInfo, Vec<BatchInfo>)>> {
    let grp = conn.query_row(&format!("{GROUP_SELECT} WHERE cb.id = ?1"), [group_id], group_from_row);
    let grp = match grp {
        Ok(g) => g,
        Err(rusqlite::Error::QueryReturnedNoRows) => return Ok(None),
        Err(e) => return Err(e),
    };
    let mut stmt = conn.prepare(&format!("{BATCH_SELECT} WHERE b.group_id = ?1 ORDER BY b.id ASC"))?;
    let assessments = stmt.query_map([group_id], batch_from_row)?.collect::<Result<Vec<_>, _>>()?;
    Ok(Some((grp, assessments)))
}

pub fn load(conn: &Connection, id: i64) -> rusqlite::Result<Option<(BatchInfo, Vec<Row>)>> {
    let info = conn.query_row(&format!("{BATCH_SELECT} WHERE b.id = ?1"), [id], batch_from_row);
    let info = match info {
        Ok(i) => i,
        Err(rusqlite::Error::QueryReturnedNoRows) => return Ok(None),
        Err(e) => return Err(e),
    };
    let mut rows: Vec<Row> = vec![(String::new(), vec![None; info.questions], false); info.students];
    let mut stmt = conn.prepare(
        "SELECT row_idx, student_id, question, marks, absent FROM marks WHERE batch_id = ?1 ORDER BY row_idx, question",
    )?;
    let cells = stmt.query_map([id], |r| {
        Ok((r.get::<_, i64>(0)? as usize, r.get::<_, String>(1)?, r.get::<_, i64>(2)? as usize, r.get::<_, Option<f64>>(3)?, r.get::<_, i64>(4)? != 0))
    })?;
    for c in cells {
        let (ri, roll, q, m, absent) = c?;
        if ri >= rows.len() {
            rows.resize(ri + 1, (String::new(), vec![None; info.questions], false));
        }
        rows[ri].0 = roll;
        rows[ri].2 = absent;
        if (1..=info.questions).contains(&q) {
            rows[ri].1[q - 1] = m;
        }
    }
    Ok(Some((info, rows)))
}

/// Creates a batch with `students` blank rows right away, so every entry can be saved as it is typed.
pub fn create_batch(
    conn: &Connection,
    name: &str,
    questions: usize,
    students: usize,
    pass_marks: Option<f64>,
    max_marks: &[Option<f64>],
) -> rusqlite::Result<i64> {
    create_batch_with_exam(conn, name, DEFAULT_EXAM_NAME, questions, students, pass_marks, max_marks)
}

pub fn create_batch_with_exam(
    conn: &Connection,
    batch_name: &str,
    exam_name: &str,
    questions: usize,
    students: usize,
    pass_marks: Option<f64>,
    max_marks: &[Option<f64>],
) -> rusqlite::Result<i64> {
    let tx = conn.unchecked_transaction()?;
    let profile_id = ensure_default_profile(&tx)?;
    tx.execute(
        "INSERT INTO course_batches (name, profile_id) VALUES (?1, ?2)",
        params![batch_name, profile_id],
    )?;
    let group_id = tx.last_insert_rowid();
    tx.execute(
        "INSERT INTO batches (name, num_students, num_questions, pass_marks, max_marks, group_id, exam_name)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            batch_name,
            students as i64,
            questions as i64,
            pass_marks,
            encode_max_marks(max_marks),
            group_id,
            exam_name
        ],
    )?;
    let id = tx.last_insert_rowid();
    {
        let mut ins = tx.prepare(
            "INSERT INTO marks (batch_id, row_idx, student_id, question, marks) VALUES (?1, ?2, '', ?3, NULL)",
        )?;
        for r in 0..students {
            for q in 1..=questions {
                ins.execute(params![id, r as i64, q as i64])?;
            }
        }
    }
    tx.commit()?;
    Ok(id)
}

/// Returns roll numbers shared across a batch (from `students` roster or existing assessments).
pub fn load_group_rolls(conn: &Connection, group_id: i64) -> rusqlite::Result<Vec<String>> {
    let mut stmt = conn.prepare("SELECT roll_number FROM students WHERE group_id = ?1 ORDER BY row_idx, id")?;
    let roster_rolls: Vec<String> = stmt.query_map([group_id], |r| r.get(0))?.collect::<Result<_, _>>()?;
    if !roster_rolls.is_empty() {
        return Ok(roster_rolls);
    }
    let mut stmt = conn.prepare(
        "SELECT m.student_id FROM marks m
         JOIN batches b ON b.id = m.batch_id
         WHERE b.group_id = ?1
           AND m.batch_id = (SELECT b2.id FROM batches b2 WHERE b2.group_id = ?1 ORDER BY b2.id LIMIT 1)
         GROUP BY m.row_idx
         ORDER BY m.row_idx",
    )?;
    let rolls: Vec<String> = stmt.query_map([group_id], |r| r.get(0))?.collect::<Result<_, _>>()?;
    Ok(rolls)
}

/// Adds another assessment (e.g. Practicals, Mid Sem, End Sem) to an existing batch,
/// automatically pre-filling the batch's shared roll numbers.
pub fn create_assessment(
    conn: &Connection,
    group_id: i64,
    exam_name: &str,
    questions: usize,
    students_override: Option<usize>,
    pass_marks: Option<f64>,
    max_marks: &[Option<f64>],
    weight_marks: Option<f64>,
) -> rusqlite::Result<i64> {
    let batch_name: String = conn.query_row("SELECT name FROM course_batches WHERE id = ?1", [group_id], |r| r.get(0))?;
    let shared_rolls = load_group_rolls(conn, group_id)?;
    let students = students_override.unwrap_or_else(|| shared_rolls.len().max(1));
    let tx = conn.unchecked_transaction()?;
    tx.execute(
        "INSERT INTO batches (name, num_students, num_questions, pass_marks, max_marks, group_id, exam_name, weight_marks)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            batch_name,
            students as i64,
            questions as i64,
            pass_marks,
            encode_max_marks(max_marks),
            group_id,
            exam_name,
            weight_marks
        ],
    )?;
    let id = tx.last_insert_rowid();
    {
        let mut ins = tx.prepare(
            "INSERT INTO marks (batch_id, row_idx, student_id, question, marks) VALUES (?1, ?2, ?3, ?4, NULL)",
        )?;
        for r in 0..students {
            let roll = shared_rolls.get(r).map(String::as_str).unwrap_or("");
            for q in 1..=questions {
                ins.execute(params![id, r as i64, roll, q as i64])?;
            }
        }
    }
    tx.commit()?;
    Ok(id)
}

pub fn rename_assessment(conn: &Connection, id: i64, exam_name: &str) -> rusqlite::Result<()> {
    conn.execute("UPDATE batches SET exam_name = ?1 WHERE id = ?2", params![exam_name, id])?;
    Ok(())
}

pub fn set_weight_marks(conn: &Connection, id: i64, weight_marks: Option<f64>) -> rusqlite::Result<()> {
    conn.execute("UPDATE batches SET weight_marks = ?1 WHERE id = ?2", params![weight_marks, id])?;
    Ok(())
}

/// Saves the subject and theory/practical type of an assessment. The subject is
/// matched by code or name, and created (name only) when it does not exist yet.
pub fn set_exam_meta(conn: &Connection, id: i64, subject: &str, exam_type: ExamType) -> rusqlite::Result<()> {
    let group_id: i64 = conn
        .query_row("SELECT COALESCE(group_id, 0) FROM batches WHERE id = ?1", [id], |r| r.get(0))
        .unwrap_or(0);
    let subject_id = resolve_subject(conn, group_id, subject)?;
    set_subject(conn, id, subject_id)?;
    set_exam_type(conn, id, exam_type)
}

pub fn set_subject(conn: &Connection, id: i64, subject_id: Option<i64>) -> rusqlite::Result<()> {
    conn.execute("UPDATE batches SET subject_id = ?1 WHERE id = ?2", params![subject_id, id])?;
    Ok(())
}

pub fn set_exam_type(conn: &Connection, id: i64, exam_type: ExamType) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE batches SET exam_type = ?1 WHERE id = ?2",
        params![exam_type.label(), id],
    )?;
    Ok(())
}

/// Saves the exam schedule and the sections it covers (empty = every section).
pub fn set_exam_details(    conn: &Connection,
    id: i64,
    date: &str,
    from: &str,
    to: &str,
    section_ids: &[i64],
) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE batches SET exam_date = ?1, exam_from = ?2, exam_to = ?3, section_ids = ?4 WHERE id = ?5",
        params![date.trim(), from.trim(), to.trim(), encode_ids(section_ids), id],
    )?;
    Ok(())
}

pub fn exam_section_ids(conn: &Connection, id: i64) -> rusqlite::Result<Vec<i64>> {
    let raw: String = conn
        .query_row("SELECT section_ids FROM batches WHERE id = ?1", [id], |r| r.get(0))
        .unwrap_or_default();
    Ok(decode_ids(&raw))
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SectionApply {
    pub total: usize,
    pub added: usize,
    pub removed: usize,
}

/// Works out which students belong to an exam when it covers `section_ids`
/// (empty = all): roll order plus the marks already entered per roll.
type SelectionPlan = (
    BatchInfo,
    Vec<Row>,
    Vec<String>,
    HashMap<String, (Vec<Option<f64>>, bool)>,
);

fn selection_plan(
    conn: &Connection,
    id: i64,
    section_ids: &[i64],
) -> rusqlite::Result<Option<SelectionPlan>> {
    let Some((info, rows)) = load(conn, id)? else { return Ok(None) };
    let roster = load_students(conn, id)?;
    let sections = load_sections(conn, info.group_id)?;
    let selected: Vec<&Section> = sections.iter().filter(|s| section_ids.contains(&s.id)).collect();

    // Roll order: the roster when present, otherwise the rolls already in the exam.
    let mut base: Vec<String> = Vec::new();
    let mut seen = HashSet::new();
    for roll in roster
        .iter()
        .map(|s| s.roll_number.clone())
        .chain(rows.iter().map(|r| r.0.clone()))
    {
        let t = roll.trim().to_string();
        if !t.is_empty() && seen.insert(t.to_ascii_lowercase()) {
            base.push(t);
        }
    }
    let desired: Vec<String> = base
        .into_iter()
        .filter(|roll| section_ids.is_empty() || selected.iter().any(|s| s.contains(roll)))
        .collect();
    if desired.is_empty() {
        return Ok(None);
    }

    let mut marks_by_roll: HashMap<String, (Vec<Option<f64>>, bool)> = HashMap::new();
    for (roll, marks, absent) in &rows {
        let key = roll.trim().to_ascii_lowercase();
        if !key.is_empty() {
            marks_by_roll
                .entry(key)
                .or_insert_with(|| (marks.clone(), *absent));
        }
    }
    Ok(Some((info, rows, desired, marks_by_roll)))
}

/// How many students outside the chosen sections already have marks (and would
/// be removed from the exam), so the UI can ask before applying.
pub fn section_selection_marks_removed(
    conn: &Connection,
    id: i64,
    section_ids: &[i64],
) -> rusqlite::Result<usize> {
    let Some((_, rows, desired, _)) = selection_plan(conn, id, section_ids)? else { return Ok(0) };
    let desired_keys: HashSet<String> = desired.iter().map(|r| r.to_ascii_lowercase()).collect();
    Ok(rows
        .iter()
        .filter(|(roll, marks, absent)| {
            let key = roll.trim().to_ascii_lowercase();
            !key.is_empty()
                && !desired_keys.contains(&key)
                && (marks.iter().any(|m| m.is_some()) || *absent)
        })
        .count())
}

/// Rebuilds the exam's student rows so only students of the chosen sections remain
/// (an empty selection means every student). Marks are kept by roll number.
pub fn apply_section_selection(
    conn: &Connection,
    id: i64,
    section_ids: &[i64],
) -> rusqlite::Result<Option<SectionApply>> {
    let Some((info, rows, desired, marks_by_roll)) = selection_plan(conn, id, section_ids)? else {
        return Ok(None);
    };
    let existing_keys: HashSet<String> = rows
        .iter()
        .map(|(roll, _, _)| roll.trim().to_ascii_lowercase())
        .filter(|k| !k.is_empty())
        .collect();
    let desired_keys: HashSet<String> = desired.iter().map(|r| r.to_ascii_lowercase()).collect();
    let removed = existing_keys.difference(&desired_keys).count();
    let added = desired_keys.difference(&existing_keys).count();
    if removed == 0 && added == 0 {
        return Ok(Some(SectionApply { total: desired.len(), added: 0, removed: 0 }));
    }

    let tx = conn.unchecked_transaction()?;
    tx.execute("DELETE FROM marks WHERE batch_id = ?1", [id])?;
    {
        let mut ins = tx.prepare(
            "INSERT INTO marks (batch_id, row_idx, student_id, question, marks, absent)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        )?;
        for (ri, roll) in desired.iter().enumerate() {
            let (marks, absent) = marks_by_roll
                .get(&roll.to_ascii_lowercase())
                .cloned()
                .unwrap_or_else(|| (vec![None; info.questions], false));
            for q in 1..=info.questions {
                ins.execute(params![
                    id,
                    ri as i64,
                    roll,
                    q as i64,
                    if absent { None } else { marks.get(q - 1).copied().flatten() },
                    absent as i64
                ])?;
            }
        }
    }
    tx.execute(
        "UPDATE batches SET num_students = ?1 WHERE id = ?2",
        params![desired.len() as i64, id],
    )?;
    tx.commit()?;
    Ok(Some(SectionApply { total: desired.len(), added, removed }))
}

pub fn set_group_pass_marks(conn: &Connection, group_id: i64, pass_marks: Option<f64>) -> rusqlite::Result<()> {
    conn.execute("UPDATE course_batches SET pass_marks = ?1 WHERE id = ?2", params![pass_marks, group_id])?;
    Ok(())
}

pub fn set_group_co_target(conn: &Connection, group_id: i64, target_pct: f64) -> rusqlite::Result<()> {
    conn.execute("UPDATE course_batches SET co_target = ?1 WHERE id = ?2", params![target_pct, group_id])?;
    Ok(())
}

pub fn set_pass_marks(conn: &Connection, id: i64, pass_marks: Option<f64>) -> rusqlite::Result<()> {
    conn.execute("UPDATE batches SET pass_marks = ?1 WHERE id = ?2", params![pass_marks, id])?;
    Ok(())
}

pub fn set_max_marks(conn: &Connection, id: i64, max_marks: &[Option<f64>]) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE batches SET max_marks = ?1 WHERE id = ?2",
        params![encode_max_marks(max_marks), id],
    )?;
    Ok(())
}

pub fn set_co_map(conn: &Connection, id: i64, co_map: &[Option<String>]) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE batches SET co_map = ?1 WHERE id = ?2",
        params![encode_co_map(co_map), id],
    )?;
    Ok(())
}

pub fn set_co_target(conn: &Connection, id: i64, target_pct: f64) -> rusqlite::Result<()> {
    conn.execute("UPDATE batches SET co_target = ?1 WHERE id = ?2", params![target_pct, id])?;
    Ok(())
}

pub fn set_roll(conn: &Connection, id: i64, row: usize, roll: &str) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE marks SET student_id = ?1 WHERE batch_id = ?2 AND row_idx = ?3",
        params![roll, id, row as i64],
    )?;
    Ok(())
}

/// `question` is 1-based.
pub fn set_mark(conn: &Connection, id: i64, row: usize, question: usize, marks: Option<f64>) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE marks SET marks = ?1 WHERE batch_id = ?2 AND row_idx = ?3 AND question = ?4",
        params![marks, id, row as i64, question as i64],
    )?;
    Ok(())
}

/// Marks (or un-marks) a whole student as absent; absent rows have no marks.
pub fn set_absent(conn: &Connection, id: i64, row: usize, absent: bool) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE marks SET absent = ?1, marks = NULL WHERE batch_id = ?2 AND row_idx = ?3",
        params![absent as i64, id, row as i64],
    )?;
    Ok(())
}

pub fn insert_row(conn: &Connection, id: i64, at: usize, questions: usize) -> rusqlite::Result<()> {
    let tx = conn.unchecked_transaction()?;
    tx.execute(
        "UPDATE marks SET row_idx = row_idx + 1 WHERE batch_id = ?1 AND row_idx >= ?2",
        params![id, at as i64],
    )?;
    for q in 1..=questions {
        tx.execute(
            "INSERT INTO marks (batch_id, row_idx, student_id, question, marks) VALUES (?1, ?2, '', ?3, NULL)",
            params![id, at as i64, q as i64],
        )?;
    }
    tx.execute("UPDATE batches SET num_students = num_students + 1 WHERE id = ?1", [id])?;
    tx.commit()
}

pub fn delete_row(conn: &Connection, id: i64, row: usize) -> rusqlite::Result<()> {
    let tx = conn.unchecked_transaction()?;
    tx.execute("DELETE FROM marks WHERE batch_id = ?1 AND row_idx = ?2", params![id, row as i64])?;
    tx.execute(
        "UPDATE marks SET row_idx = row_idx - 1 WHERE batch_id = ?1 AND row_idx > ?2",
        params![id, row as i64],
    )?;
    tx.execute("UPDATE batches SET num_students = num_students - 1 WHERE id = ?1", [id])?;
    tx.commit()
}

pub fn load_group_students(conn: &Connection, group_id: i64) -> rusqlite::Result<Vec<StudentInfo>> {
    let mut stmt = conn.prepare(
        "SELECT prn, name, roll_number FROM students WHERE group_id = ?1 ORDER BY row_idx, id",
    )?;
    let rows = stmt.query_map([group_id], |r| {
        Ok(StudentInfo { prn: r.get(0)?, name: r.get(1)?, roll_number: r.get(2)? })
    })?;
    rows.collect()
}

pub fn load_students(conn: &Connection, id: i64) -> rusqlite::Result<Vec<StudentInfo>> {
    let group_id: i64 = conn
        .query_row("SELECT COALESCE(group_id, 0) FROM batches WHERE id = ?1", [id], |r| r.get(0))
        .unwrap_or(0);
    let mut stmt = conn.prepare(
        "SELECT prn, name, roll_number FROM students
         WHERE (group_id = ?1 AND ?1 > 0) OR batch_id = ?2
         ORDER BY row_idx, id",
    )?;
    let rows = stmt.query_map(params![group_id, id], |r| {
        Ok(StudentInfo { prn: r.get(0)?, name: r.get(1)?, roll_number: r.get(2)? })
    })?;
    rows.collect()
}

/// Parses a CSV or TXT roster file.
/// Supports:
/// - 1-column TXT/CSV (one roll number per line, optional `Roll` header)
/// - 2-column CSV with headers (`Roll` + `Name` or `PRN`)
/// - 3+ column CSV (`PRN, Name, Roll Number` with optional header in any column order)

/// Keeps a profile's shared subject catalog alive when its origin batch is
/// removed: move the subjects to another batch of the same profile first.
fn keep_subject_catalog(conn: &Connection, group_id: i64) -> rusqlite::Result<()> {
    let profile: Option<i64> = conn
        .query_row("SELECT profile_id FROM course_batches WHERE id = ?1", [group_id], |r| r.get(0))
        .ok()
        .flatten();
    let Some(pid) = profile else { return Ok(()) };
    let other: Option<i64> = conn
        .query_row(
            "SELECT id FROM course_batches WHERE profile_id = ?1 AND id != ?2 ORDER BY id LIMIT 1",
            params![pid, group_id],
            |r| r.get(0),
        )
        .ok();
    if let Some(other) = other {
        conn.execute("UPDATE subjects SET group_id = ?1 WHERE group_id = ?2", params![other, group_id])?;
    }
    Ok(())
}

pub fn delete(conn: &Connection, id: i64) -> rusqlite::Result<()> {
    let group_id: Option<i64> = conn
        .query_row("SELECT group_id FROM batches WHERE id = ?1", [id], |r| r.get(0))
        .ok()
        .flatten();
    conn.execute("DELETE FROM marks WHERE batch_id = ?1", [id])?;
    conn.execute("DELETE FROM batches WHERE id = ?1", [id])?;
    if let Some(gid) = group_id {
        let remaining: i64 = conn.query_row("SELECT COUNT(*) FROM batches WHERE group_id = ?1", [gid], |r| r.get(0))?;
        if remaining == 0 {
            keep_subject_catalog(conn, gid)?;
            conn.execute("DELETE FROM students WHERE group_id = ?1", [gid])?;
            conn.execute("DELETE FROM course_batches WHERE id = ?1", [gid])?;
        }
    } else {
        conn.execute("DELETE FROM students WHERE batch_id = ?1", [id])?;
    }
    Ok(())
}

pub fn delete_group(conn: &Connection, group_id: i64) -> rusqlite::Result<()> {
    keep_subject_catalog(conn, group_id)?;
    conn.execute("DELETE FROM marks WHERE batch_id IN (SELECT id FROM batches WHERE group_id = ?1)", [group_id])?;
    conn.execute("DELETE FROM students WHERE group_id = ?1", [group_id])?;
    conn.execute("DELETE FROM batches WHERE group_id = ?1", [group_id])?;
    conn.execute("DELETE FROM course_batches WHERE id = ?1", [group_id])?;
    Ok(())
}

pub fn fmt(m: f64) -> String {
    if m.fract() == 0.0 { format!("{}", m as i64) } else { format!("{m}") }
}

