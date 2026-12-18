use rusqlite::{params, Connection};
use std::error::Error;

pub const DB_FILE: &str = "marks.db";

/// (roll number, marks per question (None = not entered yet), absent)
pub type Row = (String, Vec<Option<f64>>, bool);

pub struct BatchInfo {
    pub id: i64,
    pub name: String,
    pub students: usize,
    pub questions: usize,
    pub created: String,
    /// Number of blank roll numbers and blank marks still to enter.
    pub missing: usize,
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
    conn.execute_batch(
        "PRAGMA foreign_keys = ON;
         CREATE TABLE IF NOT EXISTS batches (
             id INTEGER PRIMARY KEY AUTOINCREMENT,
             name TEXT NOT NULL,
             num_students INTEGER NOT NULL,
             num_questions INTEGER NOT NULL,
             created_at TEXT NOT NULL DEFAULT (datetime('now','localtime'))
         );",
    )?;
    let has_table = conn
        .prepare("SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'marks'")?
        .exists([])?;
    if !has_table {
        conn.execute(MARKS_TABLE, [])?;
    } else if !column_exists(&conn, "row_idx")? {
        migrate(&conn)?;
    } else if !column_exists(&conn, "absent")? {
        conn.execute("ALTER TABLE marks ADD COLUMN absent INTEGER NOT NULL DEFAULT 0", [])?;
    }
    conn.execute("CREATE INDEX IF NOT EXISTS marks_cell ON marks (batch_id, row_idx, question)", [])?;
    Ok(conn)
}

fn column_exists(conn: &Connection, name: &str) -> rusqlite::Result<bool> {
    conn.prepare("SELECT 1 FROM pragma_table_info('marks') WHERE name = ?1")?.exists([name])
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

const BATCH_SELECT: &str = "SELECT b.id, b.name, b.num_students, b.num_questions, b.created_at,
    (SELECT COUNT(*) FROM marks m WHERE m.batch_id = b.id AND m.marks IS NULL AND m.absent = 0)
  + (SELECT COUNT(DISTINCT m.row_idx) FROM marks m WHERE m.batch_id = b.id AND m.student_id = '')
    FROM batches b";

fn batch_from_row(r: &rusqlite::Row) -> rusqlite::Result<BatchInfo> {
    Ok(BatchInfo {
        id: r.get(0)?,
        name: r.get(1)?,
        students: r.get::<_, i64>(2)? as usize,
        questions: r.get::<_, i64>(3)? as usize,
        created: r.get(4)?,
        missing: r.get::<_, i64>(5)? as usize,
    })
}

pub fn list(conn: &Connection) -> rusqlite::Result<Vec<BatchInfo>> {
    let mut stmt = conn.prepare(&format!("{BATCH_SELECT} ORDER BY b.id DESC"))?;
    let rows = stmt.query_map([], batch_from_row)?;
    rows.collect()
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
pub fn create_batch(conn: &Connection, name: &str, questions: usize, students: usize) -> rusqlite::Result<i64> {
    let tx = conn.unchecked_transaction()?;
    tx.execute(
        "INSERT INTO batches (name, num_students, num_questions) VALUES (?1, ?2, ?3)",
        params![name, students as i64, questions as i64],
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

pub fn delete(conn: &Connection, id: i64) -> rusqlite::Result<()> {
    conn.execute("DELETE FROM marks WHERE batch_id = ?1", [id])?;
    conn.execute("DELETE FROM batches WHERE id = ?1", [id])?;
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
    let (info, rows) = load(conn, id)?.ok_or("batch not found")?;
    let path = format!("{}_{}.csv", safe_filename(&info.name), id);
    let mut w = csv::Writer::from_path(&path)?;
    let mut header = vec!["Roll Number".to_string()];
    header.extend((1..=info.questions).map(|q| format!("Q{q}")));
    header.push("Total".into());
    w.write_record(&header)?;
    for (roll, marks, absent) in rows {
        let mut rec = vec![roll];
        if absent {
            rec.extend(marks.iter().map(|_| "A".to_string()));
            rec.push("A".into());
        } else {
            rec.extend(marks.iter().map(|m| m.map(fmt).unwrap_or_default()));
            rec.push(fmt(marks.iter().flatten().sum()));
        }
        w.write_record(&rec)?;
    }
    w.flush()?;
    Ok(path)
}
