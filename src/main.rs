mod app;
mod db;
mod ui;

use ratatui::crossterm::event::{self, DisableMouseCapture, EnableMouseCapture, Event, KeyEventKind};
use ratatui::crossterm::execute;
use ratatui::DefaultTerminal;
use std::error::Error;

fn run(terminal: &mut DefaultTerminal, app: &mut app::App) -> Result<(), Box<dyn Error>> {
    while !app.quit {
        terminal.draw(|f| ui::draw(f, app))?;
        match event::read()? {
            // Windows also reports key releases; only react to presses.
            Event::Key(key) if key.kind == KeyEventKind::Press => app.on_key(key),
            Event::Mouse(mouse) => app.on_mouse(mouse),
            _ => {}
        }
    }
    Ok(())
}

fn main() {
    let conn = match db::open() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("Could not open database {}: {e}", db::DB_FILE);
            std::process::exit(1);
        }
    };
    let saved_theme = db::get_setting(&conn, "theme");
    let mut app = app::App::new(conn);
    let mut terminal = ratatui::init();
    let _ = execute!(std::io::stdout(), EnableMouseCapture);
    ui::init_ui(saved_theme.as_deref());
    let res = run(&mut terminal, &mut app);
    let _ = execute!(std::io::stdout(), DisableMouseCapture);
    ratatui::restore();
    if let Err(e) = res {
        eprintln!("Error: {e}");
        std::process::exit(1);
    }
}
