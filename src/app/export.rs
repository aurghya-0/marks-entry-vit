use crate::db::{self, QueryRecord};
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use super::*;
impl App {
    pub(super) fn export_consolidated_for(&mut self, cs: &ConsolidatedState, format: ExportFormat) {
        let payload = cs.export_payload();
        let res = match format {
            ExportFormat::Csv => db::export_consolidated_csv(
                &cs.group.name,
                cs.group.id,
                cs.has_roster,
                &payload.headers,
                &payload.subject_headers,
                &payload.rows,
            ),
            ExportFormat::Typst => db::export_consolidated_typst(
                &cs.group.name,
                cs.group.id,
                cs.has_roster,
                &payload.headers,
                &payload.subject_headers,
                &payload.rows,
                &payload.subtitle,
            ),
            ExportFormat::Json => db::export_consolidated_json(
                &cs.group.name,
                cs.group.id,
                cs.has_roster,
                &payload.headers,
                &payload.subject_headers,
                &payload.rows,
            ),
            ExportFormat::Xlsx => db::export_consolidated_xlsx(
                &cs.group.name,
                cs.group.id,
                cs.has_roster,
                &payload.headers,
                &payload.subject_headers,
                &payload.rows,
            ),
        };
        match res {
            Ok(p) => self.set_status(format!("Exported {p}"), true),
            Err(e) => self.err(format!("Export failed: {e}")),
        }
    }

    pub(super) fn export_consolidated_group(&mut self, group_id: i64, format: ExportFormat) {
        match ConsolidatedState::build(&self.conn, group_id) {
            Ok(Some(cs)) => self.export_consolidated_for(&cs, format),
            Ok(None) => self.err("That batch no longer exists.".into()),
            Err(e) => self.err(format!("Export failed: {e}")),
        }
    }

    pub(super) fn key_export_menu(&mut self, key: KeyEvent, title: String, items: Vec<ExportItem>, mut sel: usize) {
        if items.is_empty() {
            return;
        }
        let n = items.len();
        sel = sel.min(n - 1);
        match key.code {
            KeyCode::Esc | KeyCode::Char('q' | 'Q') => {}
            KeyCode::Up | KeyCode::Char('k') => {
                sel = (sel + n - 1) % n;
                self.modal = Some(Modal::ExportMenu { title, items, sel });
            }
            KeyCode::Down | KeyCode::Char('j') => {
                sel = (sel + 1) % n;
                self.modal = Some(Modal::ExportMenu { title, items, sel });
            }
            KeyCode::Home => {
                self.modal = Some(Modal::ExportMenu { title, items, sel: 0 });
            }
            KeyCode::End => {
                self.modal = Some(Modal::ExportMenu { title, items, sel: n - 1 });
            }
            KeyCode::Enter => {
                let action = items[sel].action.clone();
                self.run_export_action(action);
            }
            KeyCode::Char(c) if ('1'..='9').contains(&c) => {
                let idx = (c as usize) - ('1' as usize);
                if idx < n {
                    let action = items[idx].action.clone();
                    self.run_export_action(action);
                } else {
                    self.modal = Some(Modal::ExportMenu { title, items, sel });
                }
            }
            _ => self.modal = Some(Modal::ExportMenu { title, items, sel }),
        }
    }

    pub(super) fn run_export_action(&mut self, action: ExportAction) {
        if let Some(fmt) = export_action_format(&action) {
            self.last_export_format = fmt;
            let _ = db::set_setting(&self.conn, "export_format", fmt.name());
        }
        match action {
            ExportAction::GroupMarks { group_id, format } => self.export_group(group_id, format),
            ExportAction::Assessment { id, order, format } => {
                self.export_assessment(id, order.as_deref(), format)
            }
            ExportAction::Consolidated { group_id, format } => {
                self.export_consolidated_group(group_id, format);
            }
            ExportAction::CombinedCo { group_id, format } => {
                match compute_batch_co_report(&self.conn, group_id) {
                    Ok(Some((group, _, report))) => {
                        self.write_co_export(&group.name, group.id, group.co_target, &report, true, format);
                    }
                    Ok(None) => self.err("That batch no longer exists.".into()),
                    Err(e) => self.err(format!("CO export failed: {e}")),
                }
            }
            ExportAction::CurrentCo { format } => self.export_attainment(format),
            ExportAction::Query { format } => {
                let recs: Vec<&QueryRecord> = self
                    .query
                    .filtered
                    .iter()
                    .map(|&i| &self.query.records[i])
                    .collect();
                let res = match format {
                    ExportFormat::Csv => db::export_query_csv(&recs),
                    ExportFormat::Typst => db::export_query_typst(&recs),
                    ExportFormat::Json => db::export_query_json(&recs),
                    ExportFormat::Xlsx => db::export_query_xlsx(&recs),
                };
                let (msg, ok) = match res {
                    Ok(path) => (format!("Exported {} matches to {path}", recs.len()), true),
                    Err(e) => (format!("Export failed: {e}"), false),
                };
                self.set_status(msg, ok);
            }
            ExportAction::StudentTypst => {
                if let Some(rec) = self.student_view.current() {
                    let (msg, ok) = match db::export_student_typst(rec) {
                        Ok(path) => (format!("Exported {path}"), true),
                        Err(e) => (format!("Export failed: {e}"), false),
                    };
                    self.set_status(msg, ok);
                }
            }
            ExportAction::AllMarksheets { id } => {
                let (msg, ok) = match db::export_all_students_typst(&self.conn, id) {
                    Ok(path) => (format!("Exported all student marksheets to {path}"), true),
                    Err(e) => (format!("Export failed: {e}"), false),
                };
                self.set_status(msg, ok);
            }
            ExportAction::SectionResults { group_id, format } => {
                self.export_section_results(group_id, format);
            }
            ExportAction::Ff876Form(gid) => self.open_ack_form_modal(gid),
        }
    }

    pub(super) fn export_section_results(&mut self, group_id: i64, format: ExportFormat) {
        let Ok(Some((group, _))) = db::load_group(&self.conn, group_id) else {
            return self.err("That batch no longer exists.".into());
        };
        let rows = match compute_section_results(&self.conn, group_id) {
            Ok(rows) => rows,
            Err(e) => return self.err(format!("Could not compute section results: {e}")),
        };
        if rows.is_empty() {
            self.set_status("No students or sections to summarize yet.", false);
            return;
        }
        let table = section_results_table(&rows);
        let res = match format {
            ExportFormat::Csv => db::batch_export_file(&group.name, "results", "section_results.csv")
                .and_then(|path| db::write_table_csv(&path, &table)),
            ExportFormat::Json => db::batch_export_file(&group.name, "results", "section_results.json")
                .and_then(|path| db::write_table_json(&path, &table.headers, &table.rows)),
            ExportFormat::Xlsx => db::batch_export_file(&group.name, "results", "section_results.xlsx")
                .and_then(|path| db::write_table_xlsx(&path, "Section Results", &table.headers, &table.rows)),
            ExportFormat::Typst => db::batch_export_file(&group.name, "results", "section_results.typ")
                .and_then(|path| {
                    db::export_table_typst(
                        &path,
                        &group.name,
                        "Section & Project Group Results",
                        "",
                        &table,
                    )
                }),
        };
        match res {
            Ok(p) => self.set_status(format!("Exported {p}"), true),
            Err(e) => self.err(format!("Export failed: {e}")),
        }
    }

    pub(super) fn open_ack_form_modal(&mut self, group_id: i64) {
        let batch_name = db::load_group(&self.conn, group_id)
            .ok()
            .flatten()
            .map(|(g, _)| g.name)
            .unwrap_or_default();
        let meta = db::load_ack_meta(&self.conn, group_id).unwrap_or_default();
        let year_div_branch = if meta.year_div_branch.trim().is_empty() {
            batch_name.clone()
        } else {
            meta.year_div_branch
        };
        let fields = [
            meta.department,
            meta.course_name,
            meta.course_code,
            year_div_branch,
            meta.faculty_name,
            meta.viewing_slot,
        ];
        self.modal = Some(Modal::AckForm {
            group_id,
            batch_name,
            fields,
            focus: 0,
            error: None,
        });
    }

    pub(super) fn key_ack_form_modal(
        &mut self,
        key: KeyEvent,
        group_id: i64,
        batch_name: String,
        mut fields: [String; 6],
        mut focus: usize,
        _err: Option<String>,
    ) {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        match key.code {
            KeyCode::Esc => {}
            KeyCode::Tab | KeyCode::Down => {
                focus = (focus + 1) % 6;
                self.modal = Some(Modal::AckForm { group_id, batch_name, fields, focus, error: None });
            }
            KeyCode::BackTab | KeyCode::Up => {
                focus = (focus + 5) % 6;
                self.modal = Some(Modal::AckForm { group_id, batch_name, fields, focus, error: None });
            }
            KeyCode::Backspace => {
                fields[focus].pop();
                self.modal = Some(Modal::AckForm { group_id, batch_name, fields, focus, error: None });
            }
            KeyCode::Delete => {
                fields[focus].clear();
                self.modal = Some(Modal::AckForm { group_id, batch_name, fields, focus, error: None });
            }
            KeyCode::Char(c) if !ctrl && !c.is_control() => {
                if fields[focus].chars().count() < 80 {
                    fields[focus].push(c);
                }
                self.modal = Some(Modal::AckForm { group_id, batch_name, fields, focus, error: None });
            }
            KeyCode::Enter => {
                if focus < 5 {
                    focus += 1;
                    self.modal = Some(Modal::AckForm { group_id, batch_name, fields, focus, error: None });
                    return;
                }
                let saved = db::load_ack_meta(&self.conn, group_id).unwrap_or_default();
                let meta = db::AckFormMeta {
                    department: fields[0].trim().to_string(),
                    course_name: fields[1].trim().to_string(),
                    course_code: fields[2].trim().to_string(),
                    year_div_branch: fields[3].trim().to_string(),
                    faculty_name: fields[4].trim().to_string(),
                    viewing_slot: fields[5].trim().to_string(),
                    show_roll: saved.show_roll,
                    show_prn: saved.show_prn,
                };
                if let Err(e) = db::save_ack_meta(&self.conn, group_id, &meta) {
                    return self.err(format!("Could not save FF:876 details: {e}"));
                }
                let sel = match (meta.show_roll, meta.show_prn) {
                    (true, true) => 0,
                    (true, false) => 1,
                    (false, true) => 2,
                    (false, false) => 3,
                };
                self.modal = Some(Modal::AckIdChoice { group_id, batch_name, meta, sel });
            }
            _ => self.modal = Some(Modal::AckForm { group_id, batch_name, fields, focus, error: None }),
        }
    }

    pub(super) fn key_ack_id_choice(
        &mut self,
        key: KeyEvent,
        group_id: i64,
        batch_name: String,
        mut meta: db::AckFormMeta,
        mut sel: usize,
    ) {
        const N: usize = 4;
        sel = sel.min(N - 1);
        match key.code {
            KeyCode::Esc | KeyCode::Char('q' | 'Q') => {}
            KeyCode::Up | KeyCode::Char('k') => {
                sel = (sel + N - 1) % N;
                self.modal = Some(Modal::AckIdChoice { group_id, batch_name, meta, sel });
            }
            KeyCode::Down | KeyCode::Char('j') => {
                sel = (sel + 1) % N;
                self.modal = Some(Modal::AckIdChoice { group_id, batch_name, meta, sel });
            }
            KeyCode::Home => {
                self.modal = Some(Modal::AckIdChoice { group_id, batch_name, meta, sel: 0 });
            }
            KeyCode::End => {
                self.modal = Some(Modal::AckIdChoice { group_id, batch_name, meta, sel: N - 1 });
            }
            KeyCode::Char(' ') => {
                let options = db::Ff876IdentifierOptions::from(&meta);
                self.modal = Some(Modal::Ff876Identifiers {
                    group_id,
                    batch_name,
                    meta,
                    options,
                    focus: 0,
                });
            }
            KeyCode::Enter => {
                let (show_roll, show_prn) = match sel {
                    0 => (true, true),
                    1 => (true, false),
                    2 => (false, true),
                    _ => (false, false),
                };
                meta.show_roll = show_roll;
                meta.show_prn = show_prn;
                if let Err(e) = db::save_ack_meta(&self.conn, group_id, &meta) {
                    return self.err(format!("Could not save FF:876 details: {e}"));
                }
                self.open_ff876_preview(group_id, batch_name, meta);
            }
            _ => self.modal = Some(Modal::AckIdChoice { group_id, batch_name, meta, sel }),
        }
    }

    pub(super) fn key_ff876_identifiers_modal(
        &mut self,
        key: KeyEvent,
        group_id: i64,
        batch_name: String,
        mut meta: db::AckFormMeta,
        mut options: db::Ff876IdentifierOptions,
        mut focus: usize,
    ) {
        match key.code {
            KeyCode::Esc => {}
            KeyCode::Tab | KeyCode::Down | KeyCode::Right
            | KeyCode::BackTab | KeyCode::Up | KeyCode::Left => {
                focus = (focus + 1) % 2;
                self.modal = Some(Modal::Ff876Identifiers {
                    group_id, batch_name, meta, options, focus,
                });
            }
            KeyCode::Char(' ') => {
                if focus == 0 {
                    options.include_roll = !options.include_roll;
                } else {
                    options.include_prn = !options.include_prn;
                }
                self.modal = Some(Modal::Ff876Identifiers {
                    group_id, batch_name, meta, options, focus,
                });
            }
            KeyCode::Char('r') | KeyCode::Char('R') => {
                options.include_roll = !options.include_roll;
                self.modal = Some(Modal::Ff876Identifiers {
                    group_id, batch_name, meta, options, focus,
                });
            }
            KeyCode::Char('p') | KeyCode::Char('P') => {
                options.include_prn = !options.include_prn;
                self.modal = Some(Modal::Ff876Identifiers {
                    group_id, batch_name, meta, options, focus,
                });
            }
            KeyCode::Enter => {
                meta.show_roll = options.include_roll;
                meta.show_prn = options.include_prn;
                if let Err(e) = db::save_ack_meta(&self.conn, group_id, &meta) {
                    return self.err(format!("Could not save FF:876 details: {e}"));
                }
                self.open_ff876_preview(group_id, batch_name, meta);
            }
            _ => {
                self.modal = Some(Modal::Ff876Identifiers {
                    group_id, batch_name, meta, options, focus,
                });
            }
        }
    }

    /// Shows the FF:876 header metadata and identifier choice before writing the form.
    pub(super) fn open_ff876_preview(
        &mut self,
        group_id: i64,
        batch_name: String,
        meta: db::AckFormMeta,
    ) {
        self.modal = Some(Modal::Ff876Preview { group_id, batch_name, meta });
    }

    pub(super) fn key_ff876_preview(
        &mut self,
        key: KeyEvent,
        group_id: i64,
        batch_name: String,
        mut meta: db::AckFormMeta,
    ) {
        match key.code {
            KeyCode::Esc => {}
            KeyCode::Char('e' | 'E') => {
                let fields = [
                    meta.department.clone(),
                    meta.course_name.clone(),
                    meta.course_code.clone(),
                    meta.year_div_branch.clone(),
                    meta.faculty_name.clone(),
                    meta.viewing_slot.clone(),
                ];
                self.modal = Some(Modal::AckForm { group_id, batch_name, fields, focus: 0, error: None });
            }
            KeyCode::Char('r' | 'R') => {
                meta.show_roll = !meta.show_roll;
                self.modal = Some(Modal::Ff876Preview { group_id, batch_name, meta });
            }
            KeyCode::Char('p' | 'P') => {
                meta.show_prn = !meta.show_prn;
                self.modal = Some(Modal::Ff876Preview { group_id, batch_name, meta });
            }
            KeyCode::Enter => {
                if let Err(e) = db::save_ack_meta(&self.conn, group_id, &meta) {
                    return self.err(format!("Could not save FF:876 details: {e}"));
                }
                let options = db::Ff876IdentifierOptions::from(&meta);
                match db::export_ff876_typst_with_options(&self.conn, group_id, &batch_name, &meta, options) {
                    Ok(out) => self.set_status(format!("Exported FF:876 form to {out}"), true),
                    Err(e) => self.err(format!("FF:876 export failed: {e}")),
                }
            }
            _ => self.modal = Some(Modal::Ff876Preview { group_id, batch_name, meta }),
        }
    }

    pub(super) fn export_group(&mut self, gid: i64, format: ExportFormat) {
        if let Ok(Some((_, assessments))) = db::load_group(&self.conn, gid) {
            if assessments.len() == 1 {
                self.export_assessment(assessments[0].id, None, format);
            } else {
                self.export_consolidated_group(gid, format);
            }
        }
    }

    pub(super) fn export_assessment(&mut self, id: i64, order: Option<&[usize]>, format: ExportFormat) {
        let res = match format {
            ExportFormat::Csv => db::export_csv_ordered(&self.conn, id, order),
            ExportFormat::Typst => db::export_typst_ordered(&self.conn, id, order),
            ExportFormat::Json => db::export_assessment_json(&self.conn, id, order),
            ExportFormat::Xlsx => db::export_assessment_xlsx(&self.conn, id, order),
        };
        let (msg, ok) = match res {
            Ok(path) => (format!("Exported {path}"), true),
            Err(e) => (format!("Export failed: {e}"), false),
        };
        self.set_status(msg, ok);
    }

    pub(super) fn export_attainment(&mut self, format: ExportFormat) {
        let (batch_name, id, target_pct, rep, combined) = match &self.attain_mode {
            AttainMode::Combined { group, report, .. } => {
                (group.name.clone(), group.id, group.co_target, report.clone(), true)
            }
            AttainMode::Assessment => {
                let Some(g) = self.grid.as_ref() else { return };
                let Some(id) = g.id else { return };
                (g.name.clone(), id, g.co_target, g.co_report(), false)
            }
        };
        self.write_co_export(&batch_name, id, target_pct, &rep, combined, format);
    }

    pub(super) fn write_co_export(
        &mut self,
        batch_name: &str,
        id: i64,
        target_pct: f64,
        rep: &CoReport,
        combined: bool,
        format: ExportFormat,
    ) {
        if rep.stats.is_empty() {
            self.set_status("No COs mapped yet. Attach COs on assessments first.", false);
            return;
        }
        let csv_rows: Vec<db::CoCsvRow> = rep
            .stats
            .iter()
            .map(|s| db::CoCsvRow {
                co: s.co.clone(),
                questions: s.question_labels.join(", "),
                max_marks: s.max_marks,
                present: s.present,
                absent: s.absent,
                avg_marks: s.avg_marks,
                avg_pct: s.avg_pct,
                attained_count: s.attained_count,
                attainment_pct: s.attainment_pct,
                level: s.level,
            })
            .collect();
        let res = match format {
            ExportFormat::Typst => {
                let ov_pct = rep
                    .overall_attainment_pct
                    .map(|v| format!("{v:.1}%"))
                    .unwrap_or_else(|| "—".into());
                let ov_lvl = rep
                    .mean_level
                    .map(|v| format!("{v:.2} / 3"))
                    .unwrap_or_else(|| "—".into());
                let sub = format!(
                    "Target: ≥ {}% · Present: {} · Absent (excl.): {} · Avg Attainment: {} · Mean Level: {}",
                    db::fmt(target_pct),
                    rep.present,
                    rep.absent,
                    ov_pct,
                    ov_lvl
                );
                db::export_co_attainment_typst(batch_name, id, combined, target_pct, &csv_rows, &sub)
            }
            ExportFormat::Json => {
                db::export_co_attainment_json(batch_name, id, combined, target_pct, &csv_rows)
            }
            ExportFormat::Xlsx => {
                db::export_co_attainment_xlsx(batch_name, id, combined, target_pct, &csv_rows)
            }
            ExportFormat::Csv if combined => {
                db::export_combined_co_attainment_csv(batch_name, id, target_pct, &csv_rows)
            }
            ExportFormat::Csv => db::export_co_attainment_csv(batch_name, id, target_pct, &csv_rows),
        };
        match res {
            Ok(p) => self.set_status(format!("Saved {p}"), true),
            Err(e) => self.err(format!("CO export failed: {e}")),
        }
    }
}
