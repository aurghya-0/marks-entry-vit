use crate::db::{self, QueryRecord};
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use super::*;
impl App {
    pub(super) fn export_consolidated_for(&mut self, cs: &ConsolidatedState, typst: bool) {
        let headers: Vec<String> = cs
            .assessments
            .iter()
            .map(|a| {
                let mut label = String::new();
                let subject = a.subject_label();
                if !subject.is_empty() {
                    label.push_str(&subject);
                    label.push_str(" · ");
                }
                label.push_str(&a.exam_name);
                label.push_str(&format!(" [{}]", a.exam_type.short()));
                match a.effective_max() {
                    Some(m) => format!("{label} (/{})", db::fmt(m)),
                    None => label,
                }
            })
            .collect();
        let rows: Vec<db::ConsolidatedCsvRow> = cs
            .order
            .iter()
            .map(|&ri| {
                let r = &cs.rows[ri];
                let show_split = cs.has_practical();
                let scores = r
                    .cells
                    .iter()
                    .map(|c| {
                        if c.absent {
                            "A".into()
                        } else if c.pending {
                            String::new()
                        } else {
                            db::fmt((c.scaled * 100.0).round() / 100.0)
                        }
                    })
                    .collect();
                let grand_total = if r.all_absent {
                    "A".into()
                } else if r.has_any {
                    db::fmt((r.grand_total * 100.0).round() / 100.0)
                } else {
                    String::new()
                };
                let status = if r.all_absent {
                    "Absent"
                } else if cs.is_below_pass(ri) {
                    "Below Pass"
                } else if cs.group.pass_marks.is_some() && r.has_any {
                    "Pass"
                } else if r.has_any {
                    "Marked"
                } else {
                    "Pending"
                };
                db::ConsolidatedCsvRow {
                    prn: r.prn.clone(),
                    name: r.name.clone(),
                    roll_number: r.roll_number.clone(),
                    scores,
                    grand_total,
                    status: status.into(),
                    section: r.section.clone(),
                    group_number: r.group_number.clone(),
                    project_title: r.project_title.clone(),
                    theory_total: if !show_split {
                        String::new()
                    } else if r.all_absent {
                        "A".into()
                    } else if r.theory_any {
                        db::fmt((r.theory_total * 100.0).round() / 100.0)
                    } else {
                        String::new()
                    },
                    practical_total: if !show_split {
                        String::new()
                    } else if r.all_absent {
                        "A".into()
                    } else if r.practical_any {
                        db::fmt((r.practical_total * 100.0).round() / 100.0)
                    } else {
                        String::new()
                    },
                }
            })
            .collect();
        let res = if typst {
            let grand_hdr = match cs.grand_max() {
                Some(gm) => format!("Grand (/{})", db::fmt(gm)),
                None => "Grand Total".into(),
            };
            let pass_part = cs
                .group
                .pass_marks
                .map(|p| format!(" · Pass ≥ {}", db::fmt(p)))
                .unwrap_or_default();
            let sub = format!(
                "Students: {} · Assessments: {}{pass_part}",
                cs.rows.len(),
                cs.assessments.len()
            );
            db::export_consolidated_typst(
                &cs.group.name,
                cs.group.id,
                cs.has_roster,
                &headers,
                &grand_hdr,
                &rows,
                &sub,
            )
        } else {
            db::export_consolidated_csv(&cs.group.name, cs.group.id, cs.has_roster, &headers, &rows)
        };
        match res {
            Ok(p) => self.status = Some((format!("Exported {p}"), true)),
            Err(e) => self.err(format!("Export failed: {e}")),
        }
    }

    pub(super) fn export_consolidated_group(&mut self, group_id: i64, typst: bool) {
        match ConsolidatedState::build(&self.conn, group_id) {
            Ok(Some(cs)) => self.export_consolidated_for(&cs, typst),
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
        match action {
            ExportAction::GroupMarks { group_id, typst } => self.export_group(group_id, typst),
            ExportAction::Assessment { id, order, typst } => {
                if typst {
                    self.export_typst(id, order.as_deref());
                } else {
                    self.export(id, order.as_deref());
                }
            }
            ExportAction::Consolidated { group_id, typst } => {
                self.export_consolidated_group(group_id, typst);
            }
            ExportAction::CombinedCo { group_id, typst } => {
                match compute_batch_co_report(&self.conn, group_id) {
                    Ok(Some((group, _, report))) => {
                        self.write_co_export(&group.name, group.id, group.co_target, &report, true, typst);
                    }
                    Ok(None) => self.err("That batch no longer exists.".into()),
                    Err(e) => self.err(format!("CO export failed: {e}")),
                }
            }
            ExportAction::CurrentCo { typst } => self.export_attainment(typst),
            ExportAction::Query { typst } => {
                let recs: Vec<&QueryRecord> = self
                    .query
                    .filtered
                    .iter()
                    .map(|&i| &self.query.records[i])
                    .collect();
                let res = if typst {
                    db::export_query_typst(&recs)
                } else {
                    db::export_query_csv(&recs)
                };
                self.status = Some(match res {
                    Ok(path) => (format!("Exported {} matches to {path}", recs.len()), true),
                    Err(e) => (format!("Export failed: {e}"), false),
                });
            }
            ExportAction::StudentTypst => {
                if let Some(rec) = self.student_view.current() {
                    self.status = Some(match db::export_student_typst(rec) {
                        Ok(path) => (format!("Exported {path}"), true),
                        Err(e) => (format!("Export failed: {e}"), false),
                    });
                }
            }
            ExportAction::Ff876Form(gid) => self.open_ack_form_modal(gid),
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
                match db::export_ff876_typst(&self.conn, group_id, &batch_name, &meta) {
                    Ok(out) => self.status = Some((format!("Exported FF:876 form to {out}"), true)),
                    Err(e) => self.err(format!("FF:876 export failed: {e}")),
                }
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
                match db::export_ff876_typst_with_options(
                    &self.conn,
                    group_id,
                    &batch_name,
                    &meta,
                    options,
                ) {
                    Ok(out) => self.status = Some((format!("Exported FF:876 form to {out}"), true)),
                    Err(e) => self.err(format!("FF:876 export failed: {e}")),
                }
            }
            _ => {
                self.modal = Some(Modal::Ff876Identifiers {
                    group_id, batch_name, meta, options, focus,
                });
            }
        }
    }

    pub(super) fn export_group(&mut self, gid: i64, typst: bool) {
        if let Ok(Some((_, assessments))) = db::load_group(&self.conn, gid) {
            if assessments.len() == 1 {
                if typst {
                    self.export_typst(assessments[0].id, None);
                } else {
                    self.export(assessments[0].id, None);
                }
            } else {
                self.export_consolidated_group(gid, typst);
            }
        }
    }

    pub(super) fn export(&mut self, id: i64, order: Option<&[usize]>) {
        self.status = Some(match db::export_csv_ordered(&self.conn, id, order) {
            Ok(path) => (format!("Exported {path}"), true),
            Err(e) => (format!("Export failed: {e}"), false),
        });
    }

    pub(super) fn export_typst(&mut self, id: i64, order: Option<&[usize]>) {
        self.status = Some(match db::export_typst_ordered(&self.conn, id, order) {
            Ok(path) => (format!("Exported Typst to {path}"), true),
            Err(e) => (format!("Typst export failed: {e}"), false),
        });
    }

    pub(super) fn export_attainment(&mut self, typst: bool) {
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
        self.write_co_export(&batch_name, id, target_pct, &rep, combined, typst);
    }

    pub(super) fn write_co_export(
        &mut self,
        batch_name: &str,
        id: i64,
        target_pct: f64,
        rep: &CoReport,
        combined: bool,
        typst: bool,
    ) {
        if rep.stats.is_empty() {
            self.status = Some(("No COs mapped yet. Attach COs on assessments first.".into(), false));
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
        let res = if typst {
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
        } else if combined {
            db::export_combined_co_attainment_csv(batch_name, id, target_pct, &csv_rows)
        } else {
            db::export_co_attainment_csv(batch_name, id, target_pct, &csv_rows)
        };
        match res {
            Ok(p) => self.status = Some((format!("Saved {p}"), true)),
            Err(e) => self.err(format!("CO export failed: {e}")),
        }
    }
}
