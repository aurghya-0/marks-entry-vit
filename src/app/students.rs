use crate::db;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use super::*;

impl App {
    // ---- individual student management ----

    pub(super) fn open_student_list(&mut self, group_id: i64, batch_name: String) {
        let students = db::load_group_students(&self.conn, group_id).unwrap_or_default();
        self.modal = Some(Modal::StudentList {
            group_id,
            batch_name,
            students,
            sel: 0,
            filter: String::new(),
            filtering: false,
        });
    }

    pub(super) fn key_student_list(
        &mut self,
        key: KeyEvent,
        group_id: i64,
        batch_name: String,
        students: Vec<db::StudentInfo>,
        sel: usize,
        mut filter: String,
        filtering: bool,
    ) {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        let visible = student_matches(&students, &filter);
        let n = visible.len();
        let sel = if n == 0 { 0 } else { sel.min(n - 1) };
        let reopen = |this: &mut Self, sel: usize, filter: String, filtering: bool| {
            this.modal = Some(Modal::StudentList {
                group_id,
                batch_name: batch_name.clone(),
                students: students.clone(),
                sel,
                filter,
                filtering,
            });
        };
        if filtering {
            match key.code {
                KeyCode::Esc => reopen(self, 0, String::new(), false),
                KeyCode::Enter => reopen(self, sel, filter, false),
                KeyCode::Up | KeyCode::BackTab => reopen(self, sel.saturating_sub(1), filter, true),
                KeyCode::Down | KeyCode::Tab if n > 0 => reopen(self, (sel + 1).min(n - 1), filter, true),
                KeyCode::Backspace => {
                    filter.pop();
                    reopen(self, 0, filter, true);
                }
                KeyCode::Delete => {
                    filter.clear();
                    reopen(self, 0, filter, true);
                }
                KeyCode::Char(c) if !ctrl && !c.is_control() => {
                    filter.push(c);
                    reopen(self, 0, filter, true);
                }
                _ => reopen(self, sel, filter, true),
            }
            return;
        }
        match key.code {
            KeyCode::Esc if !filter.is_empty() => reopen(self, 0, String::new(), false),
            KeyCode::Esc | KeyCode::Char('q') => {}
            KeyCode::Char('/' | 'f' | 'F') => reopen(self, sel, filter, true),
            KeyCode::Up | KeyCode::Char('k') if n > 0 => reopen(self, sel.saturating_sub(1), filter, false),
            KeyCode::Down | KeyCode::Char('j') if n > 0 => reopen(self, (sel + 1).min(n - 1), filter, false),
            KeyCode::Char('g') if n > 0 => reopen(self, 0, filter, false),
            KeyCode::Char('G') if n > 0 => reopen(self, n - 1, filter, false),
            KeyCode::PageUp if n > 0 => reopen(self, sel.saturating_sub(10), filter, false),
            KeyCode::PageDown if n > 0 => reopen(self, (sel + 10).min(n - 1), filter, false),
            KeyCode::Char('a') => {
                self.modal = Some(Modal::StudentInput {
                    group_id,
                    batch_name,
                    edit_roll: None,
                    fields: Default::default(),
                    focus: 0,
                    error: None,
                });
            }
            KeyCode::Enter | KeyCode::Char('e') if n > 0 => {
                let s = &students[visible[sel]];
                self.modal = Some(Modal::StudentInput {
                    group_id,
                    batch_name,
                    edit_roll: Some(s.roll_number.clone()),
                    fields: [s.roll_number.clone(), s.prn.clone(), s.name.clone()],
                    focus: 1,
                    error: None,
                });
            }
            KeyCode::Char('d') if n > 0 => {
                let s = &students[visible[sel]];
                self.modal = Some(Modal::Confirm(
                    format!(
                        "Delete student {}? Their marks in this batch will be removed.",
                        if s.roll_number.trim().is_empty() { "(no roll)" } else { s.roll_number.as_str() }
                    ),
                    Action::DeleteStudent { group_id, batch_name, roll: s.roll_number.clone() },
                ));
            }
            _ => reopen(self, sel, filter, false),
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn key_student_input(
        &mut self,
        key: KeyEvent,
        group_id: i64,
        batch_name: String,
        edit_roll: Option<String>,
        mut fields: [String; 3],
        mut focus: usize,
        _err: Option<String>,
    ) {
        let editing = edit_roll.is_some();
        let lo = if editing { 1 } else { 0 };
        let span = 3 - lo;
        let step = |f: usize, back: bool| {
            let pos = f.saturating_sub(lo) % span;
            lo + if back { (pos + span - 1) % span } else { (pos + 1) % span }
        };
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        match key.code {
            KeyCode::Esc => self.open_student_list(group_id, batch_name),
            KeyCode::Tab | KeyCode::Down => {
                focus = step(focus, false);
                self.modal = Some(Modal::StudentInput { group_id, batch_name, edit_roll, fields, focus, error: None });
            }
            KeyCode::BackTab | KeyCode::Up => {
                focus = step(focus, true);
                self.modal = Some(Modal::StudentInput { group_id, batch_name, edit_roll, fields, focus, error: None });
            }
            KeyCode::Backspace => {
                if !(editing && focus == 0) {
                    fields[focus].pop();
                }
                self.modal = Some(Modal::StudentInput { group_id, batch_name, edit_roll, fields, focus, error: None });
            }
            KeyCode::Delete => {
                if !(editing && focus == 0) {
                    fields[focus].clear();
                }
                self.modal = Some(Modal::StudentInput { group_id, batch_name, edit_roll, fields, focus, error: None });
            }
            KeyCode::Char(c) if !ctrl && !c.is_control() && !(editing && focus == 0) => {
                let limit = if focus == 2 { 40 } else { 20 };
                if fields[focus].chars().count() < limit {
                    fields[focus].push(c);
                }
                self.modal = Some(Modal::StudentInput { group_id, batch_name, edit_roll, fields, focus, error: None });
            }
            KeyCode::Enter => {
                if focus != 2 {
                    focus = step(focus, false);
                    self.modal = Some(Modal::StudentInput { group_id, batch_name, edit_roll, fields, focus, error: None });
                    return;
                }
                let roll = edit_roll.clone().unwrap_or_else(|| fields[0].trim().to_string());
                if roll.is_empty() {
                    self.modal = Some(Modal::StudentInput {
                        group_id,
                        batch_name,
                        edit_roll,
                        fields,
                        focus: 0,
                        error: Some("Enter a roll number.".into()),
                    });
                    return;
                }
                if !editing {
                    let duplicate = db::load_group_students(&self.conn, group_id)
                        .unwrap_or_default()
                        .iter()
                        .any(|s| s.roll_number.trim().eq_ignore_ascii_case(&roll));
                    if duplicate {
                        self.modal = Some(Modal::StudentInput {
                            group_id,
                            batch_name,
                            edit_roll,
                            fields,
                            focus: 0,
                            error: Some(format!("Roll number {roll} is already in the roster.")),
                        });
                        return;
                    }
                }
                let res = if editing {
                    db::update_student(&self.conn, group_id, &roll, &fields[1], &fields[2])
                } else {
                    db::add_student(
                        &self.conn,
                        group_id,
                        &db::StudentInfo {
                            prn: fields[1].trim().to_string(),
                            name: fields[2].trim().to_string(),
                            roll_number: roll.clone(),
                        },
                    )
                };
                if let Err(e) = res {
                    self.modal = Some(Modal::StudentInput {
                        group_id,
                        batch_name,
                        edit_roll,
                        fields,
                        focus: 2,
                        error: Some(format!("Could not save the student: {e}")),
                    });
                    return;
                }
                self.refresh_batch_hub(group_id);
                self.set_status(format!("Saved student {roll}."), true);
                self.open_student_list(group_id, batch_name);
            }
            _ => {
                self.modal = Some(Modal::StudentInput { group_id, batch_name, edit_roll, fields, focus, error: None });
            }
        }
    }
}
