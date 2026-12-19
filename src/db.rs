use rusqlite::{params, Connection};
use std::collections::{HashMap, HashSet};
use std::error::Error;
use std::path::Path;

pub const DB_FILE: &str = "marks.db";
pub const DEFAULT_CO_TARGET: f64 = 50.0;
pub const DEFAULT_EXAM_NAME: &str = "Assessment 1";

/// (roll number, marks per question (None = not entered yet), absent)
pub type Row = (String, Vec<Option<f64>>, bool);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StudentInfo {
    pub prn: String,
    pub name: String,
    pub roll_number: String,
}

#[derive(Clone, Debug)]
pub struct QueryRecord {
    pub batch_id: i64,
    pub batch_name: String,
    pub exam_name: String,
    pub row_idx: usize,
    pub prn: String,
    pub name: String,
    pub roll_number: String,
    pub marks: Vec<Option<f64>>,
    pub absent: bool,
    pub total: f64,
    pub has_marks: bool,
    pub pass_marks: Option<f64>,
    pub max_marks: Vec<Option<f64>>,
    pub co_map: Vec<Option<String>>,
}

impl QueryRecord {
    pub fn is_below_pass(&self) -> bool {
        self.pass_marks.is_some_and(|p| !self.absent && self.has_marks && self.total < p)
    }

    pub fn is_passed(&self) -> bool {
        self.pass_marks.is_some_and(|p| !self.absent && self.has_marks && self.total >= p)
    }
}

#[derive(Clone, Debug)]
pub struct BatchGroupInfo {
    pub id: i64,
    pub name: String,
    pub created: String,
    pub assessments: usize,
    pub students: usize,
    pub missing: usize,
    pub pass_marks: Option<f64>,
    pub co_target: f64,
}

#[derive(Clone, Debug)]
pub struct BatchInfo {
    pub id: i64,
    pub group_id: i64,
    pub name: String,
    pub exam_name: String,
    pub students: usize,
    pub questions: usize,
    /// Number of blank roll numbers and blank marks still to enter.
    pub missing: usize,
    /// Optional passing total marks threshold; totals below this are highlighted red.
    pub pass_marks: Option<f64>,
    /// Optional per-question maximum marks (length = `questions`).
    pub max_marks: Vec<Option<f64>>,
    /// Optional per-question Course Outcome label, e.g. `"CO1"` (length = `questions`).
    pub co_map: Vec<Option<String>>,
    /// Target percentage threshold for CO attainment (default 50%).
    pub co_target: f64,
    /// Optional scaled/weighted marks target for consolidated batch totals (e.g. scale /30 -> 20).
    pub weight_marks: Option<f64>,
}

impl BatchInfo {
    pub fn raw_max_total(&self) -> Option<f64> {
        if self.max_marks.is_empty() {
            return None;
        }
        self.max_marks
            .iter()
            .copied()
            .collect::<Option<Vec<_>>>()
            .map(|v| v.into_iter().sum())
    }

    pub fn effective_max(&self) -> Option<f64> {
        match (self.weight_marks, self.raw_max_total()) {
            (Some(w), Some(rm)) if rm > 0.0 => Some(w),
            _ => self.raw_max_total(),
        }
    }

    pub fn scale_factor(&self) -> f64 {
        match (self.weight_marks, self.raw_max_total()) {
            (Some(w), Some(rm)) if rm > 0.0 => w / rm,
            _ => 1.0,
        }
    }
}

const MARKS_TABLE: &str = "CREATE TABLE marks (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    batch_id INTEGER NOT NULL REFERENCES batches(id) ON DELETE CASCADE,
    row_idx INTEGER NOT NULL DEFAULT 0,
    student_id TEXT NOT NULL DEFAULT '',
    student TEXT NOT NULL DEFAULT '',
    question INTEGER NOT NULL,
    marks REAL,
    absent INTEGER NOT NULL DEFAULT 0
)";

pub fn open() -> rusqlite::Result<Connection> {
    let conn = Connection::open(DB_FILE)?;
    init_schema(&conn)?;
    Ok(conn)
}

#[cfg(test)]
pub fn open_in_memory() -> rusqlite::Result<Connection> {
    let conn = Connection::open_in_memory()?;
    init_schema(&conn)?;
    Ok(conn)
}

fn init_schema(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch(
        "PRAGMA foreign_keys = ON;
         CREATE TABLE IF NOT EXISTS course_batches (
             id INTEGER PRIMARY KEY AUTOINCREMENT,
             name TEXT NOT NULL,
             created_at TEXT NOT NULL DEFAULT (datetime('now','localtime')),
             pass_marks REAL,
             co_target REAL NOT NULL DEFAULT 50.0
         );
         CREATE TABLE IF NOT EXISTS batches (
             id INTEGER PRIMARY KEY AUTOINCREMENT,
             name TEXT NOT NULL,
             num_students INTEGER NOT NULL,
             num_questions INTEGER NOT NULL,
             created_at TEXT NOT NULL DEFAULT (datetime('now','localtime')),
             pass_marks REAL,
             max_marks TEXT NOT NULL DEFAULT '',
             co_map TEXT NOT NULL DEFAULT '',
             co_target REAL NOT NULL DEFAULT 50.0,
             group_id INTEGER REFERENCES course_batches(id) ON DELETE CASCADE,
             exam_name TEXT NOT NULL DEFAULT '',
             weight_marks REAL
         );",
    )?;
    if !table_column_exists(conn, "batches", "pass_marks")? {
        conn.execute("ALTER TABLE batches ADD COLUMN pass_marks REAL", [])?;
    }
    if !table_column_exists(conn, "batches", "max_marks")? {
        conn.execute("ALTER TABLE batches ADD COLUMN max_marks TEXT NOT NULL DEFAULT ''", [])?;
    }
    if !table_column_exists(conn, "batches", "co_map")? {
        conn.execute("ALTER TABLE batches ADD COLUMN co_map TEXT NOT NULL DEFAULT ''", [])?;
    }
    if !table_column_exists(conn, "batches", "co_target")? {
        conn.execute("ALTER TABLE batches ADD COLUMN co_target REAL NOT NULL DEFAULT 50.0", [])?;
    }
    if !table_column_exists(conn, "batches", "group_id")? {
        conn.execute("ALTER TABLE batches ADD COLUMN group_id INTEGER", [])?;
    }
    if !table_column_exists(conn, "batches", "exam_name")? {
        conn.execute("ALTER TABLE batches ADD COLUMN exam_name TEXT NOT NULL DEFAULT ''", [])?;
    }
    if !table_column_exists(conn, "batches", "weight_marks")? {
        conn.execute("ALTER TABLE batches ADD COLUMN weight_marks REAL", [])?;
    }

    // Migrate any ungrouped legacy assessments into their own `course_batches` parent row.
    let ungrouped: Vec<(i64, String, String, f64)> = conn
        .prepare("SELECT id, name, created_at, co_target FROM batches WHERE group_id IS NULL ORDER BY id")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
        .collect::<Result<_, _>>()?;
    for (bid, name, created_at, co_target) in ungrouped {
        conn.execute(
            "INSERT INTO course_batches (name, created_at, co_target) VALUES (?1, ?2, ?3)",
            params![name, created_at, co_target],
        )?;
        let gid = conn.last_insert_rowid();
        conn.execute(
            "UPDATE batches SET group_id = ?1, exam_name = CASE WHEN exam_name = '' THEN ?2 ELSE exam_name END WHERE id = ?3",
            params![gid, DEFAULT_EXAM_NAME, bid],
        )?;
    }

    let has_table = conn
        .prepare("SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'marks'")?
        .exists([])?;
    if !has_table {
        conn.execute(MARKS_TABLE, [])?;
    } else if !column_exists(conn, "row_idx")? {
        migrate(conn)?;
    } else if !column_exists(conn, "absent")? {
        conn.execute("ALTER TABLE marks ADD COLUMN absent INTEGER NOT NULL DEFAULT 0", [])?;
    }
    conn.execute("CREATE INDEX IF NOT EXISTS marks_cell ON marks (batch_id, row_idx, question)", [])?;
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS students (
             id INTEGER PRIMARY KEY AUTOINCREMENT,
             batch_id INTEGER NOT NULL REFERENCES batches(id) ON DELETE CASCADE,
             group_id INTEGER NOT NULL DEFAULT 0,
             row_idx INTEGER NOT NULL DEFAULT 0,
             prn TEXT NOT NULL DEFAULT '',
             name TEXT NOT NULL DEFAULT '',
             roll_number TEXT NOT NULL DEFAULT ''
         );
         CREATE INDEX IF NOT EXISTS students_batch ON students (batch_id, row_idx);",
    )?;
    if !table_column_exists(conn, "students", "group_id")? {
        conn.execute("ALTER TABLE students ADD COLUMN group_id INTEGER NOT NULL DEFAULT 0", [])?;
    }
    conn.execute("CREATE INDEX IF NOT EXISTS students_group ON students (group_id, row_idx)", [])?;
    conn.execute(
        "UPDATE students SET group_id = COALESCE((SELECT b.group_id FROM batches b WHERE b.id = students.batch_id), 0)
         WHERE group_id = 0 AND batch_id IN (SELECT id FROM batches)",
        [],
    )?;
    Ok(())
}

fn table_column_exists(conn: &Connection, table: &str, name: &str) -> rusqlite::Result<bool> {
    conn.prepare(&format!("SELECT 1 FROM pragma_table_info('{table}') WHERE name = ?1"))?
        .exists([name])
}

fn column_exists(conn: &Connection, name: &str) -> rusqlite::Result<bool> {
    table_column_exists(conn, "marks", name)
}

/// Upgrades a database from an older version (marks always filled, no row_idx).
fn migrate(conn: &Connection) -> rusqlite::Result<()> {
    if !column_exists(conn, "student_id")? {
        conn.execute("ALTER TABLE marks ADD COLUMN student_id TEXT NOT NULL DEFAULT ''", [])?;
    }
    let batches: Vec<(i64, usize)> = conn
        .prepare("SELECT id, num_questions FROM batches")?
        .query_map([], |r| Ok((r.get(0)?, r.get::<_, i64>(1)? as usize)))?
        .collect::<Result<_, _>>()?;
    let mut data: Vec<(i64, Vec<(String, Vec<f64>)>)> = Vec::new();
    for (id, nq) in batches {
        let mut stmt = conn.prepare(
            "SELECT COALESCE(NULLIF(student_id, ''), student), marks FROM marks WHERE batch_id = ?1 ORDER BY id",
        )?;
        let mut rows: Vec<(String, Vec<f64>)> = Vec::new();
        for r in stmt.query_map([id], |r| Ok((r.get::<_, String>(0)?, r.get::<_, f64>(1)?)))? {
            let (roll, m) = r?;
            match rows.last_mut() {
                Some((last, v)) if *last == roll && v.len() < nq => v.push(m),
                _ => rows.push((roll, vec![m])),
            }
        }
        data.push((id, rows));
    }
    let tx = conn.unchecked_transaction()?;
    tx.execute("ALTER TABLE marks RENAME TO marks_old", [])?;
    tx.execute(MARKS_TABLE, [])?;
    {
        let mut ins = tx.prepare(
            "INSERT INTO marks (batch_id, row_idx, student_id, question, marks) VALUES (?1, ?2, ?3, ?4, ?5)",
        )?;
        for (id, rows) in &data {
            for (ri, (roll, marks)) in rows.iter().enumerate() {
                for (q, m) in marks.iter().enumerate() {
                    ins.execute(params![id, ri as i64, roll, (q + 1) as i64, m])?;
                }
            }
        }
    }
    tx.execute("DROP TABLE marks_old", [])?;
    tx.commit()
}

const BATCH_SELECT: &str = "SELECT b.id, COALESCE(cb.name, b.name), b.num_students, b.num_questions, b.created_at,
    (SELECT COUNT(*) FROM marks m WHERE m.batch_id = b.id AND m.marks IS NULL AND m.absent = 0)
  + (SELECT COUNT(DISTINCT m.row_idx) FROM marks m WHERE m.batch_id = b.id AND m.student_id = ''),
    b.pass_marks, b.max_marks, b.co_map, b.co_target,
    COALESCE(b.group_id, 0), COALESCE(NULLIF(b.exam_name, ''), 'Assessment 1'), b.weight_marks
    FROM batches b
    LEFT JOIN course_batches cb ON cb.id = b.group_id";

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
    tx.execute("INSERT INTO course_batches (name) VALUES (?1)", [batch_name])?;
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
            conn.execute("DELETE FROM students WHERE group_id = ?1", [gid])?;
            conn.execute("DELETE FROM course_batches WHERE id = ?1", [gid])?;
        }
    } else {
        conn.execute("DELETE FROM students WHERE batch_id = ?1", [id])?;
    }
    Ok(())
}

pub fn delete_group(conn: &Connection, group_id: i64) -> rusqlite::Result<()> {
    conn.execute("DELETE FROM marks WHERE batch_id IN (SELECT id FROM batches WHERE group_id = ?1)", [group_id])?;
    conn.execute("DELETE FROM students WHERE group_id = ?1", [group_id])?;
    conn.execute("DELETE FROM batches WHERE group_id = ?1", [group_id])?;
    conn.execute("DELETE FROM course_batches WHERE id = ?1", [group_id])?;
    Ok(())
}

pub fn fmt(m: f64) -> String {
    if m.fract() == 0.0 { format!("{}", m as i64) } else { format!("{m}") }
}

fn safe_filename(s: &str) -> String {
    s.chars()
        .map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
        .collect()
}

/// Writes `<batch>_<id>.csv` in the current folder and returns its name.
pub fn export_csv(conn: &Connection, id: i64) -> Result<String, Box<dyn Error>> {
    export_csv_ordered(conn, id, None)
}

/// Writes `<batch>_<id>.csv` in the given row order (or entry order when `order` is `None`).
pub fn export_csv_ordered(conn: &Connection, id: i64, order: Option<&[usize]>) -> Result<String, Box<dyn Error>> {
    let (info, rows) = load(conn, id)?.ok_or("batch not found")?;
    let students = load_students(conn, id)?;
    let by_roll: HashMap<String, &StudentInfo> = students
        .iter()
        .map(|s| (s.roll_number.trim().to_ascii_lowercase(), s))
        .collect();
    let has_students = !students.is_empty();

    let path = if info.exam_name.is_empty() || info.exam_name == DEFAULT_EXAM_NAME {
        format!("{}_{}.csv", safe_filename(&info.name), id)
    } else {
        format!("{}_{}_{}.csv", safe_filename(&info.name), safe_filename(&info.exam_name), id)
    };
    let mut w = csv::Writer::from_path(&path)?;
    let mut header = if has_students {
        vec!["PRN".to_string(), "Name".to_string(), "Roll Number".to_string()]
    } else {
        vec!["Roll Number".to_string()]
    };
    header.extend((1..=info.questions).map(|q| format!("Q{q}")));
    header.push("Total".into());
    w.write_record(&header)?;
    let default_order: Vec<usize> = (0..rows.len()).collect();
    let indices = order.unwrap_or(&default_order);
    for &ri in indices {
        let Some((roll, marks, absent)) = rows.get(ri) else { continue };
        let mut rec = if has_students {
            let st = by_roll.get(&roll.trim().to_ascii_lowercase()).copied();
            vec![
                st.map(|s| s.prn.clone()).unwrap_or_default(),
                st.map(|s| s.name.clone()).unwrap_or_default(),
                roll.clone(),
            ]
        } else {
            vec![roll.clone()]
        };
        if *absent {
            rec.extend(marks.iter().map(|_| "A".to_string()));
            rec.push("A".into());
        } else {
            rec.extend(marks.iter().map(|m| m.map(fmt).unwrap_or_default()));
            rec.push(fmt(marks.iter().flatten().sum()));
        }
        w.write_record(&rec)?;
    }
    w.flush()?;
    Ok(path.to_string())
}

pub struct CoCsvRow {
    pub co: String,
    pub questions: String,
    pub max_marks: Option<f64>,
    pub present: usize,
    pub absent: usize,
    pub avg_marks: Option<f64>,
    pub avg_pct: Option<f64>,
    pub attained_count: usize,
    pub attainment_pct: Option<f64>,
    pub level: Option<u8>,
}

/// Writes `<batch>_<id>_co_attainment.csv` and returns its file name.
pub fn export_co_attainment_csv(
    batch_name: &str,
    id: i64,
    target_pct: f64,
    rows: &[CoCsvRow],
) -> Result<String, Box<dyn Error>> {
    let path = format!("{}_{}_co_attainment.csv", safe_filename(batch_name), id);
    export_co_attainment_csv_to(&path, target_pct, rows)
}

pub fn export_combined_co_attainment_csv(
    batch_name: &str,
    group_id: i64,
    target_pct: f64,
    rows: &[CoCsvRow],
) -> Result<String, Box<dyn Error>> {
    let path = format!("{}_{}_combined_co_attainment.csv", safe_filename(batch_name), group_id);
    export_co_attainment_csv_to(&path, target_pct, rows)
}

pub struct ConsolidatedCsvRow {
    pub prn: String,
    pub name: String,
    pub roll_number: String,
    pub scores: Vec<String>,
    pub grand_total: String,
    pub status: String,
}

pub fn export_consolidated_csv(
    batch_name: &str,
    group_id: i64,
    has_roster: bool,
    assessment_headers: &[String],
    rows: &[ConsolidatedCsvRow],
) -> Result<String, Box<dyn Error>> {
    let path = format!("{}_{}_consolidated.csv", safe_filename(batch_name), group_id);
    export_consolidated_csv_to(&path, has_roster, assessment_headers, rows)
}

pub fn export_consolidated_csv_to(
    path: &str,
    has_roster: bool,
    assessment_headers: &[String],
    rows: &[ConsolidatedCsvRow],
) -> Result<String, Box<dyn Error>> {
    let mut w = csv::Writer::from_path(path)?;
    let mut header = if has_roster {
        vec!["PRN".to_string(), "Name".to_string(), "Roll Number".to_string()]
    } else {
        vec!["Roll Number".to_string()]
    };
    header.extend(assessment_headers.iter().cloned());
    header.push("Grand Total".into());
    header.push("Status".into());
    w.write_record(&header)?;
    for r in rows {
        let mut rec = if has_roster {
            vec![r.prn.clone(), r.name.clone(), r.roll_number.clone()]
        } else {
            vec![r.roll_number.clone()]
        };
        rec.extend(r.scores.iter().cloned());
        rec.push(r.grand_total.clone());
        rec.push(r.status.clone());
        w.write_record(&rec)?;
    }
    w.flush()?;
    Ok(path.to_string())
}

pub fn export_co_attainment_csv_to(
    path: &str,
    target_pct: f64,
    rows: &[CoCsvRow],
) -> Result<String, Box<dyn Error>> {
    let mut w = csv::Writer::from_path(path)?;
    let target_hdr = format!("Attained (>= {}%)", fmt(target_pct));
    w.write_record([
        "CO",
        "Questions",
        "Max Marks",
        "Present",
        "Absent (Excluded)",
        "Class Avg",
        "Avg %",
        &target_hdr,
        "Attainment %",
        "Level (0-3)",
    ])?;
    for r in rows {
        w.write_record([
            r.co.clone(),
            r.questions.clone(),
            r.max_marks.map(fmt).unwrap_or_else(|| "Missing".into()),
            r.present.to_string(),
            r.absent.to_string(),
            r.avg_marks.map(|v| format!("{v:.2}")).unwrap_or_default(),
            r.avg_pct.map(|v| format!("{v:.1}%")).unwrap_or_default(),
            format!("{}/{}", r.attained_count, r.present),
            r.attainment_pct.map(|v| format!("{v:.1}%")).unwrap_or_default(),
            r.level.map(|l| format!("Level {l}")).unwrap_or_default(),
        ])?;
    }
    w.flush()?;
    Ok(path.to_string())
}

/// Loads all non-empty student mark records across all batches, joined with `students` PRN & Name.
pub fn load_all_records(conn: &Connection) -> rusqlite::Result<(Vec<BatchInfo>, Vec<QueryRecord>)> {
    let batches = list(conn)?;
    let mut records = Vec::new();
    for b in &batches {
        let Some((info, rows)) = load(conn, b.id)? else { continue };
        let roster = load_students(conn, b.id)?;
        let by_roll: HashMap<String, StudentInfo> = roster
            .into_iter()
            .map(|s| (s.roll_number.trim().to_ascii_lowercase(), s))
            .collect();
        for (ri, (roll, marks, absent)) in rows.into_iter().enumerate() {
            let has_marks = marks.iter().any(|m| m.is_some());
            if roll.trim().is_empty() && !has_marks && !absent {
                continue;
            }
            let st = by_roll.get(&roll.trim().to_ascii_lowercase());
            let total: f64 = marks.iter().flatten().sum();
            records.push(QueryRecord {
                batch_id: info.id,
                batch_name: info.name.clone(),
                exam_name: info.exam_name.clone(),
                row_idx: ri,
                prn: st.map(|s| s.prn.clone()).unwrap_or_default(),
                name: st.map(|s| s.name.clone()).unwrap_or_default(),
                roll_number: roll,
                marks,
                absent,
                total,
                has_marks,
                pass_marks: info.pass_marks,
                max_marks: info.max_marks.clone(),
                co_map: info.co_map.clone(),
            });
        }
    }
    Ok((batches, records))
}

/// Writes the filtered query records to `marks_query.csv` and returns its path.
pub fn export_query_csv(records: &[&QueryRecord]) -> Result<String, Box<dyn Error>> {
    export_query_csv_to(records, "marks_query.csv")
}

pub fn export_query_csv_to(records: &[&QueryRecord], path: &str) -> Result<String, Box<dyn Error>> {
    let max_q = records.iter().map(|r| r.marks.len()).max().unwrap_or(0);
    let mut w = csv::Writer::from_path(path)?;
    let mut header = vec![
        "Batch".to_string(),
        "PRN".to_string(),
        "Name".to_string(),
        "Roll Number".to_string(),
    ];
    header.extend((1..=max_q).map(|q| format!("Q{q}")));
    header.push("Total".into());
    header.push("Status".into());
    w.write_record(&header)?;
    for r in records {
        let mut rec = vec![
            r.batch_name.clone(),
            r.prn.clone(),
            r.name.clone(),
            r.roll_number.clone(),
        ];
        if r.absent {
            rec.extend((0..max_q).map(|q| if q < r.marks.len() { "A".into() } else { String::new() }));
            rec.push("A".into());
            rec.push("Absent".into());
        } else {
            for q in 0..max_q {
                let s = r.marks.get(q).copied().flatten().map(fmt).unwrap_or_default();
                rec.push(s);
            }
            rec.push(if r.has_marks { fmt(r.total) } else { String::new() });
            let status = if r.is_below_pass() {
                "Below Pass"
            } else if r.is_passed() {
                "Pass"
            } else if r.has_marks {
                "Entered"
            } else {
                "Pending"
            };
            rec.push(status.into());
        }
        w.write_record(&rec)?;
    }
    w.flush()?;
    Ok(path.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_students_csv_supports_headers_bom_quotes_and_headerless() {
        let dir = std::env::temp_dir();
        let p1 = dir.join(format!("marks_entry_roster_hdr_{}.csv", std::process::id()));
        std::fs::write(
            &p1,
            "\u{feff}Roll Number,Student Name,PRN\n101,Aarav Sharma,2310001\n102,Diya Patel,2310002\n",
        )
        .unwrap();
        let quoted = format!("\"{}\"", p1.display());
        let list = parse_students_csv(&quoted).unwrap();
        let _ = std::fs::remove_file(&p1);
        assert_eq!(
            list,
            vec![
                StudentInfo { prn: "2310001".into(), name: "Aarav Sharma".into(), roll_number: "101".into() },
                StudentInfo { prn: "2310002".into(), name: "Diya Patel".into(), roll_number: "102".into() },
            ]
        );

        let p2 = dir.join(format!("marks_entry_roster_nohdr_{}.csv", std::process::id()));
        std::fs::write(&p2, "2310009,Rohan Verma,109\n").unwrap();
        let list2 = parse_students_csv(p2.to_str().unwrap()).unwrap();
        let _ = std::fs::remove_file(&p2);
        assert_eq!(
            list2,
            vec![StudentInfo { prn: "2310009".into(), name: "Rohan Verma".into(), roll_number: "109".into() }]
        );
    }

    #[test]
    fn import_students_prefills_blank_batch_and_preserves_existing_marks() {
        let conn = open_in_memory().unwrap();
        let id = create_batch(&conn, "CSDS", 2, 1, None, &[]).unwrap();
        let roster = vec![
            StudentInfo { prn: "2310001".into(), name: "Aarav".into(), roll_number: "101".into() },
            StudentInfo { prn: "2310002".into(), name: "Diya".into(), roll_number: "102".into() },
        ];
        // Blank batch -> resizes to 2 and pre-fills roll numbers.
        assert!(import_students(&conn, id, &roster).unwrap());
        let (info, rows) = load(&conn, id).unwrap().unwrap();
        assert_eq!(info.students, 2);
        assert_eq!(rows[0].0, "101");
        assert_eq!(rows[1].0, "102");
        assert_eq!(load_students(&conn, id).unwrap(), roster);

        // Enter a mark, then re-import updated names -> preserves marks and updates students table.
        set_mark(&conn, id, 0, 1, Some(9.5)).unwrap();
        let updated = vec![
            StudentInfo { prn: "2310001".into(), name: "Aarav Sharma".into(), roll_number: "101".into() },
            StudentInfo { prn: "2310002".into(), name: "Diya Patel".into(), roll_number: "102".into() },
        ];
        assert!(!import_students(&conn, id, &updated).unwrap());
        let (_, rows_after) = load(&conn, id).unwrap().unwrap();
        assert_eq!(rows_after[0].1[0], Some(9.5));
        assert_eq!(load_students(&conn, id).unwrap(), updated);
    }

    #[test]
    fn parse_txt_roll_list_and_max_marks_roundtrip() {
        let dir = std::env::temp_dir();
        let txt = dir.join(format!("marks_entry_rolls_{}.txt", std::process::id()));
        std::fs::write(&txt, "Roll Number\n23BCE001\n23BCE002\n\n23BCE003\n").unwrap();
        let list = parse_students_csv(txt.to_str().unwrap()).unwrap();
        let _ = std::fs::remove_file(&txt);
        assert_eq!(list.len(), 3);
        assert_eq!(list[0].roll_number, "23BCE001");
        assert!(list[0].prn.is_empty() && list[0].name.is_empty());

        let conn = open_in_memory().unwrap();
        let mm = vec![Some(10.0), None, Some(20.0)];
        let id = create_batch(&conn, "Midterm", 3, 1, None, &mm).unwrap();
        assert!(import_students(&conn, id, &list).unwrap());
        let (info, rows) = load(&conn, id).unwrap().unwrap();
        assert_eq!(info.students, 3);
        assert_eq!(info.max_marks, mm);
        assert_eq!(rows[2].0, "23BCE003");
        // Plain roll list should not create empty PRN/Name rows in `students`.
        assert!(load_students(&conn, id).unwrap().is_empty());
    }

    #[test]
    fn load_all_records_and_export_query_csv_join_batches_and_roster() {
        let conn = open_in_memory().unwrap();
        let b1 = create_batch(&conn, "CSDS-A", 2, 2, Some(10.0), &[]).unwrap();
        import_students(
            &conn,
            b1,
            &[
                StudentInfo { prn: "231001".into(), name: "Aarav".into(), roll_number: "101".into() },
                StudentInfo { prn: "231002".into(), name: "Diya".into(), roll_number: "102".into() },
            ],
        )
        .unwrap();
        set_mark(&conn, b1, 0, 1, Some(8.0)).unwrap();
        set_mark(&conn, b1, 0, 2, Some(6.0)).unwrap();
        set_absent(&conn, b1, 1, true).unwrap();

        let b2 = create_batch(&conn, "ECE-B", 1, 1, Some(5.0), &[]).unwrap();
        set_roll(&conn, b2, 0, "201").unwrap();
        set_mark(&conn, b2, 0, 1, Some(3.0)).unwrap();

        let (batches, recs) = load_all_records(&conn).unwrap();
        assert_eq!(batches.len(), 2);
        assert_eq!(recs.len(), 3);
        let aarav = recs.iter().find(|r| r.roll_number == "101").unwrap();
        assert_eq!(aarav.prn, "231001");
        assert_eq!(aarav.name, "Aarav");
        assert!(aarav.is_passed());

        let out_path = std::env::temp_dir().join(format!("marks_query_test_{}.csv", std::process::id()));
        let refs: Vec<&QueryRecord> = recs.iter().collect();
        export_query_csv_to(&refs, out_path.to_str().unwrap()).unwrap();
        let csv_text = std::fs::read_to_string(&out_path).unwrap();
        let _ = std::fs::remove_file(&out_path);
        assert!(csv_text.contains("Batch,PRN,Name,Roll Number,Q1,Q2,Total,Status"));
        assert!(csv_text.contains("CSDS-A,231001,Aarav,101,8,6,14,Pass"));
        assert!(csv_text.contains("ECE-B,,,201,3,,3,Below Pass"));
    }

    #[test]
    fn co_map_and_target_persist_and_export_csv() {
        let conn = open_in_memory().unwrap();
        let id = create_batch(&conn, "DS", 3, 1, None, &[Some(10.0), Some(10.0), Some(20.0)]).unwrap();
        assert_eq!(normalize_co("1").unwrap(), Some("CO1".into()));
        assert_eq!(normalize_co(" co2 ").unwrap(), Some("CO2".into()));
        assert_eq!(normalize_co("   ").unwrap(), None);

        let cos = vec![Some("CO1".into()), Some("CO1".into()), Some("CO2".into())];
        set_co_map(&conn, id, &cos).unwrap();
        set_co_target(&conn, id, 60.0).unwrap();

        let (info, _) = load(&conn, id).unwrap().unwrap();
        assert_eq!(info.co_map, cos);
        assert_eq!(info.co_target, 60.0);

        let out_path = std::env::temp_dir().join(format!("co_att_test_{}.csv", std::process::id()));
        export_co_attainment_csv_to(
            out_path.to_str().unwrap(),
            60.0,
            &[CoCsvRow {
                co: "CO1".into(),
                questions: "Q1, Q2".into(),
                max_marks: Some(20.0),
                present: 4,
                absent: 1,
                avg_marks: Some(15.0),
                avg_pct: Some(75.0),
                attained_count: 3,
                attainment_pct: Some(75.0),
                level: Some(3),
            }],
        )
        .unwrap();
        let csv_text = std::fs::read_to_string(&out_path).unwrap();
        let _ = std::fs::remove_file(&out_path);
        assert!(csv_text.contains("CO,Questions,Max Marks,Present,Absent (Excluded),Class Avg,Avg %,Attained (>= 60%),Attainment %,Level (0-3)"));
        assert!(csv_text.contains("CO1,\"Q1, Q2\",20,4,1,15.00,75.0%,3/4,75.0%,Level 3"));
    }

    #[test]
    fn multi_assessment_batch_shares_roster_and_exports_consolidated() {
        let conn = open_in_memory().unwrap();
        let mse_id = create_batch_with_exam(
            &conn,
            "CSDS-A",
            "Mid Sem",
            2,
            2,
            None,
            &[Some(15.0), Some(15.0)],
        )
        .unwrap();
        import_students(
            &conn,
            mse_id,
            &[
                StudentInfo { prn: "231001".into(), name: "Aarav".into(), roll_number: "101".into() },
                StudentInfo { prn: "231002".into(), name: "Diya".into(), roll_number: "102".into() },
            ],
        )
        .unwrap();
        let (mse_info, _) = load(&conn, mse_id).unwrap().unwrap();
        assert_eq!(mse_info.exam_name, "Mid Sem");
        let gid = mse_info.group_id;

        // Add Practicals under same batch: roll numbers and PRN/Name are inherited automatically!
        let prac_id = create_assessment(
            &conn,
            gid,
            "Practicals",
            1,
            None,
            None,
            &[Some(20.0)],
            Some(20.0),
        )
        .unwrap();
        let (prac_info, prac_rows) = load(&conn, prac_id).unwrap().unwrap();
        assert_eq!(prac_info.students, 2);
        assert_eq!(prac_rows[0].0, "101");
        assert_eq!(prac_rows[1].0, "102");
        assert_eq!(load_students(&conn, prac_id).unwrap().len(), 2);

        let (grp, assessments) = load_group(&conn, gid).unwrap().unwrap();
        assert_eq!(grp.assessments, 2);
        assert_eq!(assessments.len(), 2);

        let out = std::env::temp_dir().join(format!("consolidated_test_{}.csv", std::process::id()));
        export_consolidated_csv_to(
            out.to_str().unwrap(),
            true,
            &["Mid Sem (/20)".into(), "Practicals (/20)".into()],
            &[ConsolidatedCsvRow {
                prn: "231001".into(),
                name: "Aarav".into(),
                roll_number: "101".into(),
                scores: vec!["16".into(), "18".into()],
                grand_total: "34".into(),
                status: "Pass".into(),
            }],
        )
        .unwrap();
        let txt = std::fs::read_to_string(&out).unwrap();
        let _ = std::fs::remove_file(&out);
        assert!(txt.contains("PRN,Name,Roll Number,Mid Sem (/20),Practicals (/20),Grand Total,Status"));
        assert!(txt.contains("231001,Aarav,101,16,18,34,Pass"));
    }
}
