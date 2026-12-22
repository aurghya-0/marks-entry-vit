use crate::db;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use super::*;

impl App {
    // ---- subjects (name + code) ----

    pub(super) fn open_subject_list(&mut self, group_id: i64, batch_name: String) {
        let subjects = db::load_subjects(&self.conn, group_id).unwrap_or_default();
        self.modal = Some(Modal::SubjectList { group_id, batch_name, subjects, sel: 0 });
    }

    pub(super) fn key_subject_list(
        &mut self,
        key: KeyEvent,
        group_id: i64,
        batch_name: String,
        subjects: Vec<db::Subject>,
        sel: usize,
    ) {
        let n = subjects.len();
        let sel = if n == 0 { 0 } else { sel.min(n - 1) };
        match key.code {
            KeyCode::Esc | KeyCode::Char('q') => {}
            KeyCode::Up | KeyCode::Char('k') if n > 0 => {
                self.modal = Some(Modal::SubjectList { group_id, batch_name, subjects, sel: sel.saturating_sub(1) });
            }
            KeyCode::Down | KeyCode::Char('j') if n > 0 => {
                self.modal = Some(Modal::SubjectList { group_id, batch_name, subjects, sel: (sel + 1).min(n - 1) });
            }
            KeyCode::Char('a' | 'A') => {
                self.modal = Some(Modal::SubjectInput {
                    group_id,
                    batch_name,
                    edit_id: None,
                    fields: Default::default(),
                    focus: 0,
                    error: None,
                });
            }
            KeyCode::Enter | KeyCode::Char('e' | 'E') if n > 0 => {
                let s = &subjects[sel];
                self.modal = Some(Modal::SubjectInput {
                    group_id,
                    batch_name,
                    edit_id: Some(s.id),
                    fields: [s.name.clone(), s.code.clone()],
                    focus: 0,
                    error: None,
                });
            }
            KeyCode::Char('d') if n > 0 => {
                let s = &subjects[sel];
                self.modal = Some(Modal::Confirm(
                    format!(
                        "Delete subject {}? It is shared by every batch of this semester profile; assessments keep their marks but lose the subject.",
                        s.label()
                    ),
                    Action::DeleteSubject { group_id, batch_name, id: s.id },
                ));
            }
            _ => {
                self.modal = Some(Modal::SubjectList { group_id, batch_name, subjects, sel });
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn key_subject_input(
        &mut self,
        key: KeyEvent,
        group_id: i64,
        batch_name: String,
        edit_id: Option<i64>,
        mut fields: [String; 2],
        mut focus: usize,
        _err: Option<String>,
    ) {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        match key.code {
            KeyCode::Esc => self.open_subject_list(group_id, batch_name),
            KeyCode::Tab | KeyCode::Down | KeyCode::BackTab | KeyCode::Up => {
                focus = (focus + 1) % 2;
                self.modal = Some(Modal::SubjectInput { group_id, batch_name, edit_id, fields, focus, error: None });
            }
            KeyCode::Backspace => {
                fields[focus].pop();
                self.modal = Some(Modal::SubjectInput { group_id, batch_name, edit_id, fields, focus, error: None });
            }
            KeyCode::Delete => {
                fields[focus].clear();
                self.modal = Some(Modal::SubjectInput { group_id, batch_name, edit_id, fields, focus, error: None });
            }
            KeyCode::Char(c) if !ctrl && !c.is_control() => {
                let limit = if focus == 0 { 40 } else { 12 };
                if fields[focus].chars().count() < limit {
                    fields[focus].push(c);
                }
                self.modal = Some(Modal::SubjectInput { group_id, batch_name, edit_id, fields, focus, error: None });
            }
            KeyCode::Enter => {
                if focus == 0 {
                    focus = 1;
                    self.modal = Some(Modal::SubjectInput { group_id, batch_name, edit_id, fields, focus, error: None });
                    return;
                }
                let name = fields[0].trim().to_string();
                if name.is_empty() {
                    self.modal = Some(Modal::SubjectInput {
                        group_id,
                        batch_name,
                        edit_id,
                        fields,
                        focus: 0,
                        error: Some("Enter a subject name.".into()),
                    });
                    return;
                }
                let code = fields[1].trim().to_string();
                if let Err(e) = db::save_subject(&self.conn, group_id, edit_id, &name, &code) {
                    self.modal = Some(Modal::SubjectInput {
                        group_id,
                        batch_name,
                        edit_id,
                        fields,
                        focus: 1,
                        error: Some(format!("Could not save subject (is the code already used?): {e}")),
                    });
                    return;
                }
                self.refresh_batch_hub(group_id);
                self.status = Some((format!("Saved subject {}.", db::subject_label(&name, &code)), true));
                self.open_subject_list(group_id, batch_name);
            }
            _ => {
                self.modal = Some(Modal::SubjectInput { group_id, batch_name, edit_id, fields, focus, error: None });
            }
        }
    }
}
