use rusqlite::Connection;
use std::collections::HashMap;
use std::error::Error;

use super::*;

pub(super) fn safe_filename(s: &str) -> String {
    s.chars()
        .map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
        .collect()
}

pub const EXPORTS_DIR: &str = "exports";

pub(super) fn ensure_export_path(parts: &[&str], filename: &str) -> Result<String, Box<dyn Error>> {
    let mut path = std::path::PathBuf::from(EXPORTS_DIR);
    for p in parts {
        path.push(p);
    }
    std::fs::create_dir_all(&path)?;
    path.push(filename);
    Ok(path.to_string_lossy().into_owned())
}

pub(super) fn batch_export_path(batch_name: &str, category: &str, filename: &str) -> Result<String, Box<dyn Error>> {
    let raw = safe_filename(batch_name);
    let folder = if raw.is_empty() { "batch" } else { raw.as_str() };
    ensure_export_path(&[folder, category], filename)
}

pub(super) fn assessment_export_stem(info: &BatchInfo, id: i64) -> String {
    if info.exam_name.is_empty() {
        format!("assessment_{id}")
    } else {
        format!("{}_{}", safe_filename(&info.exam_name), id)
    }
}

/// Writes `exports/<batch>/assessments/<exam>_<id>.csv` and returns its path.
pub fn export_csv(conn: &Connection, id: i64) -> Result<String, Box<dyn Error>> {
    export_csv_ordered(conn, id, None)
}

/// Writes `exports/<batch>/assessments/<exam>_<id>.csv` in the given row order (or entry order when `order` is `None`).
pub fn export_csv_ordered(conn: &Connection, id: i64, order: Option<&[usize]>) -> Result<String, Box<dyn Error>> {
    let (info, rows) = load(conn, id)?.ok_or("batch not found")?;
    let students = load_students(conn, id)?;
    let by_roll: HashMap<String, &StudentInfo> = students
        .iter()
        .map(|s| (s.roll_number.trim().to_ascii_lowercase(), s))
        .collect();
    let has_students = !students.is_empty();
    let (sections, project_groups, student_groups) = if info.group_id > 0 {
        (
            load_sections(conn, info.group_id)?,
            load_project_groups(conn, info.group_id)?,
            load_student_groups(conn, info.group_id)?,
        )
    } else {
        (Vec::new(), Vec::new(), HashMap::new())
    };
    let has_sections = !sections.is_empty();
    let has_groups = !project_groups.is_empty() || !student_groups.is_empty();
    let show_meta = !info.subject.trim().is_empty() || info.exam_type == ExamType::Practical;

    let filename = format!("{}.csv", assessment_export_stem(&info, id));
    let path = batch_export_path(&info.name, "assessments", &filename)?;
    let mut w = csv::Writer::from_path(&path)?;
    let mut header = if has_students {
        vec!["PRN".to_string(), "Name".to_string(), "Roll Number".to_string()]
    } else {
        vec!["Roll Number".to_string()]
    };
    if show_meta {
        header.push("Subject".into());
        header.push("Type".into());
    }
    if has_sections {
        header.push("Section".into());
    }
    header.extend((1..=info.questions).map(|q| format!("Q{q}")));
    header.push("Total".into());
    if has_groups {
        header.push("Group".into());
        header.push("Project".into());
    }
    w.write_record(&header)?;
    let default_order: Vec<usize> = (0..rows.len()).collect();
    let indices = order.unwrap_or(&default_order);
    for &ri in indices {
        let Some((roll, marks, absent)) = rows.get(ri) else { continue };
        let key = roll.trim().to_ascii_lowercase();
        let mut rec = if has_students {
            let st = by_roll.get(&key).copied();
            vec![
                st.map(|s| s.prn.clone()).unwrap_or_default(),
                st.map(|s| s.name.clone()).unwrap_or_default(),
                roll.clone(),
            ]
        } else {
            vec![roll.clone()]
        };
        if show_meta {
            rec.push(info.subject.clone());
            rec.push(info.exam_type.label().into());
        }
        if has_sections {
            rec.push(
                section_for_roll(&sections, roll)
                    .map(|s| s.label.clone())
                    .unwrap_or_default(),
            );
        }
        if *absent {
            rec.extend(marks.iter().map(|_| "A".to_string()));
            rec.push("A".into());
        } else {
            rec.extend(marks.iter().map(|m| m.map(fmt).unwrap_or_default()));
            rec.push(fmt(marks.iter().flatten().sum()));
        }
        if has_groups {
            let group_no = student_groups.get(&key).cloned().unwrap_or_default();
            let title = project_title(&project_groups, &group_no).unwrap_or("").to_string();
            rec.push(group_no);
            rec.push(title);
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

/// Writes `exports/<batch>/co_attainment/<id>_co_attainment.csv` and returns its path.
pub fn export_co_attainment_csv(
    batch_name: &str,
    id: i64,
    target_pct: f64,
    rows: &[CoCsvRow],
) -> Result<String, Box<dyn Error>> {
    let filename = format!("assessment_{id}_co_attainment.csv");
    let path = batch_export_path(batch_name, "co_attainment", &filename)?;
    export_co_attainment_csv_to(&path, target_pct, rows)
}

pub fn export_combined_co_attainment_csv(
    batch_name: &str,
    _group_id: i64,
    target_pct: f64,
    rows: &[CoCsvRow],
) -> Result<String, Box<dyn Error>> {
    let path = batch_export_path(batch_name, "co_attainment", "combined_co_attainment.csv")?;
    export_co_attainment_csv_to(&path, target_pct, rows)
}

pub struct ConsolidatedCsvRow {
    pub prn: String,
    pub name: String,
    pub roll_number: String,
    pub scores: Vec<String>,
    pub grand_total: String,
    pub status: String,
    pub section: String,
    pub group_number: String,
    pub project_title: String,
    /// Grand total split by exam type (empty when not applicable).
    pub theory_total: String,
    pub practical_total: String,
}

pub fn export_consolidated_csv(
    batch_name: &str,
    _group_id: i64,
    has_roster: bool,
    assessment_headers: &[String],
    rows: &[ConsolidatedCsvRow],
) -> Result<String, Box<dyn Error>> {
    let filename = format!("{}_consolidated.csv", safe_filename(batch_name));
    let path = batch_export_path(batch_name, "consolidated", &filename)?;
    export_consolidated_csv_to(&path, has_roster, assessment_headers, rows)
}

pub fn export_consolidated_csv_to(
    path: &str,
    has_roster: bool,
    assessment_headers: &[String],
    rows: &[ConsolidatedCsvRow],
) -> Result<String, Box<dyn Error>> {
    let has_section = rows.iter().any(|r| !r.section.is_empty());
    let has_group = rows.iter().any(|r| !r.group_number.is_empty());
    let has_split = rows.iter().any(|r| !r.practical_total.is_empty());
    let mut w = csv::Writer::from_path(path)?;
    let mut header = if has_roster {
        vec!["PRN".to_string(), "Name".to_string(), "Roll Number".to_string()]
    } else {
        vec!["Roll Number".to_string()]
    };
    if has_section {
        header.push("Section".into());
    }
    header.extend(assessment_headers.iter().cloned());
    header.push("Grand Total".into());
    if has_split {
        header.push("Theory".into());
        header.push("Practical".into());
    }
    header.push("Status".into());
    if has_group {
        header.push("Group".into());
        header.push("Project".into());
    }
    w.write_record(&header)?;
    for r in rows {
        let mut rec = if has_roster {
            vec![r.prn.clone(), r.name.clone(), r.roll_number.clone()]
        } else {
            vec![r.roll_number.clone()]
        };
        if has_section {
            rec.push(r.section.clone());
        }
        rec.extend(r.scores.iter().cloned());
        rec.push(r.grand_total.clone());
        if has_split {
            rec.push(r.theory_total.clone());
            rec.push(r.practical_total.clone());
        }
        rec.push(r.status.clone());
        if has_group {
            rec.push(r.group_number.clone());
            rec.push(r.project_title.clone());
        }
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
        let (sections, project_groups, student_groups) = if info.group_id > 0 {
            (
                load_sections(conn, info.group_id)?,
                load_project_groups(conn, info.group_id)?,
                load_student_groups(conn, info.group_id)?,
            )
        } else {
            (Vec::new(), Vec::new(), HashMap::new())
        };
        for (ri, (roll, marks, absent)) in rows.into_iter().enumerate() {
            let has_marks = marks.iter().any(|m| m.is_some());
            if roll.trim().is_empty() && !has_marks && !absent {
                continue;
            }
            let key = roll.trim().to_ascii_lowercase();
            let st = by_roll.get(&key);
            let total: f64 = marks.iter().flatten().sum();
            let group_number = student_groups.get(&key).cloned().unwrap_or_default();
            let project_title = project_title(&project_groups, &group_number).unwrap_or("").to_string();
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
                section: section_for_roll(&sections, &key)
                    .map(|s| s.label.clone())
                    .unwrap_or_default(),
                group_number,
                project_title,
                subject: info.subject.clone(),
                subject_code: info.subject_code.clone(),
                exam_type: info.exam_type,
            });
        }
    }
    Ok((batches, records))
}

/// Writes the filtered query records to `exports/queries/marks_query.csv` and returns its path.
pub fn export_query_csv(records: &[&QueryRecord]) -> Result<String, Box<dyn Error>> {
    let path = ensure_export_path(&["queries"], "marks_query.csv")?;
    export_query_csv_to(records, &path)
}

pub fn export_query_csv_to(records: &[&QueryRecord], path: &str) -> Result<String, Box<dyn Error>> {
    let max_q = records.iter().map(|r| r.marks.len()).max().unwrap_or(0);
    let has_section = records.iter().any(|r| !r.section.is_empty());
    let has_group = records.iter().any(|r| !r.group_number.is_empty());
    let has_meta = records
        .iter()
        .any(|r| !r.subject.is_empty() || r.exam_type == ExamType::Practical);
    let has_subject_code = records.iter().any(|r| !r.subject_code.is_empty());
    let mut w = csv::Writer::from_path(path)?;
    let mut header = vec![
        "Batch".to_string(),
        "PRN".to_string(),
        "Name".to_string(),
        "Roll Number".to_string(),
    ];
    if has_meta {
        header.push("Subject".into());
        if has_subject_code {
            header.push("Subject Code".into());
        }
        header.push("Type".into());
    }
    if has_section {
        header.push("Section".into());
    }
    header.extend((1..=max_q).map(|q| format!("Q{q}")));
    header.push("Total".into());
    header.push("Status".into());
    if has_group {
        header.push("Group".into());
        header.push("Project".into());
    }
    w.write_record(&header)?;
    for r in records {
        let mut rec = vec![
            r.batch_name.clone(),
            r.prn.clone(),
            r.name.clone(),
            r.roll_number.clone(),
        ];
        if has_meta {
            rec.push(r.subject.clone());
            if has_subject_code {
                rec.push(r.subject_code.clone());
            }
            rec.push(r.exam_type.label().into());
        }
        if has_section {
            rec.push(r.section.clone());
        }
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
        if has_group {
            rec.push(r.group_number.clone());
            rec.push(r.project_title.clone());
        }
        w.write_record(&rec)?;
    }
    w.flush()?;
    Ok(path.to_string())
}

