use crate::db;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use super::*;

impl App {
    pub(super) fn open_profile_list(&mut self, group_id: i64, batch_name: String) {
        let profiles = db::load_profiles(&self.conn).unwrap_or_default();
        let active_id = db::profile_id_for_group(&self.conn, group_id).unwrap_or(0);
        let sel = profiles.iter().position(|p| p.id == active_id).unwrap_or(0);
        self.modal = Some(Modal::ProfileList { group_id, batch_name, profiles, active_id, sel });
    }

    pub(super) fn open_profile_editor(&mut self, group_id: i64, batch_name: String, profile_id: Option<i64>) {
        let profile = profile_id.and_then(|id| db::load_profile(&self.conn, id).ok().flatten());
        let fields = match &profile {
            Some(p) => [
                p.name.clone(),
                db::encode_grade_bands(&p.grade_bands),
                db::fmt(p.co_target),
                p.theory_pass.map(db::fmt).unwrap_or_default(),
                p.practical_pass.map(db::fmt).unwrap_or_default(),
            ],
            None => [
                String::new(),
                db::encode_grade_bands(&db::default_grade_bands()),
                db::fmt(db::DEFAULT_CO_TARGET),
                String::new(),
                String::new(),
            ],
        };
        self.modal = Some(Modal::ProfileInput {
            group_id,
            batch_name,
            edit_id: profile.map(|p| p.id),
            fields,
            focus: 0,
            error: None,
        });
    }

    pub(super) fn key_profile_list(
        &mut self,
        key: KeyEvent,
        group_id: i64,
        batch_name: String,
        profiles: Vec<db::Profile>,
        active_id: i64,
        sel: usize,
    ) {
        let n = profiles.len();
        let sel = if n == 0 { 0 } else { sel.min(n - 1) };
        match key.code {
            KeyCode::Esc | KeyCode::Char('q') => {}
            KeyCode::Up | KeyCode::Char('k') if n > 0 => {
                self.modal = Some(Modal::ProfileList {
                    group_id,
                    batch_name,
                    profiles,
                    active_id,
                    sel: sel.saturating_sub(1),
                });
            }
            KeyCode::Down | KeyCode::Char('j') if n > 0 => {
                self.modal = Some(Modal::ProfileList {
                    group_id,
                    batch_name,
                    profiles,
                    active_id,
                    sel: (sel + 1).min(n - 1),
                });
            }
            KeyCode::Enter if n > 0 => {
                let chosen = &profiles[sel];
                if let Err(e) = db::set_group_profile(&self.conn, group_id, chosen.id) {
                    return self.err(format!("Could not switch profile: {e}"));
                }
                let name = chosen.name.clone();
                self.refresh_batch_hub(group_id);
                if self.screen == Screen::Consolidated {
                    if let Some(cs) = self.consolidated.as_mut() {
                        cs.profile = db::profile_for_group(&self.conn, group_id).ok().flatten();
                    }
                }
                self.status = Some((format!("Batch now uses the \"{name}\" profile."), true));
                self.open_profile_list(group_id, batch_name);
            }
            KeyCode::Char('a' | 'A') => self.open_profile_editor(group_id, batch_name, None),
            KeyCode::Char('e' | 'E') if n > 0 => {
                self.open_profile_editor(group_id, batch_name, Some(profiles[sel].id));
            }
            KeyCode::Char('d') if n > 0 => {
                let id = profiles[sel].id;
                if let Err(e) = db::delete_profile(&self.conn, id) {
                    return self.err(format!("Could not delete profile: {e}"));
                }
                self.refresh_batch_hub(group_id);
                self.open_profile_list(group_id, batch_name);
            }
            _ => {
                self.modal = Some(Modal::ProfileList { group_id, batch_name, profiles, active_id, sel });
            }
        }
    }

    pub(super) fn key_profile_input(
        &mut self,
        key: KeyEvent,
        group_id: i64,
        batch_name: String,
        edit_id: Option<i64>,
        mut fields: [String; 5],
        mut focus: usize,
        _err: Option<String>,
    ) {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        let reopen = |this: &mut Self, fields: [String; 5], focus: usize, error: Option<String>| {
            this.modal = Some(Modal::ProfileInput {
                group_id,
                batch_name: batch_name.clone(),
                edit_id,
                fields,
                focus,
                error,
            });
        };
        match key.code {
            KeyCode::Esc => {
                if self.screen == Screen::Consolidated {
                    self.modal = None;
                } else {
                    self.open_profile_list(group_id, batch_name);
                }
            }
            KeyCode::Tab | KeyCode::Down => {
                focus = (focus + 1) % 5;
                reopen(self, fields, focus, None);
            }
            KeyCode::BackTab | KeyCode::Up => {
                focus = (focus + 4) % 5;
                reopen(self, fields, focus, None);
            }
            KeyCode::Backspace => {
                fields[focus].pop();
                reopen(self, fields, focus, None);
            }
            KeyCode::Delete => {
                fields[focus].clear();
                reopen(self, fields, focus, None);
            }
            KeyCode::Char(c) if !ctrl && !c.is_control() => {
                let numeric = matches!(focus, 2..=4);
                if numeric && !(c.is_ascii_digit() || (c == '.' && !fields[focus].contains('.'))) {
                    return reopen(self, fields, focus, None);
                }
                if fields[focus].chars().count() < 160 {
                    fields[focus].push(c);
                }
                reopen(self, fields, focus, None);
            }
            KeyCode::Enter => {
                if focus < 4 {
                    focus += 1;
                    reopen(self, fields, focus, None);
                    return;
                }
                let name = fields[0].trim().to_string();
                let bands = db::decode_grade_bands(&fields[1]);
                let target = fields[2].trim().parse::<f64>().ok().filter(|v| (1.0..=100.0).contains(v));
                let parse_pass = |raw: &str| -> Result<Option<f64>, ()> {
                    if raw.trim().is_empty() {
                        return Ok(None);
                    }
                    match raw.trim().parse::<f64>() {
                        Ok(v) if (0.0..=100.0).contains(&v) => Ok(Some(v)),
                        _ => Err(()),
                    }
                };
                let theory = parse_pass(&fields[3]);
                let practical = parse_pass(&fields[4]);
                let problem = if name.is_empty() {
                    Some((0, "Enter a profile name (e.g. Semester 5).".to_string()))
                } else if bands.is_empty() {
                    Some((1, "Enter at least one band like 90:A+,80:A,70:B.".to_string()))
                } else if target.is_none() {
                    Some((2, "CO target must be between 1 and 100.".to_string()))
                } else if theory.is_err() {
                    Some((3, "Theory pass % must be 0–100 or blank.".to_string()))
                } else if practical.is_err() {
                    Some((4, "Practical pass % must be 0–100 or blank.".to_string()))
                } else {
                    None
                };
                if let Some((f, msg)) = problem {
                    return reopen(self, fields, f, Some(msg));
                }
                match db::save_profile(
                    &self.conn,
                    edit_id,
                    &name,
                    &bands,
                    target.unwrap_or(db::DEFAULT_CO_TARGET),
                    theory.unwrap_or(None),
                    practical.unwrap_or(None),
                ) {
                    Ok(id) => {
                        // A newly created profile becomes this batch's profile.
                        if edit_id.is_none() {
                            if let Err(e) = db::set_group_profile(&self.conn, group_id, id) {
                                return self.err(format!("Could not attach the profile: {e}"));
                            }
                        }
                        if self.screen == Screen::Consolidated {
                            if let Some(cs) = self.consolidated.as_mut() {
                                cs.profile = db::profile_for_group(&self.conn, group_id).ok().flatten();
                            }
                        }
                        self.refresh_batch_hub(group_id);
                        self.status = Some((format!("Saved profile \"{name}\"."), true));
                        if self.screen == Screen::Consolidated {
                            self.modal = None;
                            self.open_consolidated(group_id);
                        } else {
                            self.open_profile_list(group_id, batch_name);
                        }
                    }
                    Err(e) => reopen(self, fields, 0, Some(format!("Could not save profile: {e}"))),
                }
            }
            _ => reopen(self, fields, focus, None),
        }
    }
}
