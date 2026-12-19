use ratatui::crossterm::event::{KeyCode, KeyEvent};
use super::*;

impl App {
    pub(super) fn open_stats(&mut self, source: StatsSource) {
        self.stats_source = source;
        self.screen = Screen::Stats;
    }

    pub(super) fn key_stats(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Esc | KeyCode::Char('q') | KeyCode::Char('v' | 'V') => match self.stats_source {
                StatsSource::Assessment if self.grid.is_some() => self.screen = Screen::View,
                StatsSource::Consolidated if self.consolidated.is_some() => {
                    self.screen = Screen::Consolidated
                }
                _ => self.open_list(),
            },
            _ => {}
        }
    }
}
