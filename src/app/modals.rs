use crate::db;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use super::*;
impl App {
    pub(super) fn key_add_assessment_modal(
        &mut self,
        key: KeyEvent,
        group_id: i64,
        default_students: usize,
        has_roster: bool,
        mut fields: [String; 8],
        mut focus: usize,
        _err: Option<String>,
    ) {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        match key.code {
            KeyCode::Esc => {}
            KeyCode::Tab | KeyCode::Down => {
                focus = (focus + 1) % 8;
                self.modal = Some(Modal::AddAssessment { group_id, default_students, has_roster, fields, focus, error: None });
            }
            KeyCode::BackTab | KeyCode::Up => {
                focus = (focus + 7) % 8;
                self.modal = Some(Modal::AddAssessment { group_id, default_students, has_roster, fields, focus, error: None });
            }
            KeyCode::Backspace => {
                if matches!(focus, 2 | 5 | 6) {
                    fields[focus].clear();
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
                    1 => {
                        if f.chars().count() < 40 {
                            f.push(c);
                        }
                    }
                    2 => match c {
                        't' | 'T' => *f = "Theory".into(),
                        'p' | 'P' => *f = "Practical".into(),
                        ' ' => {
                            *f = db::ExamType::parse(f).unwrap_or_default().toggle().label().into();
                        }
                        _ => {}
                    },
                    3 | 4 => {
                        if c.is_ascii_digit() && f.len() < 4 {
                            f.push(c);
                        }
                    }
                    5 => {
                        if f.len() < 8 && (c.is_ascii_digit() || (c == '.' && !f.contains('.'))) {
                            f.push(c);
                        }
                    }
                    6 => match c {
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
                    _ => {
                        if f.chars().count() < 120
                            && (c.is_alphanumeric() || matches!(c, ' ' | ',' | '-' | '_' | '*'))
                        {
                            f.push(c);
                        }
                    },
                }
                self.modal = Some(Modal::AddAssessment { group_id, default_students, has_roster, fields, focus, error: None });
            }
            KeyCode::Enter => {
                if focus < 7 && fields[0].trim().is_empty() {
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
                if focus < 7 {
                    focus += 1;
                    self.modal = Some(Modal::AddAssessment { group_id, default_students, has_roster, fields, focus, error: None });
                    return;
                }
                let exam_name = fields[0].trim().to_string();
                let subject = fields[1].trim().to_string();
                let exam_type = db::ExamType::parse(&fields[2]).unwrap_or_default();
                let questions = fields[3].trim().parse::<usize>().unwrap_or(0);
                let students_override = if fields[4].trim().is_empty() {
                    Ok(None)
                } else {
                    match fields[4].trim().parse::<usize>() {
                        Ok(n) if (1..=1000).contains(&n) => Ok(Some(n)),
                        _ => Err(()),
                    }
                };
                let weight_marks = if fields[5].trim().is_empty() {
                    Ok(None)
                } else {
                    match fields[5].trim().parse::<f64>() {
                        Ok(v) if v > 0.0 && v.is_finite() => Ok(Some(v)),
                        _ => Err(()),
                    }
                };
                let want_per_q_max = fields[6] == "y";
                let sections = db::load_sections(&self.conn, group_id).unwrap_or_default();
                let section_result = super::details::parse_section_field(fields[7].trim(), &sections);
                let problem = if exam_name.is_empty() {
                    Some((0, "Enter an assessment name (e.g. Mid Sem, Practicals).".into()))
                } else if !(1..=50).contains(&questions) {
                    Some((3, "Questions must be between 1 and 50.".into()))
                } else if students_override.is_err() {
                    Some((4, "Students must be 1–1000 or blank (uses batch roster).".into()))
                } else if weight_marks.is_err() {
                    Some((5, "Weight/scale marks must be positive or blank.".into()))
                } else if let Err(msg) = &section_result {
                    Some((7, msg.clone()))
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
                        if let Err(e) = db::set_exam_meta(&self.conn, id, &subject, exam_type) {
                            return self.err(format!("Created assessment, but could not save its subject/type: {e}"));
                        }
                        let section_ids = section_result.unwrap_or_default();
                        if !section_ids.is_empty() {
                            if let Err(e) = db::set_exam_details(&self.conn, id, "", "", "", &section_ids) {
                                let _ = db::delete(&self.conn, id);
                                return self.err(format!("Could not save the section selection: {e}"));
                            }
                            match db::apply_section_selection(&self.conn, id, &section_ids) {
                                Ok(Some(_)) => {}
                                Ok(None) => {
                                    let _ = db::delete(&self.conn, id);
                                    return self.err("No students fall in the chosen sections.".into());
                                }
                                Err(e) => {
                                    let _ = db::delete(&self.conn, id);
                                    return self.err(format!("Could not limit the assessment to sections: {e}"));
                                }
                            }
                        }
                        if let Ok(Some(mut g)) = Grid::load(&self.conn, id) {
                            // If roll numbers are already pre-filled from batch, start cursor on Q1.
                            if g.cells.first().is_some_and(|r| !r[0].trim().is_empty()) {
                                g.col = 1.min(g.ncols().saturating_sub(1));
                            }
                            self.grid = Some(g);
                            self.screen = Screen::Entry;
                            let subj = if subject.is_empty() { String::new() } else { format!(" · {subject}") };
                            self.status = Some((
                                format!("Created {} assessment \"{exam_name}\"{subj} with shared roster.", exam_type.label()),
                                true,
                            ));
                            if want_per_q_max {
                                self.open_exam_settings(0);
                            }
                        }
                    }
                    Err(e) => self.err(format!("Could not create assessment: {e}")),
                }
            }
            _ => self.modal = Some(Modal::AddAssessment { group_id, default_students, has_roster, fields, focus, error: None }),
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

    // ---- unified exam settings panel (max marks, weight, pass, CO map) ----

    pub(super) fn open_exam_settings(&mut self, tab: usize) {
        let Some(g) = self.grid.as_ref() else { return };
        let max_fields = (0..g.nq)
            .map(|q| g.max_for(q).map(db::fmt).unwrap_or_default())
            .collect();
        let co_fields = (0..g.nq)
            .map(|q| g.co_for(q).unwrap_or("").to_string())
            .collect();
        let focus = g.col.saturating_sub(1).min(g.nq.saturating_sub(1));
        self.modal = Some(Modal::ExamSettings(Box::new(ExamSettingsState {
            tab,
            max_fields,
            co_fields,
            weight: g.weight_marks.map(db::fmt).unwrap_or_default(),
            pass: g.pass_marks.map(db::fmt).unwrap_or_default(),
            focus,
            error: None,
        })));
    }

    pub(super) fn key_exam_settings(&mut self, key: KeyEvent, mut s: Box<ExamSettingsState>) {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        let nq = self.grid.as_ref().map(|g| g.nq).unwrap_or(0).max(1);
        s.focus = s.focus.min(nq - 1);
        let reopen = |this: &mut Self, s: Box<ExamSettingsState>| {
            this.modal = Some(Modal::ExamSettings(s));
        };
        match key.code {
            KeyCode::Esc => {}
            KeyCode::Tab => {
                if matches!(s.tab, 0 | 3) {
                    s.focus = (s.focus + 1).min(nq - 1);
                } else {
                    s.tab = (s.tab + 1) % 4;
                }
                s.error = None;
                reopen(self, s);
            }
            KeyCode::BackTab => {
                if matches!(s.tab, 0 | 3) {
                    s.focus = s.focus.saturating_sub(1);
                } else {
                    s.tab = (s.tab + 3) % 4;
                }
                s.error = None;
                reopen(self, s);
            }
            KeyCode::Left => {
                s.tab = (s.tab + 3) % 4;
                s.error = None;
                reopen(self, s);
            }
            KeyCode::Right => {
                s.tab = (s.tab + 1) % 4;
                s.error = None;
                reopen(self, s);
            }
            KeyCode::Up => {
                if matches!(s.tab, 0 | 3) {
                    s.focus = s.focus.saturating_sub(1);
                }
                reopen(self, s);
            }
            KeyCode::Down => {
                if matches!(s.tab, 0 | 3) {
                    s.focus = (s.focus + 1).min(nq - 1);
                }
                reopen(self, s);
            }
            KeyCode::PageUp => {
                if matches!(s.tab, 0 | 3) {
                    s.focus = s.focus.saturating_sub(5);
                }
                reopen(self, s);
            }
            KeyCode::PageDown => {
                if matches!(s.tab, 0 | 3) {
                    s.focus = (s.focus + 5).min(nq - 1);
                }
                reopen(self, s);
            }
            KeyCode::Backspace | KeyCode::Delete => {
                let clear = key.code == KeyCode::Delete;
                match s.tab {
                    0 => {
                        if clear {
                            s.max_fields[s.focus].clear();
                        } else {
                            s.max_fields[s.focus].pop();
                        }
                    }
                    1 => {
                        if clear {
                            s.weight.clear();
                        } else {
                            s.weight.pop();
                        }
                    }
                    2 => {
                        if clear {
                            s.pass.clear();
                        } else {
                            s.pass.pop();
                        }
                    }
                    _ => {
                        if clear {
                            s.co_fields[s.focus].clear();
                        } else {
                            s.co_fields[s.focus].pop();
                        }
                    }
                }
                s.error = None;
                reopen(self, s);
            }
            KeyCode::Char(c) if ctrl && s.tab == 3 && (c == 'a' || c == 'A') => {
                let val = s.co_fields[s.focus].clone();
                for f in s.co_fields.iter_mut() {
                    *f = val.clone();
                }
                reopen(self, s);
            }
            KeyCode::Char(c) if !ctrl && !c.is_control() => {
                match s.tab {
                    0 => {
                        let f = &mut s.max_fields[s.focus];
                        if f.len() < 8 && (c.is_ascii_digit() || (c == '.' && !f.contains('.'))) {
                            f.push(c);
                        }
                    }
                    1 => {
                        if s.weight.len() < 8 && (c.is_ascii_digit() || (c == '.' && !s.weight.contains('.'))) {
                            s.weight.push(c);
                        }
                    }
                    2 => {
                        if s.pass.len() < 8 && (c.is_ascii_digit() || (c == '.' && !s.pass.contains('.'))) {
                            s.pass.push(c);
                        }
                    }
                    _ => {
                        let f = &mut s.co_fields[s.focus];
                        if f.len() < 10 && (c.is_ascii_alphanumeric() || c == '-' || c == '_') {
                            f.push(c.to_ascii_uppercase());
                        }
                    }
                }
                s.error = None;
                reopen(self, s);
            }
            KeyCode::Enter => {
                let mut max_vals = Vec::with_capacity(s.max_fields.len());
                for (q, raw) in s.max_fields.iter().enumerate() {
                    let t = raw.trim();
                    if t.is_empty() {
                        max_vals.push(None);
                    } else {
                        match t.parse::<f64>() {
                            Ok(v) if v > 0.0 && v.is_finite() => max_vals.push(Some(v)),
                            _ => {
                                s.tab = 0;
                                s.focus = q;
                                s.error = Some(format!("Q{}: enter a positive number or leave blank.", q + 1));
                                reopen(self, s);
                                return;
                            }
                        }
                    }
                }
                let mut co_vals = Vec::with_capacity(s.co_fields.len());
                for (q, raw) in s.co_fields.iter().enumerate() {
                    match db::normalize_co(raw) {
                        Ok(v) => co_vals.push(v),
                        Err(msg) => {
                            s.tab = 3;
                            s.focus = q;
                            s.error = Some(format!("Q{}: {msg}", q + 1));
                            reopen(self, s);
                            return;
                        }
                    }
                }
                let weight_val = if s.weight.trim().is_empty() {
                    None
                } else {
                    match s.weight.trim().parse::<f64>() {
                        Ok(v) if v > 0.0 && v.is_finite() => Some(v),
                        _ => {
                            s.tab = 1;
                            s.error = Some("Weight must be a positive number or blank.".into());
                            reopen(self, s);
                            return;
                        }
                    }
                };
                let pass_val = if s.pass.trim().is_empty() {
                    None
                } else {
                    match s.pass.trim().parse::<f64>() {
                        Ok(v) if v >= 0.0 && v.is_finite() => Some(v),
                        _ => {
                            s.tab = 2;
                            s.error = Some("Pass mark must be a non-negative number or blank.".into());
                            reopen(self, s);
                            return;
                        }
                    }
                };
                if let Some(g) = self.grid.as_mut() {
                    if let Some(id) = g.id {
                        if let Err(e) = db::set_max_marks(&self.conn, id, &max_vals) {
                            return self.err(format!("Could not save max marks: {e}"));
                        }
                        if let Err(e) = db::set_co_map(&self.conn, id, &co_vals) {
                            return self.err(format!("Could not save CO mapping: {e}"));
                        }
                        if let Err(e) = db::set_weight_marks(&self.conn, id, weight_val) {
                            return self.err(format!("Could not save weight: {e}"));
                        }
                        if let Err(e) = db::set_pass_marks(&self.conn, id, pass_val) {
                            return self.err(format!("Could not save pass mark: {e}"));
                        }
                    }
                    g.max_marks = max_vals;
                    g.co_map = co_vals;
                    g.weight_marks = weight_val;
                    g.pass_marks = pass_val;
                }
                self.modal = None;
                self.status = Some(("Saved exam settings (max, weight, pass, CO map).".into(), true));
            }
            _ => reopen(self, s),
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
        self.status = Some((format!("CO attainment target set to ≥ {}%.", db::fmt(val)), true));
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
