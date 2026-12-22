use rusqlite::{params, Connection};
use std::error::Error;

use super::*;
use super::csv_export::batch_export_path;
use super::typst::{compile_typst_if_available, typst_str};

/// The subject that FF:876 metadata is remembered under: the most used
/// subject of the batch's assessments (if any).
pub fn primary_subject(conn: &Connection, group_id: i64) -> Option<i64> {
    conn.query_row(
        "SELECT subject_id FROM batches
         WHERE group_id = ?1 AND subject_id IS NOT NULL
         GROUP BY subject_id ORDER BY COUNT(*) DESC, subject_id LIMIT 1",
        [group_id],
        |r| r.get(0),
    )
    .ok()
}

pub fn load_ack_meta(conn: &Connection, group_id: i64) -> rusqlite::Result<AckFormMeta> {
    if let Some(sid) = primary_subject(conn, group_id) {
        let from_subject = conn
            .query_row(
                "SELECT department, course_name, course_code, year_div_branch, faculty_name, viewing_slot,
                        show_roll, show_prn
                 FROM subject_ff876 WHERE subject_id = ?1",
                [sid],
                |r| {
                    Ok(AckFormMeta {
                        department: r.get(0)?,
                        course_name: r.get(1)?,
                        course_code: r.get(2)?,
                        year_div_branch: r.get(3)?,
                        faculty_name: r.get(4)?,
                        viewing_slot: r.get(5)?,
                        show_roll: r.get::<_, i64>(6)? != 0,
                        show_prn: r.get::<_, i64>(7)? != 0,
                    })
                },
            )
            .ok();
        if let Some(meta) = from_subject {
            return Ok(meta);
        }
    }
    conn.query_row(
        "SELECT ff_department, ff_course_name, ff_course_code, ff_year_div_branch, ff_faculty_name, ff_viewing_slot,
                ff_show_roll, ff_show_prn
         FROM course_batches WHERE id = ?1",
        [group_id],
        |r| {
            Ok(AckFormMeta {
                department: r.get(0)?,
                course_name: r.get(1)?,
                course_code: r.get(2)?,
                year_div_branch: r.get(3)?,
                faculty_name: r.get(4)?,
                viewing_slot: r.get(5)?,
                show_roll: r.get::<_, i64>(6)? != 0,
                show_prn: r.get::<_, i64>(7)? != 0,
            })
        },
    )
}

/// Saves FF:876 metadata under the batch's subject when it has one (shared by
/// every batch using that subject), otherwise under the batch itself.
pub fn save_ack_meta(conn: &Connection, group_id: i64, meta: &AckFormMeta) -> rusqlite::Result<()> {
    if let Some(sid) = primary_subject(conn, group_id) {
        conn.execute(
            "INSERT INTO subject_ff876
                 (subject_id, department, course_name, course_code, year_div_branch, faculty_name, viewing_slot, show_roll, show_prn)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
             ON CONFLICT(subject_id) DO UPDATE SET
                 department = excluded.department,
                 course_name = excluded.course_name,
                 course_code = excluded.course_code,
                 year_div_branch = excluded.year_div_branch,
                 faculty_name = excluded.faculty_name,
                 viewing_slot = excluded.viewing_slot,
                 show_roll = excluded.show_roll,
                 show_prn = excluded.show_prn",
            params![
                sid,
                meta.department.trim(),
                meta.course_name.trim(),
                meta.course_code.trim(),
                meta.year_div_branch.trim(),
                meta.faculty_name.trim(),
                meta.viewing_slot.trim(),
                if meta.show_roll { 1i64 } else { 0i64 },
                if meta.show_prn { 1i64 } else { 0i64 },
            ],
        )?;
        return Ok(());
    }
    conn.execute(
        "UPDATE course_batches
         SET ff_department = ?1, ff_course_name = ?2, ff_course_code = ?3,
             ff_year_div_branch = ?4, ff_faculty_name = ?5, ff_viewing_slot = ?6,
             ff_show_roll = ?7, ff_show_prn = ?8
         WHERE id = ?9",
        params![
            meta.department.trim(),
            meta.course_name.trim(),
            meta.course_code.trim(),
            meta.year_div_branch.trim(),
            meta.faculty_name.trim(),
            meta.viewing_slot.trim(),
            if meta.show_roll { 1i64 } else { 0i64 },
            if meta.show_prn { 1i64 } else { 0i64 },
            group_id
        ],
    )?;
    Ok(())
}

/// Generates VIT official form FF: 876 ("Acknowledgement from Students on viewing ESE answer books")
/// as `exports/<batch>/forms/FF876_acknowledgement.typ` (and compiles `.pdf` if `typst` is on `PATH`).
#[allow(dead_code)]
pub fn export_ff876_typst(
    conn: &Connection,
    group_id: i64,
    batch_name: &str,
    meta: &AckFormMeta,
) -> Result<String, Box<dyn Error>> {
    let options = Ff876IdentifierOptions::from(meta);
    export_ff876_typst_with_options(conn, group_id, batch_name, meta, options)
}

pub fn export_ff876_typst_with_options(
    conn: &Connection,
    group_id: i64,
    batch_name: &str,
    meta: &AckFormMeta,
    options: Ff876IdentifierOptions,
) -> Result<String, Box<dyn Error>> {
    let path = batch_export_path(batch_name, "forms", "FF876_acknowledgement.typ")?;
    export_ff876_typst_to_with_options(conn, group_id, meta, options, &path)
}

#[allow(dead_code)]
pub fn export_ff876_typst_to(
    conn: &Connection,
    group_id: i64,
    meta: &AckFormMeta,
    path: &str,
) -> Result<String, Box<dyn Error>> {
    let options = Ff876IdentifierOptions::from(meta);
    export_ff876_typst_to_with_options(conn, group_id, meta, options, path)
}

pub fn export_ff876_typst_to_with_options(
    conn: &Connection,
    group_id: i64,
    meta: &AckFormMeta,
    options: Ff876IdentifierOptions,
    path: &str,
) -> Result<String, Box<dyn Error>> {
    use std::fmt::Write as _;
    let roster = load_group_students(conn, group_id)?;
    let students: Vec<(String, String, String)> = if !roster.is_empty() {
        roster
            .into_iter()
            .map(|s| (s.roll_number, s.prn, s.name))
            .collect()
    } else {
        load_group_rolls(conn, group_id)?
            .into_iter()
            .map(|r| (r, String::new(), String::new()))
            .collect()
    };
    let show_roll = options.include_roll;
    let show_prn = options.include_prn;
    let show_id = show_roll || show_prn;

    let field_line = |label: &str, val: &str, min_w: &str| -> String {
        if val.trim().is_empty() {
            format!(
                "#par(leading: 0.6em)[{label} #box(width: {min_w}, stroke: (bottom: 0.6pt + black))[]]"
            )
        } else {
            format!(
                "#par(leading: 0.6em)[{label} #box(stroke: (bottom: 0.6pt + black), inset: (x: 4pt, bottom: 1pt))[{}]]",
                format!("#({})", typst_str(val.trim()))
            )
        }
    };

    let mut doc = String::new();
    let _ = writeln!(doc, "#set page(paper: \"a4\", margin: (x: 2.2cm, y: 2.2cm))");
    let _ = writeln!(
        doc,
        "#set text(font: (\"Times New Roman\", \"Liberation Serif\", \"DejaVu Serif\"), size: 10.5pt, fill: black)"
    );
    let _ = writeln!(
        doc,
        "#box(width: 100%, stroke: (bottom: 0.8pt + black), inset: (bottom: 2pt))["
    );
    let _ = writeln!(
        doc,
        "  #text(weight: \"bold\", size: 12pt)[Vishwakarma Institute of Technology]"
    );
    let _ = writeln!(doc, "  #h(1fr)");
    let _ = writeln!(
        doc,
        "  #text(weight: \"bold\", size: 10.5pt)[Issue 01 : Rev No. 00 : Dt. 05/02/26]"
    );
    let _ = writeln!(doc, "]");
    let _ = writeln!(doc, "#v(10pt)");
    let _ = writeln!(
        doc,
        "#grid(columns: (1fr, auto), text(weight: \"bold\")[Title: Acknowledgement from Students on viewing ESE answer books], text(weight: \"bold\")[FF: 876])"
    );
    let _ = writeln!(doc, "#v(14pt)");
    let _ = writeln!(doc, "{}", field_line("Department :", &meta.department, "4.6cm"));
    let _ = writeln!(doc, "#v(4pt)");
    let _ = writeln!(doc, "{}", field_line("Course Name :", &meta.course_name, "4.6cm"));
    let _ = writeln!(doc, "#v(4pt)");
    let _ = writeln!(doc, "{}", field_line("Course Code :", &meta.course_code, "4.6cm"));
    let _ = writeln!(doc, "#v(4pt)");
    let _ = writeln!(
        doc,
        "{}",
        field_line("Year, Division and Branch :", &meta.year_div_branch, "4.6cm")
    );
    let _ = writeln!(doc, "#v(4pt)");
    let _ = writeln!(doc, "{}", field_line("Name of Faculty:", &meta.faculty_name, "4.6cm"));
    let _ = writeln!(doc, "#v(4pt)");
    let _ = writeln!(
        doc,
        "{}",
        field_line(
            "Date & Time slot for viewing ESE answer books :",
            &meta.viewing_slot,
            "4.6cm"
        )
    );
    let _ = writeln!(doc, "#v(14pt)");
    let _ = writeln!(
        doc,
        "Following are the list of students who have seen their answer books of the course mentioned above."
    );
    let _ = writeln!(doc, "#v(12pt)");
    let _ = writeln!(doc, "#table(");
    if show_id {
        let id_header = match (show_roll, show_prn) {
            (true, true) => "Roll no /\\ PRN",
            (true, false) => "Roll no",
            (false, true) => "PRN",
            (false, false) => unreachable!(),
        };
        let _ = writeln!(doc, "  columns: (2.3cm, 1fr, 3.6cm),");
        let _ = writeln!(doc, "  align: (center + horizon, left + horizon, center + horizon),");
        let _ = writeln!(doc, "  rows: (auto, 0.85cm),");
        let _ = writeln!(doc, "  inset: (x: 5pt, y: 3pt),");
        let _ = writeln!(doc, "  stroke: 0.6pt + black,");
        let _ = writeln!(
            doc,
            "  text(weight: \"bold\", size: 9.5pt)[{id_header}], align(center, text(weight: \"bold\", size: 10pt)[Name of Student]), text(weight: \"bold\", size: 10pt)[Sign],"
        );
    } else {
        let _ = writeln!(doc, "  columns: (1fr, 3.6cm),");
        let _ = writeln!(doc, "  align: (left + horizon, center + horizon),");
        let _ = writeln!(doc, "  rows: (auto, 0.85cm),");
        let _ = writeln!(doc, "  inset: (x: 5pt, y: 3pt),");
        let _ = writeln!(doc, "  stroke: 0.6pt + black,");
        let _ = writeln!(
            doc,
            "  align(center, text(weight: \"bold\", size: 10pt)[Name of Student]), text(weight: \"bold\", size: 10pt)[Sign],"
        );
    }
    for (roll, prn, name) in &students {
        if show_id {
            let roll = roll.trim();
            let prn = prn.trim();
            let id_expr = match (show_roll, show_prn) {
                (true, true) if !roll.is_empty() && !prn.is_empty() => format!(
                    "text(size: 8.5pt)[#({}) \\ #text(size: 7.5pt)[#({})]]",
                    typst_str(roll),
                    typst_str(prn)
                ),
                (true, true) => format!(
                    "text(size: 9pt, {})",
                    typst_str(if !roll.is_empty() { roll } else { prn })
                ),
                (true, false) => format!("text(size: 9pt, {})", typst_str(roll)),
                (false, true) => format!("text(size: 9pt, {})", typst_str(prn)),
                (false, false) => unreachable!(),
            };
            let _ = writeln!(
                doc,
                "  {id_expr}, text(size: 9.5pt, {}), \"\",",
                typst_str(name)
            );
        } else {
            let _ = writeln!(doc, "  text(size: 9.5pt, {}), \"\",", typst_str(name));
        }
    }
    let _ = writeln!(doc, ")");
    let _ = writeln!(doc, "#v(18pt)");
    let _ = writeln!(doc, "Signature of faculty:");
    let _ = writeln!(doc, "#v(12pt)");
    let _ = writeln!(doc, "Date:");

    std::fs::write(path, doc)?;
    Ok(compile_typst_if_available(path))
}

