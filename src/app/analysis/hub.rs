use crate::db::{self, BatchGroupInfo, BatchInfo};
use ratatui::widgets::TableState;

pub struct BatchHubState {
    pub group: BatchGroupInfo,
    pub assessments: Vec<BatchInfo>,
    pub roster_count: usize,
    pub section_count: usize,
    pub project_group_count: usize,
    /// Selected assessment index (not the rendered row index, which includes subject headers).
    pub selected: usize,
    pub table_state: TableState,
}

impl BatchHubState {
    /// Assessment indices grouped by subject, sorted by subject name (empty subject last).
    pub fn subject_groups(&self) -> Vec<(String, Vec<usize>)> {
        let mut groups: Vec<(Option<i64>, String, Vec<usize>)> = Vec::new();
        for (i, a) in self.assessments.iter().enumerate() {
            let key = a.subject_id;
            if let Some((_, _, list)) = groups.iter_mut().find(|(k, _, _)| *k == key) {
                list.push(i);
            } else {
                groups.push((key, a.subject_label(), vec![i]));
            }
        }
        groups.sort_by(|a, b| match (a.1.trim().is_empty(), b.1.trim().is_empty()) {
            (true, true) => std::cmp::Ordering::Equal,
            (true, false) => std::cmp::Ordering::Greater,
            (false, true) => std::cmp::Ordering::Less,
            _ => db::cmp_roll(&a.1, &b.1),
        });
        groups.into_iter().map(|(_, label, list)| (label, list)).collect()
    }

    /// Assessment indices in the order they are displayed (grouped by subject).
    pub fn ordered_indices(&self) -> Vec<usize> {
        self.subject_groups().into_iter().flat_map(|(_, v)| v).collect()
    }

    /// Moves the selection by `delta` rows in display order.
    pub fn move_selection(&mut self, delta: isize) {
        let order = self.ordered_indices();
        if order.is_empty() {
            self.selected = 0;
            return;
        }
        let pos = order.iter().position(|&i| i == self.selected).unwrap_or(0);
        let next = (pos as isize + delta).clamp(0, order.len() as isize - 1) as usize;
        self.selected = order[next];
    }

    pub fn select_first(&mut self) {
        if let Some(&i) = self.ordered_indices().first() {
            self.selected = i;
        }
    }

    pub fn select_last(&mut self) {
        if let Some(&i) = self.ordered_indices().last() {
            self.selected = i;
        }
    }
}
