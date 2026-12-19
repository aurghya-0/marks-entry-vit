use crate::db;
use crate::db::BatchInfo;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use super::*;
impl App {
    pub(super) fn key_add_assessment_modal(
        &mut self,
        key: KeyEvent,
        group_id: i64,
        default_students: usize,
        has_roster: bool,
        mut fields: [String; 5],
        mut focus: usize,
        _err: Option<String>,
    ) {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        match key.code {
            KeyCode::Esc => {}
            KeyCode::Tab | KeyCode::Down => {
                focus = (focus + 1) % 5;
                self.modal = Some(Modal::AddAssessment { group_id, default_students, has_roster, fields, focus, error: None });
            }
            KeyCode::BackTab | KeyCode::Up => {
                focus = (focus + 4) % 5;
                self.modal = Some(Modal::AddAssessment { group_id, default_students, has_roster, fields, focus, error: None });
            }
            KeyCode::Backspace => {
                if focus == 4 {
                    fields[4].clear();
                } else {
                    fields[focus].pop();
                }
                self.modal = Some(Modal::AddAssessment { group_id, default_students, has_roster, fields, focus, error: None });
            }
            KeyCode::Delete => {
                fields[focus].clear();
                self.modal = Some(Modal::AddAssessment { group_id, default_students, has_roster, fields, focus, error: None });
            }
            KeyCode::Char(c) if !ctrl && !c.is_control() => {
                let f = &mut fields[focus];
                match focus {
                    0 => {
                        if f.chars().count() < 32 {
                            f.push(c);
                        }
                    }
                    1 | 2 => {
                        if c.is_ascii_digit() && f.len() < 4 {
                            f.push(c);
                        }
                    }
                    3 => {
                        if f.len() < 8 && (c.is_ascii_digit() || (c == '.' && !f.contains('.'))) {
                            f.push(c);
                        }
                    }
                    _ => match c {
                        'y' | 'Y' => *f = "y".into(),
                        'n' | 'N' => f.clear(),
                        ' ' => {
                            if f.is_empty() {
                                *f = "y".into();
                            } else {
                                f.clear();
                            }
                        }
                        _ => {}
                    },
                }
                self.modal = Some(Modal::AddAssessment { group_id, default_students, has_roster, fields, focus, error: None });
            }
            KeyCode::Enter => {
                if focus < 4 && fields[0].trim().is_empty() {
                    self.modal = Some(Modal::AddAssessment {
                        group_id,
                        default_students,
                        has_roster,
                        fields,
                        focus: 0,
                        error: Some("Enter an assessment name (e.g. Mid Sem, Practicals, End Sem).".into()),
                    });
                    return;
                }
                if focus < 4 {
                    focus += 1;
                    self.modal = Some(Modal::AddAssessment { group_id, default_students, has_roster, fields, focus, error: None });
                    return;
                }
                let exam_name = fields[0].trim().to_string();
                let questions = fields[1].trim().parse::<usize>().unwrap_or(0);
                let students_override = if fields[2].trim().is_empty() {
                    Ok(None)
                } else {
                    match fields[2].trim().parse::<usize>() {
                        Ok(n) if (1..=1000).contains(&n) => Ok(Some(n)),
                        _ => Err(()),
                    }
                };
                let weight_marks = if fields[3].trim().is_empty() {
                    Ok(None)
                } else {
                    match fields[3].trim().parse::<f64>() {
                        Ok(v) if v > 0.0 && v.is_finite() => Ok(Some(v)),
                        _ => Err(()),
                    }
                };
                let want_per_q_max = fields[4] == "y";
                let problem = if exam_name.is_empty() {
                    Some((0, "Enter an assessment name (e.g. Mid Sem, Practicals).".into()))
                } else if !(1..=50).contains(&questions) {
                    Some((1, "Questions must be between 1 and 50.".into()))
                } else if students_override.is_err() {
                    Some((2, "Students must be 1â€“1000 or blank (uses batch roster).".into()))
                } else if weight_marks.is_err() {
                    Some((3, "Weight/scale marks must be positive or blank.".into()))
                } else {
                    None
                };
                if let Some((err_focus, msg)) = problem {
                    self.modal = Some(Modal::AddAssessment {
                        group_id,
                        default_students,
                        has_roster,
                        fields,
                        focus: err_focus,
                        error: Some(msg),
                    });
                    return;
                }
                let max_marks = vec![None; questions];
                match db::create_assessment(
                    &self.conn,
                    group_id,
                    &exam_name,
                    questions,
                    students_override.unwrap_or(None),
                    None,
                    &max_marks,
                    weight_marks.unwrap_or(None),
                ) {
                    Ok(id) => {
                        if let Ok(Some((info, rows))) = db::load(&self.conn, id) {
                            let roster = db::load_students(&self.conn, id).unwrap_or_default();
                            let mut g = Grid::from_rows(&info, &rows, roster);
                            // If roll numbers are already pre-filled from batch, start cursor on Q1.
                            if g.cells.first().is_some_and(|r| !r[0].trim().is_empty()) {
                                g.col = 1.min(g.ncols().saturating_sub(1));
                            }
                            self.grid = Some(g);
                            self.screen = Screen::Entry;
                            self.status = Some((format!("Created assessment \"{exam_name}\" with shared roster."), true));
                            if want_per_q_max {
                                self.open_max_modal();
                            }
                        }
                    }
                    Err(e) => self.err(format!("Could not create assessment: {e}")),
                }
            }
            _ => self.modal = Some(Modal::AddAssessment { group_id, default_students, has_roster, fields, focus, error: None }),
        }
    }

    pub(super) fn key_weight_modal(&mut self, key: KeyEvent, id: i64, mut buf: String, _err: Option<String>) {
        match key.code {
            KeyCode::Esc => {}
            KeyCode::Backspace => {
                buf.pop();
                self.modal = Some(Modal::WeightInput(id, buf, None));
            }
            KeyCode::Delete => {
                buf.clear();
                self.modal = Some(Modal::WeightInput(id, buf, None));
            }
            KeyCode::Char(c)
                if !key.modifiers.contains(KeyModifiers::CONTROL)
                    && buf.len() < 8
                    && (c.is_ascii_digit() || (c == '.' && !buf.contains('.'))) =>
            {
                buf.push(c);
                self.modal = Some(Modal::WeightInput(id, buf, None));
            }
            KeyCode::Enter => {
                let raw = buf.trim();
                let val = if raw.is_empty() {
                    None
                } else {
                    match raw.parse::<f64>() {
                        Ok(v) if v > 0.0 && v.is_finite() => Some(v),
                        _ => {
                            self.modal = Some(Modal::WeightInput(
                                id,
                                buf,
                                Some("Enter a positive number (or leave blank for raw total).".into()),
                            ));
                            return;
                        }
                    }
                };
                if let Err(e) = db::set_weight_marks(&self.conn, id, val) {
                    return self.err(format!("Could not save weightage: {e}"));
                }
                if let Some(g) = self.grid.as_mut().filter(|g| g.id == Some(id)) {
                    g.weight_marks = val;
                }
                if let Some(gid) = self.batch_hub.as_ref().map(|h| h.group.id) {
                    if self.screen == Screen::Batch {
                        self.open_batch(gid);
                    }
                }
                self.status = Some((
                    match val {
                        Some(w) => format!("Assessment scaled to {} marks for consolidated total.", db::fmt(w)),
                        None => "Cleared scaling (using raw total).".into(),
                    },
                    true,
                ));
            }
            _ => self.modal = Some(Modal::WeightInput(id, buf, None)),
        }
    }

    pub(super) fn key_rename_modal(&mut self, key: KeyEvent, id: i64, mut buf: String, _err: Option<String>) {
        match key.code {
            KeyCode::Esc => {}
            KeyCode::Backspace => {
                buf.pop();
                self.modal = Some(Modal::RenameAssessment(id, buf, None));
            }
            KeyCode::Delete => {
                buf.clear();
                self.modal = Some(Modal::RenameAssessment(id, buf, None));
            }
            KeyCode::Char(c) if !key.modifiers.contains(KeyModifiers::CONTROL) && !c.is_control() && buf.chars().count() < 32 => {
                buf.push(c);
                self.modal = Some(Modal::RenameAssessment(id, buf, None));
            }
            KeyCode::Enter => {
                let name = buf.trim().to_string();
                if name.is_empty() {
                    self.modal = Some(Modal::RenameAssessment(id, buf, Some("Assessment name cannot be empty.".into())));
                    return;
                }
                if let Err(e) = db::rename_assessment(&self.conn, id, &name) {
                    return self.err(format!("Could not rename assessment: {e}"));
                }
                if let Some(g) = self.grid.as_mut().filter(|g| g.id == Some(id)) {
                    g.exam_name = name.clone();
                }
                if let Some(gid) = self.batch_hub.as_ref().map(|h| h.group.id) {
                    if self.screen == Screen::Batch {
                        self.open_batch(gid);
                    }
                }
                self.status = Some((format!("Renamed assessment to \"{name}\"."), true));
            }
            _ => self.modal = Some(Modal::RenameAssessment(id, buf, None)),
        }
    }

    /// Handles shared navigation and clearing keys in per-question modals (`MaxMarks`, `CoMap`).
    pub(super) fn handle_per_q_nav(key: KeyEvent, fields: &mut [String], focus: &mut usize) -> bool {
        let nq = fields.len();
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        match key.code {
            KeyCode::Up | KeyCode::BackTab => *focus = (*focus + nq - 1) % nq,
            KeyCode::Down | KeyCode::Tab => *focus = (*focus + 1) % nq,
            KeyCode::PageUp => *focus = focus.saturating_sub(5),
            KeyCode::PageDown => *focus = (*focus + 5).min(nq - 1),
            KeyCode::Backspace => {
                fields[*focus].pop();
            }
            KeyCode::Delete => fields[*focus].clear(),
            KeyCode::Char('a') if ctrl => {
                let val = fields[*focus].clone();
                for f in fields.iter_mut() {
                    *f = val.clone();
                }
            }
            _ => return false,
        }
        true
    }

    pub(super) fn open_max_modal(&mut self) {
        let Some(g) = self.grid.as_ref() else { return };
        let fields = (0..g.nq)
            .map(|q| g.max_for(q).map(db::fmt).unwrap_or_default())
            .collect();
        let focus = g.col.saturating_sub(1).min(g.nq.saturating_sub(1));
        self.modal = Some(Modal::MaxMarks { target_id: None, fields, focus, error: None });
    }

    pub(super) fn open_max_modal_for(&mut self, a: &BatchInfo) {
        let fields = (0..a.questions)
            .map(|q| a.max_marks.get(q).copied().flatten().map(db::fmt).unwrap_or_default())
            .collect();
        self.modal = Some(Modal::MaxMarks { target_id: Some(a.id), fields, focus: 0, error: None });
    }

    pub(super) fn key_max_modal(
        &mut self,
        key: KeyEvent,
        target_id: Option<i64>,
        mut fields: Vec<String>,
        mut focus: usize,
        _err: Option<String>,
    ) {
        if fields.is_empty() {
            return;
        }
        let nq = fields.len();
        focus = focus.min(nq - 1);
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        if key.code == KeyCode::Esc {
            return;
        }
        if Self::handle_per_q_nav(key, &mut fields, &mut focus) {
            self.modal = Some(Modal::MaxMarks { target_id, fields, focus, error: None });
            return;
        }
        match key.code {
            KeyCode::Char(c)
                if !ctrl
                    && fields[focus].len() < 8
                    && (c.is_ascii_digit() || (c == '.' && !fields[focus].contains('.'))) =>
            {
                fields[focus].push(c);
                self.modal = Some(Modal::MaxMarks { target_id, fields, focus, error: None });
            }
            KeyCode::Enter => {
                let mut vals = Vec::with_capacity(nq);
                for (q, raw) in fields.iter().enumerate() {
                    let t = raw.trim();
                    if t.is_empty() {
                        vals.push(None);
                    } else {
                        match t.parse::<f64>() {
                            Ok(v) if v > 0.0 && v.is_finite() => vals.push(Some(v)),
                            _ => {
                                self.modal = Some(Modal::MaxMarks {
                                    target_id,
                                    fields,
                                    focus: q,
                                    error: Some(format!("Q{}: enter a positive number or leave blank.", q + 1)),
                                });
                                return;
                            }
                        }
                    }
                }
                if let Some(id) = target_id {
                    if let Err(e) = db::set_max_marks(&self.conn, id, &vals) {
                        return self.err(format!("Could not save to the database: {e}"));
                    }
                    if let Some(g) = self.grid.as_mut().filter(|g| g.id == Some(id)) {
                        g.max_marks = vals.clone();
                    }
                    if self.screen == Screen::Batch {
                        if let Some(gid) = self.batch_hub.as_ref().map(|h| h.group.id) {
                            self.open_batch(gid);
                        }
                    }
                } else if let Some(g) = self.grid.as_mut() {
                    if let Some(id) = g.id {
                        if let Err(e) = db::set_max_marks(&self.conn, id, &vals) {
                            return self.err(format!("Could not save to the database: {e}"));
                        }
                    }
                    g.max_marks = vals.clone();
                }
                self.status = Some((
                    if vals.iter().all(|m| m.is_none()) {
                        "Cleared per-question max marks.".into()
                    } else {
                        "Saved per-question max marks.".into()
                    },
                    true,
                ));
            }
            _ => self.modal = Some(Modal::MaxMarks { target_id, fields, focus, error: None }),
        }
    }

    pub(super) fn open_co_modal(&mut self) {
        let Some(g) = self.grid.as_ref() else { return };
        let fields = (0..g.nq)
            .map(|q| g.co_for(q).unwrap_or("").to_string())
            .collect();
        let focus = g.col.saturating_sub(1).min(g.nq.saturating_sub(1));
        self.modal = Some(Modal::CoMap { fields, focus, error: None });
    }

    pub(super) fn key_co_modal(&mut self, key: KeyEvent, mut fields: Vec<String>, mut focus: usize, _err: Option<String>) {
        if fields.is_empty() {
            return;
        }
        let nq = fields.len();
        focus = focus.min(nq - 1);
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        if key.code == KeyCode::Esc {
            return;
        }
        if Self::handle_per_q_nav(key, &mut fields, &mut focus) {
            self.modal = Some(Modal::CoMap { fields, focus, error: None });
            return;
        }
        match key.code {
            KeyCode::Char(c)
                if !ctrl
                    && fields[focus].len() < 10
                    && (c.is_ascii_alphanumeric() || c == '-' || c == '_') =>
            {
                fields[focus].push(c.to_ascii_uppercase());
                self.modal = Some(Modal::CoMap { fields, focus, error: None });
            }
            KeyCode::Enter => {
                let mut vals = Vec::with_capacity(nq);
                for (q, raw) in fields.iter().enumerate() {
                    match db::normalize_co(raw) {
                        Ok(v) => vals.push(v),
                        Err(msg) => {
                            self.modal = Some(Modal::CoMap {
                                fields,
                                focus: q,
                                error: Some(format!("Q{}: {msg}", q + 1)),
                            });
                            return;
                        }
                    }
                }
                if let Some(g) = self.grid.as_mut() {
                    if let Some(id) = g.id {
                        if let Err(e) = db::set_co_map(&self.conn, id, &vals) {
                            return self.err(format!("Could not save to the database: {e}"));
                        }
                    }
                    g.co_map = vals.clone();
                }
                self.status = Some((
                    if vals.iter().all(|c| c.is_none()) {
                        "Cleared CO mapping.".into()
                    } else {
                        "Saved CO mapping per question.".into()
                    },
                    true,
                ));
            }
            _ => self.modal = Some(Modal::CoMap { fields, focus, error: None }),
        }
    }

    pub(super) fn open_co_target_modal(&mut self) {
        let initial = match &self.attain_mode {
            AttainMode::Combined { group, .. } => db::fmt(group.co_target),
            AttainMode::Assessment => self.grid.as_ref().map(|g| db::fmt(g.co_target)).unwrap_or_else(|| "50".into()),
        };
        self.modal = Some(Modal::CoTargetInput(initial, None));
    }

    pub(super) fn apply_co_target(&mut self, val: f64) {
        match &mut self.attain_mode {
            AttainMode::Combined { group, return_to, .. } => {
                let gid = group.id;
                let ret = *return_to;
                if let Err(e) = db::set_group_co_target(&self.conn, gid, val) {
                    return self.err(format!("Could not save to the database: {e}"));
                }
                if let Ok(Some((g_new, assessments, report))) = compute_batch_co_report(&self.conn, gid) {
                    self.attain_mode = AttainMode::Combined {
                        group: g_new,
                        assessments,
                        report,
                        return_to: ret,
                    };
                }
            }
            AttainMode::Assessment => {
                if let Some(g) = self.grid.as_mut() {
                    if let Some(id) = g.id {
                        if let Err(e) = db::set_co_target(&self.conn, id, val) {
                            return self.err(format!("Could not save to the database: {e}"));
                        }
                    }
                    g.co_target = val;
                }
            }
        }
        self.status = Some((format!("CO attainment target set to â‰¥ {}%.", db::fmt(val)), true));
    }

    pub(super) fn key_co_target_modal(&mut self, key: KeyEvent, mut buf: String, _err: Option<String>) {
        match key.code {
            KeyCode::Esc => {}
            KeyCode::Backspace => {
                buf.pop();
                self.modal = Some(Modal::CoTargetInput(buf, None));
            }
            KeyCode::Delete => {
                buf.clear();
                self.modal = Some(Modal::CoTargetInput(buf, None));
            }
            KeyCode::Char(c) if buf.len() < 6 && (c.is_ascii_digit() || (c == '.' && !buf.contains('.'))) => {
                buf.push(c);
                self.modal = Some(Modal::CoTargetInput(buf, None));
            }
            KeyCode::Enter => {
                let val = match buf.trim().parse::<f64>() {
                    Ok(v) if v.is_finite() && (1.0..=100.0).contains(&v) => v,
                    _ => {
                        self.modal = Some(Modal::CoTargetInput(
                            buf,
                            Some("Enter a target percentage between 1 and 100.".into()),
                        ));
                        return;
                    }
                };
                self.apply_co_target(val);
            }
            _ => self.modal = Some(Modal::CoTargetInput(buf, None)),
        }
    }

    pub(super) fn adjust_co_target(&mut self, delta: f64) {
        let cur = match &self.attain_mode {
            AttainMode::Combined { group, .. } => group.co_target,
            AttainMode::Assessment => self.grid.as_ref().map(|g| g.co_target).unwrap_or(50.0),
        };
        let next = ((cur + delta).round()).clamp(5.0, 100.0);
        if (next - cur).abs() < 1e-6 {
            return;
        }
        self.apply_co_target(next);
    }
}
