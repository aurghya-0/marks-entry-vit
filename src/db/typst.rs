use rusqlite::Connection;
use std::collections::HashMap;
use std::error::Error;
use std::path::Path;

use super::*;
use super::csv_export::{assessment_export_stem, batch_export_path};

#[derive(Clone, Copy)]
pub enum TypstAlign {
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy)]
pub enum TypstTone {
    Normal,
    Pass,
    Fail,
    Absent,
    Muted,
    Bold,
}

pub struct TypstCell {
    pub text: String,
    pub tone: TypstTone,
}

impl TypstCell {
    pub fn plain(text: impl Into<String>) -> Self {
        Self { text: text.into(), tone: TypstTone::Normal }
    }
    pub fn styled(text: impl Into<String>, tone: TypstTone) -> Self {
        Self { text: text.into(), tone }
    }
}

pub(super) fn typst_str(s: &str) -> String {
    let clean: String = s
        .chars()
        .map(|c| if c == '\n' || c == '\r' || c == '\t' { ' ' } else { c })
        .collect();
    format!(
        "\"{}\"",
        clean.replace('\\', "\\\\").replace('"', "\\\"")
    )
}

fn typst_cell_expr(cell: &TypstCell) -> String {
    let q = typst_str(&cell.text);
    match cell.tone {
        TypstTone::Normal => q,
        TypstTone::Bold => format!("text(weight: \"bold\", {q})"),
        TypstTone::Pass => format!("text(fill: rgb(\"#15803d\"), weight: \"bold\", {q})"),
        TypstTone::Fail => format!("text(fill: rgb(\"#dc2626\"), weight: \"bold\", {q})"),
        TypstTone::Absent => format!("text(fill: rgb(\"#b45309\"), weight: \"bold\", {q})"),
        TypstTone::Muted => format!("text(fill: rgb(\"#64748b\"), {q})"),
    }
}

/// Header block for a generated Typst report.
pub struct TypstHeader<'a> {
    /// Department or organisation line shown above the title.
    pub org: Option<&'a str>,
    /// Main heading (course or batch name).
    pub title: &'a str,
    /// Exam/assessment name, rendered as its own heading.
    pub exam: Option<&'a str>,
    /// One-line summary under the headings.
    pub subtitle: &'a str,
    /// Extra label/value pairs shown in a two-column strip.
    pub details: &'a [(String, String)],
}

fn typst_header_block(h: &TypstHeader) -> String {
    use std::fmt::Write as _;
    let mut s = String::new();
    let _ = writeln!(s, "#align(center)[");
    let _ = writeln!(
        s,
        "  #text(size: 8.5pt, weight: \"bold\", tracking: 1.1pt, fill: rgb(\"#334155\"), {})",
        typst_str("VISHWAKARMA INSTITUTE OF TECHNOLOGY")
    );
    if let Some(org) = h.org.map(str::trim).filter(|o| !o.is_empty()) {
        let _ = writeln!(s, "  #linebreak()");
        let _ = writeln!(s, "  #text(size: 8.5pt, fill: rgb(\"#475569\"), {})", typst_str(org));
    }
    let _ = writeln!(s, "  #v(4pt)");
    let _ = writeln!(
        s,
        "  #text(size: 14pt, weight: \"bold\", fill: rgb(\"#0f172a\"), {})",
        typst_str(h.title)
    );
    if let Some(exam) = h.exam.map(str::trim).filter(|e| !e.is_empty() && *e != DEFAULT_EXAM_NAME) {
        let _ = writeln!(s, "  #v(2pt)");
        let _ = writeln!(
            s,
            "  #text(size: 10.5pt, weight: \"bold\", tracking: 0.8pt, fill: rgb(\"#1e1b4b\"), {})",
            typst_str(&exam.to_uppercase())
        );
    }
    let _ = writeln!(s, "  #v(3pt)");
    let _ = writeln!(
        s,
        "  #text(size: 8.5pt, fill: rgb(\"#475569\"), {})",
        typst_str(h.subtitle)
    );
    let _ = writeln!(s, "]");

    if !h.details.is_empty() {
        let _ = writeln!(s, "#v(6pt)");
        let _ = writeln!(
            s,
            "#box(width: 100%, stroke: (top: 0.5pt + rgb(\"#cbd5e1\"), bottom: 0.5pt + rgb(\"#cbd5e1\")), inset: (y: 4pt))["
        );
        let _ = writeln!(s, "  #grid(columns: (1fr, 1fr), gutter: 6pt,");
        for (label, value) in h.details {
            let _ = writeln!(s, "    [*{}:* #({})],", label, typst_str(value));
        }
        let _ = writeln!(s, "  )");
        let _ = writeln!(s, "]");
    }
    s
}

/// Page and text defaults shared by every generated Typst report.
pub(super) fn typst_page_setup(landscape: bool) -> String {
    use std::fmt::Write as _;
    let mut doc = String::new();
    let _ = writeln!(
        doc,
        "#set page(paper: \"a4\", flipped: {landscape}, margin: (x: 1.6cm, y: 1.5cm), footer: context align(right, text(size: 8pt, fill: rgb(\"#64748b\"))[Page #counter(page).display(\"1 / 1\", both: true)]))"
    );
    let _ = writeln!(
        doc,
        "#set text(font: (\"Times New Roman\", \"Liberation Serif\", \"DejaVu Serif\"), size: 10pt, fill: rgb(\"#111827\"))"
    );
    let _ = writeln!(doc, "#set par(leading: 0.65em)");
    let _ = writeln!(doc, "#show table: set text(size: 8.5pt)");
    doc
}

/// The `#table(...)` expression for one report table.
pub(super) fn typst_table_expr(
    headers: &[String],
    col_widths: &[&str],
    aligns: &[TypstAlign],
    rows: &[Vec<TypstCell>],
) -> String {
    use std::fmt::Write as _;
    let mut doc = String::new();
    let align_str = aligns
        .iter()
        .map(|a| match a {
            TypstAlign::Left => "left",
            TypstAlign::Center => "center",
            TypstAlign::Right => "right",
        })
        .collect::<Vec<_>>()
        .join(", ");
    let cols_str = col_widths.join(", ");

    let _ = writeln!(doc, "#table(");
    let _ = writeln!(doc, "  columns: ({cols_str}),");
    let _ = writeln!(doc, "  align: ({align_str}),");
    let _ = writeln!(doc, "  inset: (x: 5pt, y: 4pt),");
    let _ = writeln!(doc, "  stroke: 0.4pt + rgb(\"#cbd5e1\"),");
    let _ = writeln!(
        doc,
        "  fill: (_, y) => if y == 0 {{ rgb(\"#f1f5f9\") }} else {{ white }},"
    );
    let hdr_cells = headers
        .iter()
        .map(|h| format!("text(fill: rgb(\"#0f172a\"), weight: \"bold\", {})", typst_str(h)))
        .collect::<Vec<_>>()
        .join(", ");
    let _ = writeln!(doc, "  table.header({hdr_cells}),");
    for row in rows {
        let line = row.iter().map(typst_cell_expr).collect::<Vec<_>>().join(", ");
        let _ = writeln!(doc, "  {line},");
    }
    let _ = writeln!(doc, ")");
    doc
}

/// Shared Typst document writer producing a ready-to-compile A4 `.typ` report.
pub fn write_typst_table(
    path: &str,
    header: &TypstHeader,
    headers: &[String],
    col_widths: &[&str],
    aligns: &[TypstAlign],
    rows: &[Vec<TypstCell>],
    footer_note: Option<&str>,
) -> Result<String, Box<dyn Error>> {
    use std::fmt::Write as _;
    let landscape = headers.len() > 8;
    let mut doc = typst_page_setup(landscape);
    doc.push_str(&typst_header_block(header));
    let _ = writeln!(doc, "#v(10pt)");
    doc.push_str(&typst_table_expr(headers, col_widths, aligns, rows));
    if let Some(note) = footer_note.filter(|s| !s.is_empty()) {
        let _ = writeln!(doc, "#v(6pt)");
        let _ = writeln!(
            doc,
            "#text(size: 8pt, fill: rgb(\"#475569\"), {})",
            typst_str(note)
        );
    }
    std::fs::write(path, doc)?;
    Ok(compile_typst_if_available(path))
}

/// Exports an already-rendered table (`ExportTable`) as a Typst report.
pub fn export_table_typst(
    path: &str,
    title: &str,
    exam: &str,
    subtitle: &str,
    table: &ExportTable,
) -> Result<String, Box<dyn Error>> {
    let widths: Vec<&str> = table
        .headers
        .iter()
        .enumerate()
        .map(|(i, _)| if i == 0 { "1fr" } else { "auto" })
        .collect();
    let aligns: Vec<TypstAlign> = table
        .headers
        .iter()
        .enumerate()
        .map(|(i, _)| if i == 0 { TypstAlign::Left } else { TypstAlign::Right })
        .collect();
    let rows: Vec<Vec<TypstCell>> = table
        .rows
        .iter()
        .map(|r| r.iter().map(TypstCell::plain).collect())
        .collect();
    let header = TypstHeader {
        org: None,
        title,
        exam: (!exam.is_empty()).then_some(exam),
        subtitle,
        details: &[],
    };
    write_typst_table(path, &header, &table.headers, &widths, &aligns, &rows, None)
}

/// Compiles `typ_path` to a sibling `.pdf` if `typst` is installed on `PATH`, removing the
/// intermediate `.typ` file on success. Keeps `.typ` as fallback if `typst` is missing or fails.
pub(super) fn compile_typst_if_available(typ_path: &str) -> String {
    let pdf_path = Path::new(typ_path).with_extension("pdf");
    match std::process::Command::new("typst")
        .arg("compile")
        .arg(typ_path)
        .arg(&pdf_path)
        .output()
    {
        Ok(out) if out.status.success() => {
            let _ = std::fs::remove_file(typ_path);
            pdf_path.display().to_string()
        }
        Ok(out) => {
            let err = String::from_utf8_lossy(&out.stderr);
            let first = err.lines().find(|l| !l.trim().is_empty()).unwrap_or("unknown error").trim();
            format!("{typ_path} (PDF compile failed: {first})")
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => typ_path.to_string(),
        Err(e) => format!("{typ_path} (PDF compile failed: {e})"),
    }
}

pub fn export_typst_ordered(conn: &Connection, id: i64, order: Option<&[usize]>) -> Result<String, Box<dyn Error>> {
    let (info, _) = load(conn, id)?.ok_or("batch not found")?;
    let filename = format!("{}.typ", assessment_export_stem(&info, id));
    let path = batch_export_path(&info.name, "assessments", &filename)?;
    export_typst_ordered_to(conn, id, order, &path)
}

pub fn export_typst_ordered_to(
    conn: &Connection,
    id: i64,
    order: Option<&[usize]>,
    path: &str,
) -> Result<String, Box<dyn Error>> {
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

    let mut headers = vec!["#".to_string()];
    let mut widths: Vec<&str> = vec!["auto"];
    let mut aligns = vec![TypstAlign::Right];
    if has_students {
        headers.extend(["PRN".into(), "Name".into()]);
        widths.extend(["auto", "1fr"]);
        aligns.extend([TypstAlign::Left, TypstAlign::Left]);
    }
    headers.push("Roll".into());
    widths.push("auto");
    aligns.push(TypstAlign::Left);
    if has_sections {
        headers.push("Section".into());
        widths.push("auto");
        aligns.push(TypstAlign::Left);
    }

    for q in 0..info.questions {
        let h = match (
            info.co_map.get(q).and_then(|c| c.as_deref()),
            info.max_marks.get(q).copied().flatten(),
        ) {
            (Some(co), Some(m)) => format!("Q{} {co} (/{})", q + 1, fmt(m)),
            (Some(co), None) => format!("Q{} {co}", q + 1),
            (None, Some(m)) => format!("Q{} (/{})", q + 1, fmt(m)),
            (None, None) => format!("Q{}", q + 1),
        };
        headers.push(h);
        widths.push("auto");
        aligns.push(TypstAlign::Right);
    }
    let total_max = info.raw_max_total();
    headers.push(match total_max {
        Some(tm) => format!("Total (/{})", fmt(tm)),
        None => "Total".into(),
    });
    widths.push("auto");
    aligns.push(TypstAlign::Right);
    if has_groups {
        headers.extend(["Group".into(), "Project".into()]);
        widths.extend(["auto", "1fr"]);
        aligns.extend([TypstAlign::Left, TypstAlign::Left]);
    }

    let default_order: Vec<usize> = (0..rows.len()).collect();
    let indices = order.unwrap_or(&default_order);

    let mut q_sums = vec![0.0; info.questions];
    let mut q_cnts = vec![0usize; info.questions];
    let mut tot_sum = 0.0;
    let mut tot_cnt = 0usize;
    let mut abs_cnt = 0usize;
    let mut t_rows = Vec::with_capacity(indices.len() + 1);

    for (di, &ri) in indices.iter().enumerate() {
        let Some((roll, marks, absent)) = rows.get(ri) else { continue };
        let mut cells = vec![TypstCell::styled((di + 1).to_string(), TypstTone::Muted)];
        if has_students {
            let st = by_roll.get(&roll.trim().to_ascii_lowercase()).copied();
            cells.push(TypstCell::plain(st.map(|s| s.prn.as_str()).unwrap_or("—")));
            cells.push(TypstCell::plain(st.map(|s| s.name.as_str()).unwrap_or("—")));
        }
        cells.push(TypstCell::styled(
            if roll.trim().is_empty() { "—" } else { roll.as_str() },
            TypstTone::Bold,
        ));
        if has_sections {
            cells.push(TypstCell::styled(
                section_for_roll(&sections, roll).map(|s| s.label.as_str()).unwrap_or("—"),
                TypstTone::Muted,
            ));
        }
        if *absent {
            abs_cnt += 1;
            for _ in 0..info.questions {
                cells.push(TypstCell::styled("A", TypstTone::Absent));
            }
            cells.push(TypstCell::styled("Absent", TypstTone::Absent));
        } else {
            let has_any = marks.iter().any(|m| m.is_some());
            for q in 0..info.questions {
                match marks.get(q).copied().flatten() {
                    Some(v) => {
                        q_sums[q] += v;
                        q_cnts[q] += 1;
                        let over = info.max_marks.get(q).copied().flatten().is_some_and(|mx| v > mx);
                        cells.push(TypstCell::styled(
                            fmt(v),
                            if over { TypstTone::Fail } else { TypstTone::Normal },
                        ));
                    }
                    None => cells.push(TypstCell::styled("—", TypstTone::Muted)),
                }
            }
            if has_any {
                let tot: f64 = marks.iter().flatten().sum();
                tot_sum += tot;
                tot_cnt += 1;
                let tone = match info.pass_marks {
                    Some(p) if tot < p => TypstTone::Fail,
                    Some(_) => TypstTone::Pass,
                    None => TypstTone::Bold,
                };
                cells.push(TypstCell::styled(fmt(tot), tone));
            } else {
                cells.push(TypstCell::styled("—", TypstTone::Muted));
            }
        }
        if has_groups {
            let key = roll.trim().to_ascii_lowercase();
            let group_no = student_groups.get(&key).cloned().unwrap_or_default();
            let title = project_title(&project_groups, &group_no).unwrap_or("").to_string();
            cells.push(TypstCell::styled(
                if group_no.is_empty() { "—".to_string() } else { group_no },
                TypstTone::Muted,
            ));
            cells.push(TypstCell::plain(if title.is_empty() { "—".to_string() } else { title }));
        }
        t_rows.push(cells);
    }

    let mut avg_row = vec![TypstCell::plain("")];
    if has_students {
        avg_row.push(TypstCell::plain(""));
        avg_row.push(TypstCell::plain(""));
    }
    avg_row.push(TypstCell::styled("Average", TypstTone::Bold));
    if has_sections {
        avg_row.push(TypstCell::plain(""));
    }
    for q in 0..info.questions {
        let s = if q_cnts[q] > 0 {
            format!("{:.1}", q_sums[q] / q_cnts[q] as f64)
        } else {
            "—".into()
        };
        avg_row.push(TypstCell::styled(s, TypstTone::Bold));
    }
    avg_row.push(TypstCell::styled(
        if tot_cnt > 0 { format!("{:.1}", tot_sum / tot_cnt as f64) } else { "—".into() },
        TypstTone::Bold,
    ));
    if has_groups {
        avg_row.push(TypstCell::plain(""));
        avg_row.push(TypstCell::plain(""));
    }
    t_rows.push(avg_row);

    let pass_part = info
        .pass_marks
        .map(|p| format!(" · Pass ≥ {}", fmt(p)))
        .unwrap_or_default();
    let subtitle = format!(
        "Students: {} · Marked: {} · Absent: {}{pass_part}",
        indices.len(),
        tot_cnt,
        abs_cnt
    );
    let ack = (info.group_id > 0).then(|| load_ack_meta(conn, info.group_id).ok()).flatten();
    let mut details = vec![("Batch".to_string(), info.name.clone())];
    let subject_label = info.subject_label();
    if !subject_label.is_empty() {
        details.push(("Subject".to_string(), subject_label));
    }
    details.push(("Exam type".to_string(), info.exam_type.label().to_string()));
    if let Some(a) = &ack {
        for (label, value) in [
            ("Course code", a.course_code.as_str()),
            ("Faculty", a.faculty_name.as_str()),
            ("Year / Div / Branch", a.year_div_branch.as_str()),
        ] {
            if !value.trim().is_empty() {
                details.push((label.to_string(), value.trim().to_string()));
            }
        }
    }
    if !info.exam_date.is_empty() || !info.exam_from.is_empty() || !info.exam_to.is_empty() {
        let time = match (info.exam_from.is_empty(), info.exam_to.is_empty()) {
            (false, false) => format!(" {}–{}", info.exam_from, info.exam_to),
            (false, true) => format!(" from {}", info.exam_from),
            (true, false) => format!(" until {}", info.exam_to),
            (true, true) => String::new(),
        };
        details.push(("Exam schedule".to_string(), format!("{}{time}", info.exam_date).trim().to_string()));
    }
    if !info.section_ids.is_empty() {
        let labels = sections
            .iter()
            .filter(|s| info.section_ids.contains(&s.id))
            .map(|s| s.label.clone())
            .collect::<Vec<_>>()
            .join(", ");
        if !labels.is_empty() {
            details.push(("Sections".to_string(), labels));
        }
    }
    let title = ack
        .as_ref()
        .map(|a| a.course_name.trim())
        .filter(|s| !s.is_empty())
        .unwrap_or(info.name.as_str());
    let header = TypstHeader {
        org: ack
            .as_ref()
            .map(|a| a.department.as_str())
            .filter(|s| !s.trim().is_empty()),
        title,
        exam: Some(info.exam_name.as_str()),
        subtitle: &subtitle,
        details: &details,
    };
    write_typst_table(
        path,
        &header,
        &headers,
        &widths,
        &aligns,
        &t_rows,
        Some("Generated by marks-entry-vit"),
    )
}

pub fn export_consolidated_typst(
    batch_name: &str,
    _group_id: i64,
    has_roster: bool,
    assessment_headers: &[String],
    subject_headers: &[ConsolidatedSubjectHeader],
    rows: &[ConsolidatedCsvRow],
    subtitle: &str,
) -> Result<String, Box<dyn Error>> {
    let filename = format!("{}_consolidated.typ", safe_filename(batch_name));
    let path = batch_export_path(batch_name, "consolidated", &filename)?;
    export_consolidated_typst_to(&path, batch_name, has_roster, assessment_headers, subject_headers, rows, subtitle)
}

pub fn export_consolidated_typst_to(
    path: &str,
    batch_name: &str,
    has_roster: bool,
    assessment_headers: &[String],
    subject_headers: &[ConsolidatedSubjectHeader],
    rows: &[ConsolidatedCsvRow],
    subtitle: &str,
) -> Result<String, Box<dyn Error>> {
    let mut headers = vec!["#".to_string()];
    let mut widths: Vec<&str> = vec!["auto"];
    let mut aligns = vec![TypstAlign::Right];
    if has_roster {
        headers.extend(["PRN".into(), "Name".into()]);
        widths.extend(["auto", "1fr"]);
        aligns.extend([TypstAlign::Left, TypstAlign::Left]);
    }
    headers.push("Roll".into());
    widths.push("auto");
    aligns.push(TypstAlign::Left);
    let has_section = rows.iter().any(|r| !r.section.is_empty());
    let has_group = rows.iter().any(|r| !r.group_number.is_empty());
    if has_section {
        headers.push("Section".into());
        widths.push("auto");
        aligns.push(TypstAlign::Left);
    }
    for h in assessment_headers {
        headers.push(h.clone());
        widths.push("auto");
        aligns.push(TypstAlign::Right);
    }
    let multi = subject_headers.len() > 1;
    for sh in subject_headers {
        let suffix = |name: &str, fallback: &str| {
            if multi {
                format!("{} {name}", sh.label)
            } else {
                fallback.to_string()
            }
        };
        headers.push(sh.total_hdr.clone());
        widths.push("auto");
        aligns.push(TypstAlign::Right);
        headers.push(suffix("Status", "Status"));
        widths.push("auto");
        aligns.push(TypstAlign::Center);
        headers.push(suffix("Grade", "Grade"));
        widths.push("auto");
        aligns.push(TypstAlign::Center);
    }
    if has_group {
        headers.extend(["Group".into(), "Project".into()]);
        widths.extend(["auto", "1fr"]);
        aligns.extend([TypstAlign::Left, TypstAlign::Left]);
    }

    let t_rows: Vec<Vec<TypstCell>> = rows
        .iter()
        .enumerate()
        .map(|(i, r)| {
            let mut cells = vec![TypstCell::styled((i + 1).to_string(), TypstTone::Muted)];
            if has_roster {
                cells.push(TypstCell::plain(if r.prn.is_empty() { "—" } else { &r.prn }));
                cells.push(TypstCell::plain(if r.name.is_empty() { "—" } else { &r.name }));
            }
            cells.push(TypstCell::styled(
                if r.roll_number.trim().is_empty() { "—" } else { &r.roll_number },
                TypstTone::Bold,
            ));
            if has_section {
                cells.push(TypstCell::styled(
                    if r.section.is_empty() { "—" } else { &r.section },
                    TypstTone::Muted,
                ));
            }
            for s in &r.scores {
                if s == "A" {
                    cells.push(TypstCell::styled("A", TypstTone::Absent));
                } else if s.is_empty() {
                    cells.push(TypstCell::styled("—", TypstTone::Muted));
                } else {
                    cells.push(TypstCell::plain(s));
                }
            }
            for (si, _sh) in subject_headers.iter().enumerate() {
                let sub = r.subjects.get(si);
                let status = sub.map(|s| s.status.as_str()).unwrap_or("");
                let st_tone = match status {
                    "Absent" => TypstTone::Absent,
                    "Below Pass" => TypstTone::Fail,
                    "Pass" => TypstTone::Pass,
                    "Pending" => TypstTone::Muted,
                    _ => TypstTone::Bold,
                };
                let total = sub.map(|s| s.total.as_str()).unwrap_or("");
                cells.push(TypstCell::styled(if total.is_empty() { "—" } else { total }, st_tone));
                cells.push(TypstCell::styled(if status.is_empty() { "—" } else { status }, st_tone));
                let grade = sub.map(|s| s.grade.as_str()).unwrap_or("");
                let grade_tone = match grade {
                    "" => TypstTone::Muted,
                    "F" => TypstTone::Fail,
                    _ => TypstTone::Pass,
                };
                cells.push(TypstCell::styled(
                    if grade.is_empty() { "—" } else { grade },
                    grade_tone,
                ));
            }
            if has_group {
                cells.push(TypstCell::styled(
                    if r.group_number.is_empty() { "—" } else { &r.group_number },
                    TypstTone::Muted,
                ));
                cells.push(TypstCell::plain(if r.project_title.is_empty() { "—".into() } else { r.project_title.clone() }));
            }
            cells
        })
        .collect();

    let header = TypstHeader {
        org: None,
        title: batch_name,
        exam: Some("Consolidated Marks"),
        subtitle,
        details: &[],
    };
    write_typst_table(path, &header, &headers, &widths, &aligns, &t_rows, None)
}

pub fn export_co_attainment_typst(
    batch_name: &str,
    id: i64,
    combined: bool,
    target_pct: f64,
    rows: &[CoCsvRow],
    subtitle: &str,
) -> Result<String, Box<dyn Error>> {
    let filename = if combined {
        "combined_co_attainment.typ".to_string()
    } else {
        format!("assessment_{id}_co_attainment.typ")
    };
    let path = batch_export_path(batch_name, "co_attainment", &filename)?;
    export_co_attainment_typst_to(&path, batch_name, combined, target_pct, rows, subtitle)
}

pub fn export_co_attainment_typst_to(
    path: &str,
    batch_name: &str,
    combined: bool,
    target_pct: f64,
    rows: &[CoCsvRow],
    subtitle: &str,
) -> Result<String, Box<dyn Error>> {
    let target_hdr = format!("Attained (≥{}%)", fmt(target_pct));
    let headers = vec![
        "CO".into(),
        "Questions".into(),
        "Max".into(),
        "Present".into(),
        "Absent".into(),
        "Class Avg".into(),
        target_hdr,
        "Attain %".into(),
        "Level".into(),
    ];
    let widths = ["auto", "1fr", "auto", "auto", "auto", "auto", "auto", "auto", "auto"];
    let aligns = [
        TypstAlign::Left,
        TypstAlign::Left,
        TypstAlign::Right,
        TypstAlign::Right,
        TypstAlign::Right,
        TypstAlign::Right,
        TypstAlign::Right,
        TypstAlign::Right,
        TypstAlign::Center,
    ];
    let t_rows: Vec<Vec<TypstCell>> = rows
        .iter()
        .map(|r| {
            let avg_s = match (r.avg_marks, r.avg_pct) {
                (Some(a), Some(p)) => format!("{a:.1} ({p:.1}%)"),
                (Some(a), None) => format!("{a:.1}"),
                _ => "—".into(),
            };
            let att_tone = match r.attainment_pct {
                Some(p) if p + 1e-9 >= target_pct => TypstTone::Pass,
                Some(_) => TypstTone::Fail,
                None => TypstTone::Muted,
            };
            let lvl_tone = match r.level {
                Some(3) | Some(2) => TypstTone::Pass,
                Some(1) => TypstTone::Absent,
                Some(_) => TypstTone::Fail,
                None => TypstTone::Muted,
            };
            vec![
                TypstCell::styled(&r.co, TypstTone::Bold),
                TypstCell::plain(&r.questions),
                TypstCell::plain(r.max_marks.map(fmt).unwrap_or_else(|| "Missing".into())),
                TypstCell::plain(r.present.to_string()),
                TypstCell::plain(r.absent.to_string()),
                TypstCell::plain(avg_s),
                TypstCell::plain(format!("{}/{}", r.attained_count, r.present)),
                TypstCell::styled(
                    r.attainment_pct.map(|v| format!("{v:.1}%")).unwrap_or_else(|| "—".into()),
                    att_tone,
                ),
                TypstCell::styled(
                    r.level.map(|l| format!("Level {l}")).unwrap_or_else(|| "—".into()),
                    lvl_tone,
                ),
            ]
        })
        .collect();
    let header = TypstHeader {
        org: None,
        title: batch_name,
        exam: Some(if combined { "Combined CO Attainment" } else { "CO Attainment" }),
        subtitle,
        details: &[],
    };
    write_typst_table(
        path,
        &header,
        &headers,
        &widths,
        &aligns,
        &t_rows,
        Some("Levels: L3 ≥ 70%, L2 ≥ 60%, L1 ≥ 50%, L0 < 50% (Absent students excluded)"),
    )
}

pub fn export_query_typst(records: &[&QueryRecord]) -> Result<String, Box<dyn Error>> {
    let path = ensure_export_path(&["queries"], "marks_query.typ")?;
    export_query_typst_to(records, &path)
}

pub fn export_query_typst_to(records: &[&QueryRecord], path: &str) -> Result<String, Box<dyn Error>> {
    let max_q = records.iter().map(|r| r.marks.len()).max().unwrap_or(0);
    let mut headers = vec!["Batch".into(), "PRN".into(), "Name".into(), "Roll".into()];
    let mut widths: Vec<&str> = vec!["auto", "auto", "1fr", "auto"];
    let mut aligns = vec![TypstAlign::Left, TypstAlign::Left, TypstAlign::Left, TypstAlign::Left];
    for q in 1..=max_q {
        headers.push(format!("Q{q}"));
        widths.push("auto");
        aligns.push(TypstAlign::Right);
    }
    headers.extend(["Total".into(), "Status".into()]);
    widths.extend(["auto", "auto"]);
    aligns.extend([TypstAlign::Right, TypstAlign::Center]);

    let t_rows: Vec<Vec<TypstCell>> = records
        .iter()
        .map(|r| {
            let batch_lbl = if r.exam_name.is_empty() || r.exam_name == DEFAULT_EXAM_NAME {
                r.batch_name.clone()
            } else {
                format!("{} · {}", r.batch_name, r.exam_name)
            };
            let mut cells = vec![
                TypstCell::plain(batch_lbl),
                TypstCell::plain(if r.prn.is_empty() { "—" } else { &r.prn }),
                TypstCell::plain(if r.name.is_empty() { "—" } else { &r.name }),
                TypstCell::styled(if r.roll_number.is_empty() { "—" } else { &r.roll_number }, TypstTone::Bold),
            ];
            if r.absent {
                for _ in 0..max_q {
                    cells.push(TypstCell::styled("A", TypstTone::Absent));
                }
                cells.push(TypstCell::styled("A", TypstTone::Absent));
                cells.push(TypstCell::styled("Absent", TypstTone::Absent));
            } else {
                for q in 0..max_q {
                    match r.marks.get(q).copied().flatten() {
                        Some(v) => cells.push(TypstCell::plain(fmt(v))),
                        None => cells.push(TypstCell::styled("—", TypstTone::Muted)),
                    }
                }
                let status = if r.is_below_pass() {
                    "Below Pass"
                } else if r.is_passed() {
                    "Pass"
                } else if r.has_marks {
                    "Entered"
                } else {
                    "Pending"
                };
                let tone = match status {
                    "Below Pass" => TypstTone::Fail,
                    "Pass" => TypstTone::Pass,
                    "Entered" => TypstTone::Bold,
                    _ => TypstTone::Muted,
                };
                cells.push(TypstCell::styled(
                    if r.has_marks { fmt(r.total) } else { "—".into() },
                    tone,
                ));
                cells.push(TypstCell::styled(status, tone));
            }
            cells
        })
        .collect();

    let subtitle = format!("Matched records: {}", records.len());
    let header = TypstHeader {
        org: None,
        title: "Marks Query Report",
        exam: None,
        subtitle: &subtitle,
        details: &[],
    };
    write_typst_table(path, &header, &headers, &widths, &aligns, &t_rows, None)
}

pub fn export_student_typst(rec: &QueryRecord) -> Result<String, Box<dyn Error>> {
    let roll_part = if rec.roll_number.trim().is_empty() {
        format!("row_{}", rec.row_idx + 1)
    } else {
        safe_filename(rec.roll_number.trim())
    };
    let filename = format!("{roll_part}_marksheet.typ");
    let path = batch_export_path(&rec.batch_name, "students", &filename)?;
    export_student_typst_to(rec, &path)
}

pub fn export_student_typst_to(rec: &QueryRecord, path: &str) -> Result<String, Box<dyn Error>> {
    let mut doc = typst_page_setup(false);
    doc.push_str(&marksheet_section(rec));
    std::fs::write(path, doc)?;
    Ok(compile_typst_if_available(path))
}

/// Exports every student's marksheet of one assessment into a single Typst
/// document (one marksheet per page), instead of exporting them one at a time.
pub fn export_all_students_typst(conn: &Connection, assessment_id: i64) -> Result<String, Box<dyn Error>> {
    let (info, _) = load(conn, assessment_id)?.ok_or("batch not found")?;
    let filename = format!("{}_all_marksheets.typ", assessment_export_stem(&info, assessment_id));
    let path = batch_export_path(&info.name, "students", &filename)?;
    export_all_students_typst_to(conn, assessment_id, &path)
}

pub fn export_all_students_typst_to(
    conn: &Connection,
    assessment_id: i64,
    path: &str,
) -> Result<String, Box<dyn Error>> {
    let records = records_for_assessment(conn, assessment_id)?;
    if records.is_empty() {
        return Err("no students with marks in this assessment yet".into());
    }
    let mut doc = typst_page_setup(false);
    for (i, rec) in records.iter().enumerate() {
        if i > 0 {
            doc.push_str("#pagebreak()\n");
        }
        doc.push_str(&marksheet_section(rec));
    }
    std::fs::write(path, doc)?;
    Ok(compile_typst_if_available(path))
}

/// Header + question table of one student's marksheet.
fn marksheet_section(rec: &QueryRecord) -> String {
    use std::fmt::Write as _;
    let has_co = rec.co_map.iter().any(|c| c.is_some());
    let has_max = rec.max_marks.iter().any(|m| m.is_some());
    let mut headers = vec!["Question".to_string()];
    let mut widths: Vec<&str> = vec!["1fr"];
    let mut aligns = vec![TypstAlign::Left];
    if has_co {
        headers.push("CO".into());
        widths.push("auto");
        aligns.push(TypstAlign::Center);
    }
    headers.push("Marks".into());
    widths.push("auto");
    aligns.push(TypstAlign::Right);
    if has_max {
        headers.push("Max".into());
        widths.push("auto");
        aligns.push(TypstAlign::Right);
    }

    let mut t_rows = Vec::with_capacity(rec.marks.len() + 1);
    for (qi, m_opt) in rec.marks.iter().enumerate() {
        let mut cells = vec![TypstCell::styled(format!("Q{}", qi + 1), TypstTone::Bold)];
        if has_co {
            let co = rec.co_map.get(qi).and_then(|c| c.as_deref()).unwrap_or("—");
            cells.push(TypstCell::plain(co));
        }
        let max_opt = rec.max_marks.get(qi).copied().flatten();
        if rec.absent {
            cells.push(TypstCell::styled("A", TypstTone::Absent));
        } else if let Some(v) = m_opt {
            let over = max_opt.is_some_and(|mx| *v > mx);
            cells.push(TypstCell::styled(fmt(*v), if over { TypstTone::Fail } else { TypstTone::Normal }));
        } else {
            cells.push(TypstCell::styled("—", TypstTone::Muted));
        }
        if has_max {
            cells.push(TypstCell::styled(
                max_opt.map(fmt).unwrap_or_else(|| "—".into()),
                TypstTone::Muted,
            ));
        }
        t_rows.push(cells);
    }

    let total_max: Option<f64> = if !rec.max_marks.is_empty() {
        rec.max_marks.iter().copied().collect::<Option<Vec<_>>>().map(|v| v.into_iter().sum())
    } else {
        None
    };
    let mut tot_row = vec![TypstCell::styled("Total", TypstTone::Bold)];
    if has_co {
        tot_row.push(TypstCell::plain(""));
    }
    let (tot_str, tot_tone) = if rec.absent {
        ("Absent".into(), TypstTone::Absent)
    } else if !rec.has_marks {
        ("—".into(), TypstTone::Muted)
    } else if rec.is_below_pass() {
        (fmt(rec.total), TypstTone::Fail)
    } else if rec.is_passed() {
        (fmt(rec.total), TypstTone::Pass)
    } else {
        (fmt(rec.total), TypstTone::Bold)
    };
    tot_row.push(TypstCell::styled(tot_str, tot_tone));
    if has_max {
        tot_row.push(TypstCell::styled(
            total_max.map(fmt).unwrap_or_else(|| "—".into()),
            TypstTone::Bold,
        ));
    }
    t_rows.push(tot_row);

    let mut parts = Vec::new();
    if !rec.name.is_empty() {
        parts.push(format!("Name: {}", rec.name));
    }
    if !rec.prn.is_empty() {
        parts.push(format!("PRN: {}", rec.prn));
    }
    if !rec.roll_number.trim().is_empty() {
        parts.push(format!("Roll: {}", rec.roll_number.trim()));
    }
    if !rec.subject.is_empty() || !rec.subject_code.is_empty() {
        parts.push(format!("Subject: {}", subject_label(&rec.subject, &rec.subject_code)));
    }
    if rec.exam_type == ExamType::Practical {
        parts.push("Type: Practical".into());
    }
    if !rec.section.is_empty() {
        parts.push(format!("Section: {}", rec.section));
    }
    if !rec.group_number.is_empty() {
        parts.push(format!("Group: {}", rec.group_number));
    }
    if !rec.project_title.is_empty() {
        parts.push(format!("Project: {}", rec.project_title));
    }
    let subtitle = parts.join(" · ");
    let details = [("Batch".to_string(), rec.batch_name.clone())];
    let header = TypstHeader {
        org: None,
        title: "Student Marksheet",
        exam: Some(rec.exam_name.as_str()),
        subtitle: &subtitle,
        details: &details,
    };
    let mut doc = typst_header_block(&header);
    let _ = writeln!(doc, "#v(10pt)");
    doc.push_str(&typst_table_expr(&headers, &widths, &aligns, &t_rows));
    doc
}

