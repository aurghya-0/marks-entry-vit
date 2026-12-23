mod app;
mod cli;
mod db;
mod ui;

use ratatui::crossterm::event::{
    self, DisableBracketedPaste, DisableMouseCapture, EnableBracketedPaste, EnableMouseCapture, Event,
    KeyEventKind,
};
use ratatui::crossterm::execute;
use ratatui::DefaultTerminal;
use rusqlite::Connection;
use std::error::Error;
use std::time::Duration;

fn run(terminal: &mut DefaultTerminal, app: &mut app::App) -> Result<(), Box<dyn Error>> {
    while !app.quit {
        terminal.draw(|f| ui::draw(f, app))?;
        // Wait for input, also waking periodically to expire a success message.
        loop {
            if event::poll(Duration::from_millis(200))? {
                match event::read()? {
                    // Windows also reports key releases; only react to presses.
                    Event::Key(key) if key.kind == KeyEventKind::Press => app.on_key(key),
                    Event::Mouse(mouse) => app.on_mouse(mouse),
                    Event::Paste(text) => app.on_paste(text),
                    _ => {}
                }
                break;
            }
            if app.tick() {
                break;
            }
        }
    }
    Ok(())
}

fn open_db(invocation: &cli::Invocation) -> Result<Connection, Box<dyn Error>> {
    match &invocation.db {
        Some(path) => db::open_at(std::path::Path::new(path)),
        None => db::open(),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let invocation = match cli::parse(&args) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("marks-entry-vit: {e}\n");
            eprint!("{}", cli::HELP);
            std::process::exit(2);
        }
    };
    match &invocation.command {
        cli::Cli::Help => {
            print!("{}", cli::HELP);
            return;
        }
        cli::Cli::Version => {
            println!("marks-entry-vit {}", env!("CARGO_PKG_VERSION"));
            return;
        }
        cli::Cli::Where => {
            match &invocation.db {
                Some(path) => println!("{path}"),
                None => println!("{}", db::db_path().display()),
            }
            return;
        }
        _ => {}
    }

    let db_label = invocation
        .db
        .clone()
        .unwrap_or_else(|| db::db_path().display().to_string());
    let conn = match open_db(&invocation) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("Could not open database {db_label}: {e}");
            std::process::exit(1);
        }
    };

    // Headless commands for scripting: they never start the terminal UI.
    match &invocation.command {
        cli::Cli::Export(which) => {
            match cli::run_export(&conn, which, invocation.format.as_deref()) {
                Ok(paths) => {
                    for path in paths {
                        println!("{path}");
                    }
                }
                Err(e) => {
                    eprintln!("marks-entry-vit: {e}");
                    std::process::exit(1);
                }
            }
            return;
        }
        cli::Cli::ImportRoster(which, file) => {
            match cli::run_import_roster(&conn, which, file) {
                Ok(msg) => println!("{msg}"),
                Err(e) => {
                    eprintln!("marks-entry-vit: {e}");
                    std::process::exit(1);
                }
            }
            return;
        }
        cli::Cli::Query(text) if invocation.json => {
            match cli::run_query_json(&conn, text.as_deref()) {
                Ok(out) => print!("{out}"),
                Err(e) => {
                    eprintln!("marks-entry-vit: {e}");
                    std::process::exit(1);
                }
            }
            return;
        }
        _ => {}
    }

    let saved_theme = db::get_setting(&conn, "theme");
    let theme = match invocation.theme {
        Some(cli::Theme::Light) => Some("light".to_string()),
        Some(cli::Theme::Dark) => Some("dark".to_string()),
        None => saved_theme,
    };
    let mut app = app::App::new(conn);
    if let Err(e) = cli::apply(&mut app, invocation.command) {
        eprintln!("marks-entry-vit: {e}");
        std::process::exit(1);
    }
    let mut terminal = ratatui::init();
    let _ = execute!(std::io::stdout(), EnableMouseCapture, EnableBracketedPaste);
    ui::init_ui(theme.as_deref());
    let res = run(&mut terminal, &mut app);
    let _ = execute!(std::io::stdout(), DisableBracketedPaste, DisableMouseCapture);
    ratatui::restore();
    if let Err(e) = res {
        eprintln!("Error: {e}");
        std::process::exit(1);
    }
}
