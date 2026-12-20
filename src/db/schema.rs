use rusqlite::{params, Connection};

use super::*;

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

pub fn open() -> Result<Connection, Box<dyn std::error::Error>> {
    let path = db_path();
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    migrate_local_db(&path);
    open_at(&path)
}

/// Opens (and initializes) a database at a custom path, e.g. from `--db`.
pub fn open_at(path: &std::path::Path) -> Result<Connection, Box<dyn std::error::Error>> {
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir)?;
    }
    let conn = Connection::open(path)?;
    init_schema(&conn)?;
    Ok(conn)
}

/// Copies a `marks.db` from the current directory into the home folder once,
/// so data entered before the move is not lost. The original file is kept.
fn migrate_local_db(target: &std::path::Path) {
    let local = std::path::Path::new("marks.db");
    if !target.exists() && local.exists() {
        let _ = std::fs::copy(local, target);
    }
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
             co_target REAL NOT NULL DEFAULT 50.0,
             ff_department TEXT NOT NULL DEFAULT '',
             ff_course_name TEXT NOT NULL DEFAULT '',
             ff_course_code TEXT NOT NULL DEFAULT '',
             ff_year_div_branch TEXT NOT NULL DEFAULT '',
             ff_faculty_name TEXT NOT NULL DEFAULT '',
             ff_viewing_slot TEXT NOT NULL DEFAULT '',
             ff_show_roll INTEGER NOT NULL DEFAULT 1,
             ff_show_prn INTEGER NOT NULL DEFAULT 1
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
    for col in [
        "ff_department",
        "ff_course_name",
        "ff_course_code",
        "ff_year_div_branch",
        "ff_faculty_name",
        "ff_viewing_slot",
    ] {
        if !table_column_exists(conn, "course_batches", col)? {
            conn.execute(
                &format!("ALTER TABLE course_batches ADD COLUMN {col} TEXT NOT NULL DEFAULT ''"),
                [],
            )?;
        }
    }
    for col in ["ff_show_roll", "ff_show_prn"] {
        if !table_column_exists(conn, "course_batches", col)? {
            conn.execute(
                &format!("ALTER TABLE course_batches ADD COLUMN {col} INTEGER NOT NULL DEFAULT 1"),
                [],
            )?;
        }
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
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS settings (
             key TEXT PRIMARY KEY,
             value TEXT NOT NULL
         );",
    )?;
    conn.execute(
        "UPDATE students SET group_id = COALESCE((SELECT b.group_id FROM batches b WHERE b.id = students.batch_id), 0)
         WHERE group_id = 0 AND batch_id IN (SELECT id FROM batches)",
        [],
    )?;
    Ok(())
}

/// Reads a persisted setting (e.g. the chosen theme), if present.
pub fn get_setting(conn: &Connection, key: &str) -> Option<String> {
    conn.query_row("SELECT value FROM settings WHERE key = ?1", [key], |r| r.get(0)).ok()
}

/// Persists a setting; an empty value clears it.
pub fn set_setting(conn: &Connection, key: &str, value: &str) -> rusqlite::Result<()> {
    if value.is_empty() {
        conn.execute("DELETE FROM settings WHERE key = ?1", [key])?;
    } else {
        conn.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
    }
    Ok(())
}

fn table_column_exists(conn: &Connection, table: &str, name: &str) -> rusqlite::Result<bool> {    conn.prepare(&format!("SELECT 1 FROM pragma_table_info('{table}') WHERE name = ?1"))?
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

