use crate::db;
use std::collections::HashSet;
use super::*;

/// Removes newlines/control chars from pasted text destined for a one-line field.
fn single_line(text: &str) -> String {
    text.chars()
        .map(|c| if matches!(c, '\r' | '\n' | '\t') { ' ' } else { c })
        .filter(|c| !c.is_control())
        .collect()
}

/// Strips matching surrounding quotes from a pasted path (e.g. Windows "Copy as path").
fn strip_quotes(s: &str) -> &str {
    let t = s.trim();
    if t.len() >= 2 {
        if let Some(inner) = t.strip_prefix('"').and_then(|x| x.strip_suffix('"')) {
            return inner.trim();
        }
        if let Some(inner) = t.strip_prefix('\'').and_then(|x| x.strip_suffix('\'')) {
            return inner.trim();
        }
    }
    t
}

fn push_digits(buf: &mut String, text: &str, max: usize) {
    for c in text.chars() {
        if buf.len() >= max {
            break;
        }
        if c.is_ascii_digit() || (c == '.' && !buf.contains('.')) {
            buf.push(c);
        }
    }
}

fn set_pasted_cell(
    g: &mut Grid,
    changes: &mut Vec<(usize, usize, String)>,
    touched: &mut HashSet<(usize, usize)>,
    ri: usize,
    c: usize,
    new_val: String,
) -> bool {
    let prev = g.cells[ri][c].clone();
    if prev == new_val {
        return false;
    }
    if touched.insert((ri, c)) {
        changes.push((ri, c, prev));
    }
    g.cells[ri][c] = new_val;
    true
}

/// Splits clipboard text into rows/cells: tabs win, otherwise comma-separated CSV.
fn parse_pasted(text: &str) -> Vec<Vec<String>> {
    let text = text.trim_end_matches(['\r', '\n']);
    if text.is_empty() {
        return Vec::new();
    }
    let delimiter = if text.contains('\t') { b'\t' } else { b',' };
    let mut rdr = csv::ReaderBuilder::new()
        .has_headers(false)
        .flexible(true)
        .delimiter(delimiter)
        .from_reader(text.as_bytes());
    rdr.records()
        .flatten()
        .map(|rec| rec.iter().map(|s| s.trim().to_string()).collect())
        .collect()
}

impl App {
    /// Handles bracketed paste (`Event::Paste`) for text fields and the marks grid.
    pub fn on_paste(&mut self, text: String) {
        if self.details.is_some() {
            self.paste_details(&text);
            return;
        }
        if self.modal.is_some() {
            self.paste_modal(&text);
            return;
        }
        match self.screen {
            Screen::Setup => self.paste_setup(&text),
            Screen::Entry => self.paste_grid(&text),
            Screen::Query => self.paste_query(&text),
            Screen::Student => self.paste_student(&text),
            _ => {}
        }
    }

    fn paste_setup(&mut self, text: &str) {
        let clean = single_line(text);
        let s = &mut self.setup;
        s.error = None;
        match s.focus {
            0 => {
                for c in clean.chars() {
                    if s.fields[0].chars().count() >= 40 {
                        break;
                    }
                    s.fields[0].push(c);
                }
            }
            1 | 2 => {
                for c in clean.chars() {
                    if s.fields[s.focus].len() < 4 && c.is_ascii_digit() {
                        s.fields[s.focus].push(c);
                    }
                }
            }
            3 => {
                if clean.to_ascii_lowercase().contains('y') {
                    s.fields[3] = "y".into();
                } else if clean.to_ascii_lowercase().contains('n') {
                    s.fields[3].clear();
                }
            }
            4 => {
                let f = &mut s.fields[4];
                push_digits(f, &clean, 8);
            }
            _ => {
                for c in strip_quotes(&clean).chars() {
                    if s.fields[5].chars().count() >= 240 {
                        break;
                    }
                    s.fields[5].push(c);
                }
            }
        }
    }

    fn paste_query(&mut self, text: &str) {
        let clean = single_line(text);
        match self.query.focus {
            0 => {
                for c in clean.chars() {
                    if self.query.search.chars().count() >= 40 {
                        break;
                    }
                    self.query.search.push(c);
                }
                self.query.apply_filter();
            }
            3 => {
                let f = &mut self.query.min_total;
                push_digits(f, &clean, 8);
                self.query.apply_filter();
            }
            4 => {
                let f = &mut self.query.max_total;
                push_digits(f, &clean, 8);
                self.query.apply_filter();
            }
            _ => {}
        }
    }

    fn paste_student(&mut self, text: &str) {
        if !self.student_view.typing_lookup {
            return;
        }
        let clean = single_line(text);
        for c in clean.chars() {
            if self.student_view.lookup.chars().count() >= 40 {
                break;
            }
            self.student_view.lookup.push(c);
        }
    }

    fn paste_details(&mut self, text: &str) {
        let Some(d) = self.details.as_mut() else { return };
        let clean = single_line(text);
        let limit = match d.focus {
            0 => 60,
            1 => 40,
            3 => 20,
            4 | 5 => 8,
            6 => 60,
            _ => 20,
        };
        let f = &mut d.fields[d.focus];
        for c in clean.trim().chars() {
            if f.chars().count() >= limit {
                break;
            }
            f.push(c);
        }
        d.error = None;
    }

    fn paste_modal(&mut self, text: &str) {
        let clean = single_line(text);
        let trimmed = strip_quotes(&clean).to_string();
        match self.modal.take() {
            Some(Modal::ImportInput(id, mut buf, _)) => {
                for c in trimmed.chars() {
                    if buf.chars().count() >= 240 {
                        break;
                    }
                    buf.push(c);
                }
                self.modal = Some(Modal::ImportInput(id, buf, None));
            }
            Some(Modal::ImportGroupInput(id, mut buf, _)) => {
                for c in trimmed.chars() {
                    if buf.chars().count() >= 240 {
                        break;
                    }
                    buf.push(c);
                }
                self.modal = Some(Modal::ImportGroupInput(id, buf, None));
            }
            Some(Modal::PassInput(mut buf, _)) => {
                push_digits(&mut buf, &clean, 8);
                self.modal = Some(Modal::PassInput(buf, None));
            }
            Some(Modal::CoTargetInput(mut buf, _)) => {
                push_digits(&mut buf, &clean, 6);
                self.modal = Some(Modal::CoTargetInput(buf, None));
            }
            Some(Modal::GroupMark { group_number, question, mut value, .. }) => {
                push_digits(&mut value, &clean, 8);
                self.modal = Some(Modal::GroupMark { group_number, question, value, error: None });
            }
            Some(Modal::FillColumn { question, mut value, .. }) => {
                push_digits(&mut value, &clean, 8);
                self.modal = Some(Modal::FillColumn { question, value, error: None });
            }
            Some(Modal::StudentInput { group_id, batch_name, edit_roll, mut fields, focus, .. }) => {
                if !(edit_roll.is_some() && focus == 0) {
                    let limit = if focus == 2 { 40 } else { 20 };
                    for c in clean.chars() {
                        if fields[focus].chars().count() >= limit {
                            break;
                        }
                        fields[focus].push(c);
                    }
                }
                self.modal = Some(Modal::StudentInput { group_id, batch_name, edit_roll, fields, focus, error: None });
            }
            Some(Modal::SectionInput { group_id, batch_name, edit_id, mut fields, focus, .. }) => {
                let limit = if focus == 0 { 16 } else { 20 };
                for c in clean.chars() {
                    if fields[focus].chars().count() >= limit {
                        break;
                    }
                    fields[focus].push(c);
                }
                self.modal = Some(Modal::SectionInput { group_id, batch_name, edit_id, fields, focus, error: None });
            }
            Some(Modal::SubjectInput { group_id, batch_name, edit_id, mut fields, focus, .. }) => {
                let limit = if focus == 0 { 60 } else { 16 };
                for c in clean.chars() {
                    if fields[focus].chars().count() >= limit {
                        break;
                    }
                    fields[focus].push(c);
                }
                self.modal = Some(Modal::SubjectInput { group_id, batch_name, edit_id, fields, focus, error: None });
            }
            Some(Modal::ProjectGroupInput { group_id, batch_name, edit_number, mut fields, focus, .. }) => {
                let limit = if focus == 0 { 8 } else { 60 };
                for c in clean.chars() {
                    if fields[focus].chars().count() >= limit {
                        break;
                    }
                    fields[focus].push(c);
                }
                self.modal = Some(Modal::ProjectGroupInput {
                    group_id,
                    batch_name,
                    edit_number,
                    fields,
                    focus,
                    error: None,
                });
            }
            Some(Modal::StudentList { group_id, batch_name, students, sel, mut filter, filtering }) => {
                if filtering {
                    for c in clean.chars() {
                        if filter.chars().count() >= 40 {
                            break;
                        }
                        filter.push(c);
                    }
                    self.modal = Some(Modal::StudentList {
                        group_id,
                        batch_name,
                        students,
                        sel: 0,
                        filter,
                        filtering,
                    });
                } else {
                    self.modal = Some(Modal::StudentList { group_id, batch_name, students, sel, filter, filtering });
                }
            }
            Some(Modal::GroupAssign {
                group_id,
                batch_name,
                group_number,
                students,
                current,
                marked,
                sel,
                mut filter,
                filtering,
            }) => {
                if filtering {
                    for c in clean.chars() {
                        if filter.chars().count() >= 40 {
                            break;
                        }
                        filter.push(c);
                    }
                    self.modal = Some(Modal::GroupAssign {
                        group_id,
                        batch_name,
                        group_number,
                        students,
                        current,
                        marked,
                        sel: 0,
                        filter,
                        filtering,
                    });
                } else {
                    self.modal = Some(Modal::GroupAssign {
                        group_id,
                        batch_name,
                        group_number,
                        students,
                        current,
                        marked,
                        sel,
                        filter,
                        filtering,
                    });
                }
            }
            Some(Modal::ProfileInput { group_id, batch_name, edit_id, mut fields, focus, .. }) => {
                let limit = match focus {
                    0 => 40,
                    1 => 120,
                    _ => 8,
                };
                for c in clean.chars() {
                    if fields[focus].chars().count() >= limit {
                        break;
                    }
                    fields[focus].push(c);
                }
                self.modal = Some(Modal::ProfileInput { group_id, batch_name, edit_id, fields, focus, error: None });
            }
            Some(other) => self.modal = Some(other),
            None => {}
        }
    }

    /// Pastes a tab/newline-delimited block into the marks grid at the cursor.
    fn paste_grid(&mut self, text: &str) {
        if let Some(g) = self.grid.as_mut() {
            g.flush_cell_edit();
        }
        self.commit_current();
        let parsed = parse_pasted(text);
        if parsed.is_empty() {
            return;
        }
        let Some(g) = self.grid.as_ref() else { return };
        let (start_row, start_col) = (g.row, g.col);

        let mut changes: Vec<(usize, usize, String)> = Vec::new();
        let mut touched: HashSet<(usize, usize)> = HashSet::new();
        let mut commits: Vec<(usize, usize)> = Vec::new();
        let mut absent_updates: Vec<(usize, bool)> = Vec::new();
        let mut invalid = 0usize;
        let mut ignored = 0usize;

        {
            let Some(g) = self.grid.as_mut() else { return };
            let order_len = g.order.len();
            let ncols = g.ncols();
            let nq = g.nq;
            let sec_col = g.section_col();
            let group_col = g.group_col();

            for (r_off, vals) in parsed.iter().enumerate() {
                let di = start_row + r_off;
                if di >= order_len {
                    invalid += vals.len();
                    continue;
                }
                let ri = g.order[di];
                let row_absent = vals.iter().enumerate().any(|(c_off, val)| {
                    let c = start_col + c_off;
                    c < ncols && g.is_mark_col(c) && val.eq_ignore_ascii_case("a")
                });
                let was_absent = g.is_absent(ri);
                if row_absent {
                    if !was_absent {
                        for q in 1..=nq {
                            set_pasted_cell(g, &mut changes, &mut touched, ri, q, ABSENT.to_string());
                        }
                        absent_updates.push((ri, true));
                    }
                } else if was_absent {
                    for q in 1..=nq {
                        set_pasted_cell(g, &mut changes, &mut touched, ri, q, String::new());
                    }
                    absent_updates.push((ri, false));
                }
                for (c_off, val) in vals.iter().enumerate() {
                    let c = start_col + c_off;
                    if c >= ncols {
                        invalid += 1;
                        continue;
                    }
                    if Some(c) == sec_col {
                        ignored += 1;
                        continue;
                    }
                    if row_absent && g.is_mark_col(c) {
                        continue;
                    }
                    let new_val = if c == 0 {
                        if val.chars().count() > 20 || val.chars().any(char::is_control) {
                            invalid += 1;
                            continue;
                        }
                        val.clone()
                    } else if g.is_mark_col(c) {
                        if val.is_empty() {
                            String::new()
                        } else {
                            let Ok(v) = val.parse::<f64>() else {
                                invalid += 1;
                                continue;
                            };
                            if !v.is_finite() || v < 0.0 {
                                invalid += 1;
                                continue;
                            }
                            if g.max_for(c - 1).is_some_and(|m| v > m) {
                                invalid += 1;
                                continue;
                            }
                            val.clone()
                        }
                    } else if Some(c) == group_col {
                        if val.chars().count() > 8 || val.chars().any(char::is_control) {
                            invalid += 1;
                            continue;
                        }
                        val.clone()
                    } else {
                        ignored += 1;
                        continue;
                    };
                    if set_pasted_cell(g, &mut changes, &mut touched, ri, c, new_val) || was_absent || row_absent {
                        commits.push((ri, c));
                    }
                }
            }
            if !changes.is_empty() {
                g.push_undo(UndoOp::Paste { changes: std::mem::take(&mut changes) });
            }
        }
        let changed_count = touched.len();
        let id = self.grid.as_ref().and_then(|g| g.id);
        if let Some(id) = id {
            for (ri, absent) in &absent_updates {
                if let Err(e) = db::set_absent(&self.conn, id, *ri, *absent) {
                    self.err(format!("Could not save the pasted absent rows: {e}"));
                    return;
                }
            }
        }
        // Deduplicate commits while keeping order.
        let mut seen = HashSet::new();
        for (r, c) in commits {
            if !seen.insert((r, c)) {
                continue;
            }
            let newly_absent = absent_updates.iter().any(|(row, abs)| *row == r && *abs);
            let is_mark = self.grid.as_ref().is_some_and(|g| g.is_mark_col(c));
            if newly_absent && is_mark {
                continue;
            }
            self.commit_cell(r, c);
        }
        if changed_count == 0 {
            self.set_status("Pasted — no cells changed.", invalid == 0);
        } else {
            let mut msg = format!("Pasted {changed_count} cell(s)");
            if invalid > 0 {
                msg.push_str(&format!(", skipped {invalid} invalid"));
            }
            if ignored > 0 {
                msg.push_str(&format!(", ignored {ignored} read-only"));
            }
            let dup_rows = self
                .grid
                .as_ref()
                .map(|g| (0..g.cells.len()).filter(|&r| g.duplicate_of(r).is_some()).count())
                .unwrap_or(0);
            if dup_rows > 0 {
                msg.push_str(&format!(", {dup_rows} duplicate roll row(s) flagged"));
            }
            self.set_status(format!("{msg}."), invalid == 0 && dup_rows == 0);
        }
    }
}
