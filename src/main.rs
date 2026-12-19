mod app;
mod db;
mod ui;

use ratatui::crossterm::event::{self, Event, KeyEventKind};
use ratatui::DefaultTerminal;
use std::error::Error;

fn run(terminal: &mut DefaultTerminal, app: &mut app::App) -> Result<(), Box<dyn Error>> {
    while !app.quit {
        terminal.draw(|f| ui::draw(f, app))?;
        // Windows also reports key releases; only react to presses.
        if let Event::Key(key) = event::read()? {
            if key.kind == KeyEventKind::Press {
                app.on_key(key);
            }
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
    let mut app = app::App::new(conn);
    let mut terminal = ratatui::init();
    ui::init_theme();
    let res = run(&mut terminal, &mut app);
    ratatui::restore();
    if let Err(e) = res {
        eprintln!("Error: {e}");
        std::process::exit(1);
    }
}
