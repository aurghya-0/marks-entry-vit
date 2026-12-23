use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use super::*;

impl App {
    /// Opens the searchable command palette for the current screen.
    pub(super) fn open_palette(&mut self) {
        let commands = self.palette_commands();
        let filtered = (0..commands.len()).collect();
        self.modal = Some(Modal::CommandPalette {
            input: String::new(),
            sel: 0,
            commands,
            filtered,
        });
    }

    pub(super) fn key_palette(
        &mut self,
        key: KeyEvent,
        mut input: String,
        mut sel: usize,
        commands: Vec<PaletteCommand>,
        filtered: Vec<usize>,
    ) {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        match key.code {
            KeyCode::Esc => return,
            KeyCode::Up => sel = sel.saturating_sub(1),
            KeyCode::Down => sel = (sel + 1).min(filtered.len().saturating_sub(1)),
            KeyCode::Backspace => {
                input.pop();
                sel = 0;
            }
            KeyCode::Delete => {
                input.clear();
                sel = 0;
            }
            KeyCode::Char(c) if !ctrl && !c.is_control() => {
                input.push(c);
                sel = 0;
            }
            KeyCode::Enter => {
                if let Some(&idx) = filtered.get(sel) {
                    let keys = commands[idx].keys.clone();
                    self.modal = None;
                    for (code, mods) in keys {
                        self.on_key(KeyEvent::new(code, mods));
                    }
                    return;
                }
            }
            _ => {}
        }
        let filtered = palette_filter(&commands, &input);
        sel = if filtered.is_empty() { 0 } else { sel.min(filtered.len() - 1) };
        self.modal = Some(Modal::CommandPalette { input, sel, commands, filtered });
    }

    /// Actions available from the palette on the current screen.
    fn palette_commands(&self) -> Vec<PaletteCommand> {
        use KeyCode::{Char, Enter, Esc};
        let none = KeyModifiers::NONE;
        let ctrl = KeyModifiers::CONTROL;
        let mut v: Vec<PaletteCommand> = Vec::new();
        let mut add = |label: &str, hint: &str, keys: &[(KeyCode, KeyModifiers)]| {
            v.push(PaletteCommand { label: label.into(), hint: hint.into(), keys: keys.to_vec() });
        };
        match self.screen {
            Screen::Menu => {
                add("New entry", "create a batch", &[(Char('n'), none)]);
                add("View saved batches", "open the batch list", &[(Char('v'), none)]);
                add("Marks query", "search across marks", &[(Char('m'), none)]);
                add("Student marksheet", "look up one student", &[(Char('s'), none)]);
                add("Next theme", "cycle color themes", &[(Char('t'), none)]);
                add("Quit", "exit the app", &[(Char('q'), none)]);
            }
            Screen::List => {
                add("Open selected batch", "", &[(Enter, none)]);
                add("Consolidated marks", "", &[(Char('c'), none)]);
                add("Marks query", "", &[(Char('/'), none)]);
                add("Manage batch", "roster, sections, subjects, groups, students", &[(Char('u'), none)]);
                add("Export", "", &[(Char('x'), none)]);
                add("Delete batch", "", &[(Char('d'), none)]);
                add("Back", "", &[(Esc, none)]);
            }
            Screen::Batch => {
                add("Open selected assessment", "", &[(Enter, none)]);
                add("New assessment", "", &[(Char('n'), none)]);
                add("Consolidated marks", "", &[(Char('c'), none)]);
                add("CO attainment", "", &[(Char('a'), none)]);
                add("Manage batch", "", &[(Char('u'), none)]);
                add("Export", "", &[(Char('x'), none)]);
                add("Delete selected assessment", "", &[(Char('d'), none)]);
                add("Back to batches", "", &[(Esc, none)]);
            }
            Screen::View => {
                add("Edit marks", "", &[(Enter, none)]);
                add("Student marksheet", "", &[(Char('s'), none)]);
                add("Exam info", "name, subject, type, date, sections", &[(Char('e'), none)]);
                add("Exam settings", "max marks, weight, pass, CO map", &[(Char('m'), none)]);
                add("CO attainment", "", &[(Char('a'), none)]);
                add("Statistics", "", &[(Char('v'), none)]);
                add("Import roster", "", &[(Char('i'), none)]);
                add("Export", "", &[(Char('x'), none)]);
                add("Back to batch", "", &[(Esc, none)]);
            }
            Screen::Entry => {
                add("Exam settings", "max marks, weight, pass, CO map", &[(Char('m'), ctrl)]);
                add("CO mapping", "", &[(Char('o'), ctrl)]);
                add("Group mark", "fill a mark for a group", &[(Char('g'), ctrl)]);
                add("Next empty mark", "jump to the next unfilled cell", &[(Char('f'), ctrl)]);
                add("Fill question column", "apply one mark to every student for this question", &[(Char('l'), ctrl)]);
                add("Save CSV", "", &[(Char('s'), ctrl)]);
                add("Add row", "", &[(Char('n'), ctrl)]);
                add("Delete row", "", &[(Char('d'), ctrl)]);
                add("Next section", "", &[(Char(']'), none)]);
                add("Previous section", "", &[(Char('['), none)]);
                add("Back to details", "", &[(Esc, none)]);
            }
            Screen::Consolidated => {
                add("Sort by roll", "", &[(Char('r'), none)]);
                add("Sort by total (average subject %)", "", &[(Char('t'), none)]);
                add("Filter by subject", "", &[(Char('f'), none)]);
                add("Pass threshold", "", &[(Char('p'), none)]);
                add("CO attainment", "", &[(Char('a'), none)]);
                add("Statistics", "", &[(Char('v'), none)]);
                add("Export", "", &[(Char('x'), none)]);
                add("Back to batch", "", &[(Esc, none)]);
            }
            Screen::Query => {
                add("Open selected record", "", &[(Enter, none)]);
                add("Student marksheet", "", &[(Char('s'), none)]);
                add("Export", "", &[(Char('x'), ctrl)]);
                add("Reset filters", "", &[(Char('r'), ctrl)]);
                add("Back", "", &[(Esc, none)]);
            }
            Screen::Attainment => {
                add("Change target %", "", &[(Char('t'), none)]);
                add("Export", "", &[(Char('x'), none)]);
                add("Back", "", &[(Esc, none)]);
            }
            Screen::Student => {
                add("Export marksheet", "", &[(Char('x'), none)]);
                add("Back", "", &[(Esc, none)]);
            }
            Screen::Stats => add("Back", "", &[(Esc, none)]),
            Screen::Setup => {}
        }
        if self.screen != Screen::Setup {
            add("Show help", "all shortcuts for this screen", &[(Char('?'), none)]);
        }
        v
    }

    /// `:` opens the palette everywhere except text fields; `/` only where it is not
    /// already a shortcut.
    pub(super) fn palette_trigger(&self, code: KeyCode) -> bool {
        if self.modal.is_some() || self.details.is_some() {
            return false;
        }
        match code {
            KeyCode::Char(':') => match self.screen {
                Screen::Setup => false,
                Screen::Query => !matches!(self.query.focus, 0 | 3 | 4),
                Screen::Student => !self.student_view.typing_lookup,
                _ => true,
            },
            KeyCode::Char('/') => matches!(
                self.screen,
                Screen::Entry | Screen::Batch | Screen::Consolidated | Screen::Attainment | Screen::Stats
            ),
            _ => false,
        }
    }
}

fn palette_filter(commands: &[PaletteCommand], input: &str) -> Vec<usize> {
    let terms: Vec<String> = input
        .split_whitespace()
        .map(|t| t.to_ascii_lowercase())
        .collect();
    commands
        .iter()
        .enumerate()
        .filter(|(_, c)| {
            let hay = format!("{} {}", c.label, c.hint).to_ascii_lowercase();
            terms.iter().all(|t| hay.contains(t))
        })
        .map(|(i, _)| i)
        .collect()
}
