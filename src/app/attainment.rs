use ratatui::crossterm::event::{KeyCode, KeyEvent};
use super::*;
impl App {
    pub(super) fn open_batch_attainment(&mut self, group_id: i64, return_to: Screen) {
        match compute_batch_co_report(&self.conn, group_id) {
            Ok(Some((group, assessments, report))) => {
                self.attain_sel = 0;
                self.attain_mode = AttainMode::Combined { group, assessments, report, return_to };
                self.screen = Screen::Attainment;
            }
            Ok(None) => self.open_list(),
            Err(e) => self.err(format!("Could not compute CO attainment: {e}")),
        }
    }

    /// Number of rows in the CO attainment table.
    pub(super) fn attain_rows(&self) -> usize {
        match &self.attain_mode {
            AttainMode::Combined { report, .. } => report.stats.len(),
            AttainMode::Assessment => self.grid.as_ref().map(|g| g.co_report().stats.len()).unwrap_or(0),
        }
    }

    pub(super) fn key_attainment(&mut self, key: KeyEvent) {
        let is_combined = matches!(self.attain_mode, AttainMode::Combined { .. });
        if !is_combined && self.grid.is_none() {
            self.screen = Screen::Menu;
            return;
        }
        let n_cos = self.attain_rows();
        match key.code {
            KeyCode::Esc | KeyCode::Char('q' | 'Q') => match &self.attain_mode {
                AttainMode::Combined { group, return_to, .. } => {
                    let gid = group.id;
                    let ret = *return_to;
                    self.attain_mode = AttainMode::Assessment;
                    match ret {
                        Screen::Consolidated => self.open_consolidated(gid),
                        _ => self.open_batch(gid),
                    }
                }
                AttainMode::Assessment => self.screen = Screen::View,
            },
            KeyCode::Up | KeyCode::Char('k') => self.attain_sel = self.attain_sel.saturating_sub(1),
            KeyCode::Down | KeyCode::Char('j') => {
                if n_cos > 0 {
                    self.attain_sel = (self.attain_sel + 1).min(n_cos - 1);
                }
            }
            KeyCode::Char('g') | KeyCode::Home => self.attain_sel = 0,
            KeyCode::Char('G') | KeyCode::End => self.attain_sel = n_cos.saturating_sub(1),
            KeyCode::PageUp => self.attain_sel = self.attain_sel.saturating_sub(10),
            KeyCode::PageDown => self.attain_sel = (self.attain_sel + 10).min(n_cos.saturating_sub(1)),
            KeyCode::Left | KeyCode::Char('-') => self.adjust_co_target(-5.0),
            KeyCode::Right | KeyCode::Char('+' | '=') => self.adjust_co_target(5.0),
            KeyCode::Char('t' | 'T' | 'p' | 'P') => self.open_co_target_modal(),
            KeyCode::Char('c' | 'C') if !is_combined => self.open_co_modal(),
            KeyCode::Char('m' | 'M') if !is_combined => self.open_max_modal(),
            KeyCode::Char('x' | 'X') => {
                self.modal = Some(Modal::ExportMenu {
                    title: " Export CO Attainment ".into(),
                    items: vec![
                        ExportItem {
                            label: "CO Attainment — CSV",
                            desc: ".csv",
                            action: ExportAction::CurrentCo { format: ExportFormat::Csv },
                        },
                        ExportItem {
                            label: "CO Attainment — Typst",
                            desc: ".typ (+ .pdf)",
                            action: ExportAction::CurrentCo { format: ExportFormat::Typst },
                        },
                        ExportItem {
                            label: "CO Attainment — JSON",
                            desc: ".json",
                            action: ExportAction::CurrentCo { format: ExportFormat::Json },
                        },
                        ExportItem {
                            label: "CO Attainment — Excel",
                            desc: ".xlsx",
                            action: ExportAction::CurrentCo { format: ExportFormat::Xlsx },
                        },
                    ],
                    sel: 0,
                });
            }
            _ => {}
        }
    }
}
