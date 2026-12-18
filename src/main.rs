use rusqlite::{params, Connection};
use std::io::{self, Write};

const DB_FILE: &str = "marks.db";

fn prompt(msg: &str) -> String {
    print!("{msg}");
    io::stdout().flush().ok();
    let mut s = String::new();
    if io::stdin().read_line(&mut s).unwrap_or(0) == 0 {
        println!("\nInput closed. Exiting.");
        std::process::exit(0);
    }
    s.trim().to_string()
}

fn prompt_nonempty(msg: &str) -> String {
    loop {
        let s = prompt(msg);
        if !s.is_empty() {
            return s;
        }
        println!("  Value cannot be empty.");
    }
}

fn prompt_usize(msg: &str, min: usize) -> usize {
    loop {
        match prompt(msg).parse::<usize>() {
            Ok(n) if n >= min => return n,
            _ => println!("  Please enter a whole number >= {min}."),
        }
    }
}

fn prompt_marks(msg: &str) -> f64 {
    loop {
        match prompt(msg).parse::<f64>() {
            Ok(m) if m >= 0.0 && m.is_finite() => return m,
            _ => println!("  Please enter a non-negative number."),
        }
    }
}

fn init_db(conn: &Connection) -> rusqlite::Result<()> {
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
    Ok(())
}

type Row = (String, String, Vec<f64>); // (student id, name, marks per question)

fn fmt(m: f64) -> String {
    if m.fract() == 0.0 { format!("{}", m as i64) } else { format!("{m}") }
}

fn safe_filename(s: &str) -> String {
    s.chars()
        .map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
        .collect()
}

fn enter_marks(conn: &mut Connection) -> Result<(), Box<dyn std::error::Error>> {
    let batch = prompt_nonempty("Batch name: ");
    let n_students = prompt_usize("Number of students: ", 1);
    let n_questions = prompt_usize("Number of questions: ", 1);

    let mut rows: Vec<Row> = Vec::new();
    for i in 1..=n_students {
        println!("\n--- Student {i} of {n_students} ---");
        let sid = prompt_nonempty("Student ID: ");
        let name = prompt_nonempty("Student name: ");
        let marks: Vec<f64> = (1..=n_questions)
            .map(|q| prompt_marks(&format!("  Marks for Q{q}: ")))
            .collect();
        rows.push((sid, name, marks));
    }

    // Save to SQLite in a single transaction.
    let tx = conn.transaction()?;
    tx.execute(
        "INSERT INTO batches (name, num_students, num_questions) VALUES (?1, ?2, ?3)",
        params![batch, n_students as i64, n_questions as i64],
    )?;
    let batch_id = tx.last_insert_rowid();
    {
        let mut stmt = tx.prepare(
            "INSERT INTO marks (batch_id, student_id, student, question, marks) VALUES (?1, ?2, ?3, ?4, ?5)",
        )?;
        for (sid, name, marks) in &rows {
            for (q, m) in marks.iter().enumerate() {
                stmt.execute(params![batch_id, sid, name, (q + 1) as i64, m])?;
            }
        }
    }
    tx.commit()?;

    let path = format!("{}_{}.csv", safe_filename(&batch), batch_id);
    export_csv(conn, batch_id, &path)?;
    println!("\nSaved to {DB_FILE} (batch id {batch_id}) and written to {path}");
    Ok(())
}

/// Loads a batch as (student, marks-per-question) rows plus the question count.
fn load_batch(conn: &Connection, id: i64) -> rusqlite::Result<Option<(String, usize, Vec<Row>)>> {
    let head = conn.query_row(
        "SELECT name, num_questions FROM batches WHERE id = ?1",
        [id],
        |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)? as usize)),
    );
    let (name, nq) = match head {
        Ok(h) => h,
        Err(rusqlite::Error::QueryReturnedNoRows) => return Ok(None),
        Err(e) => return Err(e),
    };
    let mut stmt = conn.prepare(
        "SELECT student_id, student, marks FROM marks WHERE batch_id = ?1 ORDER BY id",
    )?;
    let mut rows: Vec<Row> = Vec::new();
    for r in stmt.query_map([id], |r| {
        Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, f64>(2)?))
    })? {
        let (sid, s, m) = r?;
        match rows.last_mut() {
            Some((lid, last, v)) if *lid == sid && *last == s && v.len() < nq => v.push(m),
            _ => rows.push((sid, s, vec![m])),
        }
    }
    Ok(Some((name, nq, rows)))
}

fn export_csv(conn: &Connection, id: i64, path: &str) -> Result<(), Box<dyn std::error::Error>> {
    let (_, nq, rows) = load_batch(conn, id)?.ok_or("batch not found")?;
    let mut w = csv::Writer::from_path(path)?;
    let mut header = vec!["Student ID".to_string(), "Student".to_string()];
    header.extend((1..=nq).map(|q| format!("Q{q}")));
    header.push("Total".into());
    w.write_record(&header)?;
    for (sid, s, marks) in rows {
        let mut rec = vec![sid, s];
        rec.extend(marks.iter().map(|m| fmt(*m)));
        rec.push(fmt(marks.iter().sum()));
        w.write_record(&rec)?;
    }
    w.flush()?;
    Ok(())
}

fn list_batches(conn: &Connection) -> rusqlite::Result<Vec<i64>> {
    let mut stmt = conn.prepare(
        "SELECT id, name, num_students, num_questions, created_at FROM batches ORDER BY id",
    )?;
    let items: Vec<(i64, String, i64, i64, String)> = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?
        .collect::<Result<_, _>>()?;
    if items.is_empty() {
        println!("\nNo batches saved yet.");
    } else {
        println!("\n{:<4} {:<20} {:>9} {:>10}  {}", "ID", "Batch", "Students", "Questions", "Created");
        for (id, name, s, q, c) in &items {
            println!("{id:<4} {name:<20} {s:>9} {q:>10}  {c}");
        }
    }
    Ok(items.into_iter().map(|i| i.0).collect())
}

fn view_data(conn: &Connection) -> Result<(), Box<dyn std::error::Error>> {
    let ids = list_batches(conn)?;
    if ids.is_empty() {
        return Ok(());
    }
    let id = prompt_usize("\nBatch ID to view (0 to cancel): ", 0) as i64;
    if id == 0 {
        return Ok(());
    }
    let Some((name, nq, rows)) = load_batch(conn, id)? else {
        println!("No batch with id {id}.");
        return Ok(());
    };
    println!("\nBatch: {name}");
    let wi = rows.iter().map(|r| r.0.chars().count()).max().unwrap_or(10).max(10);
    let w = rows.iter().map(|r| r.1.chars().count()).max().unwrap_or(7).max(7);
    print!("{:<wi$} {:<w$}", "Student ID", "Student");
    for q in 1..=nq {
        print!(" {:>7}", format!("Q{q}"));
    }
    println!(" {:>8}", "Total");
    for (sid, s, marks) in &rows {
        print!("{sid:<wi$} {s:<w$}");
        for m in marks {
            print!(" {:>7}", fmt(*m));
        }
        println!(" {:>8}", fmt(marks.iter().sum()));
    }
    if prompt("\nRe-export this batch to CSV? (y/N): ").eq_ignore_ascii_case("y") {
        let path = format!("{}_{}.csv", safe_filename(&name), id);
        export_csv(conn, id, &path)?;
        println!("Written to {path}");
    }
    Ok(())
}

fn main() {
    let mut conn = match Connection::open(DB_FILE).and_then(|c| init_db(&c).map(|_| c)) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("Could not open database {DB_FILE}: {e}");
            std::process::exit(1);
        }
    };
    loop {
        println!("\n=== Marks Entry ===\n1. Enter new marks\n2. View saved data\n3. Exit");
        let res = match prompt("Choose: ").as_str() {
            "1" => enter_marks(&mut conn),
            "2" => view_data(&conn),
            "3" => break,
            _ => {
                println!("Invalid choice.");
                Ok(())
            }
        };
        if let Err(e) = res {
            eprintln!("Error: {e}");
        }
    }
}
