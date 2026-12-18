use rusqlite::{params, Connection};
use std::error::Error;

pub const DB_FILE: &str = "marks.db";

/// (roll number, marks per question)
pub type Row = (String, Vec<f64>);

pub struct BatchInfo {
    pub id: i64,
    pub name: String,
    pub students: usize,
    pub questions: usize,
    pub created: String,
}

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
         );
         CREATE TABLE IF NOT EXISTS marks (
             id INTEGER PRIMARY KEY AUTOINCREMENT,
             batch_id INTEGER NOT NULL REFERENCES batches(id) ON DELETE CASCADE,
             student_id TEXT NOT NULL DEFAULT '',
             student TEXT NOT NULL,
             question INTEGER NOT NULL,
             marks REAL NOT NULL
         );",
    )?;
    // Upgrade databases created before the student_id column existed.
    let has_col = conn
        .prepare("SELECT 1 FROM pragma_table_info('marks') WHERE name = 'student_id'")?
        .exists([])?;
    if !has_col {
        conn.execute("ALTER TABLE marks ADD COLUMN student_id TEXT NOT NULL DEFAULT ''", [])?;
    }
    Ok(conn)
}

pub fn list(conn: &Connection) -> rusqlite::Result<Vec<BatchInfo>> {
    let mut stmt = conn.prepare(
        "SELECT id, name, num_students, num_questions, created_at FROM batches ORDER BY id DESC",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok(BatchInfo {
            id: r.get(0)?,
            name: r.get(1)?,
            students: r.get::<_, i64>(2)? as usize,
            questions: r.get::<_, i64>(3)? as usize,
            created: r.get(4)?,
        })
    })?;
    rows.collect()
}

pub fn load(conn: &Connection, id: i64) -> rusqlite::Result<Option<(BatchInfo, Vec<Row>)>> {
    let info = conn.query_row(
        "SELECT id, name, num_students, num_questions, created_at FROM batches WHERE id = ?1",
        [id],
        |r| {
            Ok(BatchInfo {
                id: r.get(0)?,
                name: r.get(1)?,
                students: r.get::<_, i64>(2)? as usize,
                questions: r.get::<_, i64>(3)? as usize,
                created: r.get(4)?,
            })
        },
    );
    let info = match info {
        Ok(i) => i,
        Err(rusqlite::Error::QueryReturnedNoRows) => return Ok(None),
        Err(e) => return Err(e),
    };
    let mut stmt = conn.prepare(
        "SELECT COALESCE(NULLIF(student_id, ''), student), marks FROM marks WHERE batch_id = ?1 ORDER BY id",
    )?;
    let mut rows: Vec<Row> = Vec::new();
    for r in stmt.query_map([id], |r| Ok((r.get::<_, String>(0)?, r.get::<_, f64>(1)?)))? {
        let (roll, m) = r?;
        match rows.last_mut() {
            Some((last, v)) if *last == roll && v.len() < info.questions => v.push(m),
            _ => rows.push((roll, vec![m])),
        }
    }
    Ok(Some((info, rows)))
}

/// Inserts a new batch (id = None) or replaces an existing one. Returns the batch id.
pub fn save(
    conn: &mut Connection,
    id: Option<i64>,
    name: &str,
    questions: usize,
    rows: &[Row],
) -> rusqlite::Result<i64> {
    let tx = conn.transaction()?;
    let id = match id {
        Some(id) => {
            tx.execute(
                "UPDATE batches SET name = ?1, num_students = ?2, num_questions = ?3 WHERE id = ?4",
                params![name, rows.len() as i64, questions as i64, id],
            )?;
            tx.execute("DELETE FROM marks WHERE batch_id = ?1", [id])?;
            id
        }
        None => {
            tx.execute(
                "INSERT INTO batches (name, num_students, num_questions) VALUES (?1, ?2, ?3)",
                params![name, rows.len() as i64, questions as i64],
            )?;
            tx.last_insert_rowid()
        }
    };
    {
        let mut stmt = tx.prepare(
            "INSERT INTO marks (batch_id, student_id, student, question, marks) VALUES (?1, ?2, '', ?3, ?4)",
        )?;
        for (roll, marks) in rows {
            for (q, m) in marks.iter().enumerate() {
                stmt.execute(params![id, roll, (q + 1) as i64, m])?;
            }
        }
    }
    tx.commit()?;
    Ok(id)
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
    for (roll, marks) in rows {
        let mut rec = vec![roll];
        rec.extend(marks.iter().map(|m| fmt(*m)));
        rec.push(fmt(marks.iter().sum()));
        w.write_record(&rec)?;
    }
    w.flush()?;
    Ok(path)
}
