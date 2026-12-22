use crate::db;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use super::*;

impl App {
    /// Opens the inline exam-info editor on the assessment screen.
    pub(super) fn open_details_inline(&mut self) {
        let Some(g) = self.grid.as_ref() else { return };
        let Some(gid) = g.group_id else { return };
        let subjects = db::load_subjects(&self.conn, gid).unwrap_or_default();
        let sections_field = g
            .section_ids
            .iter()
            .filter_map(|id| g.sections.iter().find(|s| s.id == *id))
            .map(|s| s.label.clone())
            .collect::<Vec<_>>()
            .join(", ");
        self.details = Some(DetailsEdit {
            fields: [
                g.exam_name.clone(),
                g.subject_short(),
                g.exam_type.label().to_string(),
                g.exam_date.clone(),
                g.exam_from.clone(),
                g.exam_to.clone(),
                sections_field,
            ],
            focus: 0,
            error: None,
            subjects,
        });
    }

    /// Handles keys while the inline exam-info editor is open.
    pub(super) fn key_details_inline(&mut self, key: KeyEvent) {
        let Some(mut d) = self.details.take() else { return };
        let Some(g) = self.grid.as_ref() else { return };
        let sections = g.sections.clone();
        let group_id = g.group_id.unwrap_or(0);
        let batch_id = g.id.unwrap_or(0);
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        match key.code {
            KeyCode::Esc => {}
            KeyCode::Tab | KeyCode::Down => {
                d.focus = (d.focus + 1) % 7;
                self.details = Some(d);
            }
            KeyCode::BackTab | KeyCode::Up => {
                d.focus = (d.focus + 6) % 7;
                self.details = Some(d);
            }
            KeyCode::Left | KeyCode::Right if d.focus == 1 => {
                let mut options: Vec<Option<String>> = vec![None];
                options.extend(d.subjects.iter().map(|s| Some(s.label())));
                let current = d.fields[1].trim().to_string();
                let pos = options
                    .iter()
                    .position(|o| match o {
                        Some(label) => label.eq_ignore_ascii_case(&current),
                        None => current.is_empty(),
                    })
                    .unwrap_or(0);
                let next = if key.code == KeyCode::Right {
                    (pos + 1) % options.len()
                } else {
                    (pos + options.len() - 1) % options.len()
                };
                d.fields[1] = options[next].clone().unwrap_or_default();
                self.details = Some(d);
            }
            KeyCode::Backspace => {
                d.fields[d.focus].pop();
                self.details = Some(d);
            }
            KeyCode::Delete => {
                d.fields[d.focus].clear();
                self.details = Some(d);
            }
            KeyCode::Char(c) if !ctrl && !c.is_control() => {
                match d.focus {
                    0 => {
                        if d.fields[0].chars().count() < 32 {
                            d.fields[0].push(c);
                        }
                    }
                    1 => {
                        if d.fields[1].chars().count() < 60 {
                            d.fields[1].push(c);
                        }
                    }
                    2 => match c {
                        't' | 'T' => d.fields[2] = "Theory".into(),
                        'p' | 'P' => d.fields[2] = "Practical".into(),
                        ' ' => {
                            d.fields[2] = db::ExamType::parse(&d.fields[2])
                                .unwrap_or_default()
                                .toggle()
                                .label()
                                .into();
                        }
                        _ => {}
                    },
                    3 => {
                        if d.fields[3].len() < 10 && (c.is_ascii_digit() || c == '-') {
                            d.fields[3].push(c);
                        }
                    }
                    4 | 5 => {
                        if d.fields[d.focus].len() < 5 && (c.is_ascii_digit() || c == ':') {
                            d.fields[d.focus].push(c);
                        }
                    }
                    _ => {
                        if d.fields[6].chars().count() < 120
                            && (c.is_alphanumeric() || matches!(c, ' ' | ',' | '-' | '_' | '*'))
                        {
                            d.fields[6].push(c);
                        }
                    }
                }
                self.details = Some(d);
            }
            KeyCode::Enter => {
                if d.focus < 6 {
                    d.focus += 1;
                    self.details = Some(d);
                    return;
                }
                let name = d.fields[0].trim().to_string();
                let subject = d.fields[1].trim().to_string();
                let exam_type = db::ExamType::parse(&d.fields[2]).unwrap_or_default();
                let date = d.fields[3].trim().to_string();
                let from = d.fields[4].trim().to_string();
                let to = d.fields[5].trim().to_string();
                let raw_sections = d.fields[6].trim().to_string();
                let problem = if name.is_empty() {
                    Some((0, "Enter an assessment name.".to_string()))
                } else if !date.is_empty() && !valid_exam_date(&date) {
                    Some((3, "Date must be YYYY-MM-DD (or blank).".to_string()))
                } else if !from.is_empty() && !valid_exam_time(&from) {
                    Some((4, "From time must be HH:MM in 24h (or blank).".to_string()))
                } else if !to.is_empty() && !valid_exam_time(&to) {
                    Some((5, "To time must be HH:MM in 24h (or blank).".to_string()))
                } else if !from.is_empty() && !to.is_empty() && from > to {
                    Some((5, "End time must be after the start time.".to_string()))
                } else if sections.is_empty() && !raw_sections.is_empty() {
                    Some((6, "No sections are defined for this batch (add them with u in the Batch Hub).".to_string()))
                } else {
                    parse_section_field(&raw_sections, &sections).err().map(|msg| (6, msg))
                };
                if let Some((f, msg)) = problem {
                    d.focus = f;
                    d.error = Some(msg);
                    self.details = Some(d);
                    return;
                }
                let ids = parse_section_field(&raw_sections, &sections).unwrap_or_default();
                let old_ids = db::exam_section_ids(&self.conn, batch_id).unwrap_or_default();
                if ids != old_ids {
                    let lost = db::section_selection_marks_removed(&self.conn, batch_id, &ids).unwrap_or(0);
                    if lost > 0 {
                        self.modal = Some(Modal::Confirm(
                            format!(
                                "{lost} student(s) outside the chosen sections already have marks. Remove them from this exam?"
                            ),
                            Action::ApplyExamDetails {
                                batch_id,
                                group_id,
                                return_to: Screen::View,
                                name,
                                subject,
                                exam_type,
                                date,
                                from,
                                to,
                                section_ids: ids,
                            },
                        ));
                        return;
                    }
                }
                self.finish_exam_details(
                    batch_id,
                    group_id,
                    Screen::View,
                    &name,
                    &subject,
                    exam_type,
                    &date,
                    &from,
                    &to,
                    &ids,
                );
            }
            _ => self.details = Some(d),
        }
    }

    /// Saves the exam details (name, subject/type, schedule and section selection)
    /// and, when the selection changed, rebuilds the rows for the chosen sections.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn finish_exam_details(
        &mut self,
        batch_id: i64,
        group_id: i64,
        return_to: Screen,
        name: &str,
        subject: &str,
        exam_type: db::ExamType,
        date: &str,
        from: &str,
        to: &str,
        ids: &[i64],
    ) {
        let old_ids = db::exam_section_ids(&self.conn, batch_id).unwrap_or_default();
        let mut note = "Saved exam details.".to_string();
        if ids != old_ids {
            match db::apply_section_selection(&self.conn, batch_id, ids) {
                Ok(Some(a)) => {
                    note = format!(
                        "Saved exam details. {} student(s) in the exam ({} added, {} removed).",
                        a.total, a.added, a.removed
                    );
                }
                Ok(None) => {
                    return self.err("No students fall in the chosen sections.".into());
                }
                Err(e) => {
                    return self.err(format!("Could not update the exam students: {e}"));
                }
            }
        }
        if let Err(e) = db::rename_assessment(&self.conn, batch_id, name) {
            return self.err(format!("Could not rename the assessment: {e}"));
        }
        if let Err(e) = db::set_exam_meta(&self.conn, batch_id, subject, exam_type) {
            return self.err(format!("Could not save the subject/type: {e}"));
        }
        if let Err(e) = db::set_exam_details(&self.conn, batch_id, date, from, to, ids) {
            return self.err(format!("Could not save exam details: {e}"));
        }
        match return_to {
            Screen::Batch => self.open_batch(group_id),
            _ => self.open_view(batch_id),
        }
        self.status = Some((note, true));
    }
}

fn valid_exam_date(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return false;
    }
    if !b.iter().enumerate().all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit()) {
        return false;
    }
    let month: u32 = s[5..7].parse().unwrap_or(0);
    let day: u32 = s[8..10].parse().unwrap_or(0);
    (1..=12).contains(&month) && (1..=31).contains(&day)
}

fn valid_exam_time(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() != 5 || b[2] != b':' {
        return false;
    }
    if !b.iter().enumerate().all(|(i, c)| i == 2 || c.is_ascii_digit()) {
        return false;
    }
    let hour: u32 = s[0..2].parse().unwrap_or(99);
    let minute: u32 = s[3..5].parse().unwrap_or(99);
    hour < 24 && minute < 60
}

/// Parses the sections field: labels (`S1`), 1-based positions (`1`) or `all`/`*`.
pub(super) fn parse_section_field(raw: &str, sections: &[db::Section]) -> Result<Vec<i64>, String> {
    let mut ids: Vec<i64> = Vec::new();
    let tokens: Vec<&str> = if raw.contains(',') {
        raw.split(',').map(str::trim).filter(|t| !t.is_empty()).collect()
    } else {
        raw.split_whitespace().collect()
    };
    for token in tokens {
        if token.eq_ignore_ascii_case("all") || token == "*" {
            return Ok(Vec::new());
        }
        if sections.is_empty() {
            return Err("No sections are defined for this batch.".into());
        }
        let id = if let Ok(n) = token.parse::<usize>() {
            if n == 0 || n > sections.len() {
                return Err(format!("Section {n} does not exist (use 1-{}).", sections.len()));
            }
            sections[n - 1].id
        } else if let Some(s) = sections.iter().find(|s| s.label.eq_ignore_ascii_case(token)) {
            s.id
        } else {
            return Err(format!("Unknown section \"{token}\"."));
        };
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
    Ok(ids)
}
