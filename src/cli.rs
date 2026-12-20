//! Command-line parsing and entry points for jumping straight into a screen.

use crate::app::{App, AttainMode, Screen};
use crate::db;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

pub const HELP: &str = "\
marks-entry-vit - terminal marks entry and review for VIT

Usage:
  marks-entry-vit [options] [command]

Commands:
  (none)                     Open the main menu
  new [name]                 Start a new batch (optionally pre-filled name)
  list                       Open saved batches
  batch <id|name>            Open the assessment hub of a batch
  view <id|name>             Open assessment details
  entry <id|name>            Open marks entry for an assessment
  consolidated <id|name>     Open consolidated marks of a batch
  attainment <id|name>       Open CO attainment for an assessment
  export <id|name>           Open the export menu for an assessment
  query [text]               Open marks query, optionally pre-filtered
  student <text>             Open a student's marksheet (roll/PRN/name)
  where                      Print the database path
  help                       Show this help
  version                    Show the version

Options:
  --db <path>       Use a different database file
  --theme <theme>   Force the UI theme for this run: light or dark
  -h, --help        Show this help
  -V, -v, --version Show the version

<id|name> is a numeric id (a leading # is allowed) or a case-insensitive part
of the batch or exam name when it matches a single entry.

Examples:
  marks-entry-vit entry 3
  marks-entry-vit view CSDS-A
  marks-entry-vit query 23BCE
  marks-entry-vit --theme light list
";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Theme {
    Light,
    Dark,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Invocation {
    pub command: Cli,
    pub db: Option<String>,
    pub theme: Option<Theme>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Cli {
    Menu,
    New(Option<String>),
    List,
    Batch(String),
    View(String),
    Entry(String),
    Consolidated(String),
    Attainment(String),
    Export(String),
    Query(Option<String>),
    Student(String),
    Where,
    Help,
    Version,
}

pub fn parse(args: &[String]) -> Result<Invocation, String> {
    let mut db = None;
    let mut theme = None;
    let mut words: Vec<String> = Vec::new();
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        let arg = arg.as_str();
        if arg == "--" {
            words.extend(it.cloned());
            break;
        } else if arg == "--db" {
            db = Some(it.next().ok_or("--db needs a path")?.clone());
        } else if let Some(v) = arg.strip_prefix("--db=") {
            db = Some(v.to_string());
        } else if arg == "--theme" {
            theme = Some(parse_theme(it.next().ok_or("--theme needs light or dark")?)?);
        } else if let Some(v) = arg.strip_prefix("--theme=") {
            theme = Some(parse_theme(v)?);
        } else {
            words.push(arg.to_string());
        }
    }
    let command = parse_command(&words)?;
    Ok(Invocation { command, db, theme })
}

fn parse_theme(v: &str) -> Result<Theme, String> {
    match v.trim().to_ascii_lowercase().as_str() {
        "light" => Ok(Theme::Light),
        "dark" => Ok(Theme::Dark),
        other => Err(format!("unknown theme \"{other}\" (use light or dark)")),
    }
}

fn parse_command(words: &[String]) -> Result<Cli, String> {
    if words.iter().any(|w| w == "-h" || w == "--help") {
        return Ok(Cli::Help);
    }
    if words.iter().any(|w| w == "-V" || w == "-v" || w == "--version") {
        return Ok(Cli::Version);
    }
    let Some(first) = words.first().map(String::as_str) else {
        return Ok(Cli::Menu);
    };
    let rest = &words[1..];
    let joined = || {
        let text = rest.join(" ");
        let text = text.trim();
        (!text.is_empty()).then(|| text.to_string())
    };
    let target = |what: &str| joined().ok_or_else(|| format!("{what} needs an id or name"));
    match first {
        "help" => Ok(Cli::Help),
        "version" => Ok(Cli::Version),
        "where" | "db" => Ok(Cli::Where),
        "list" | "ls" => Ok(Cli::List),
        "new" | "add" => Ok(Cli::New(joined())),
        "batch" | "b" => target("batch").map(Cli::Batch),
        "view" | "open" => target("view").map(Cli::View),
        "entry" | "edit" => target("entry").map(Cli::Entry),
        "consolidated" | "cons" => target("consolidated").map(Cli::Consolidated),
        "attainment" | "co" => target("attainment").map(Cli::Attainment),
        "export" | "x" => target("export").map(Cli::Export),
        "query" | "search" | "q" => Ok(Cli::Query(joined())),
        "student" | "marksheet" | "s" => target("student").map(Cli::Student),
        other => Err(format!("unknown command \"{other}\"")),
    }
}

/// Applies a parsed command to the app state (before the terminal starts).
pub fn apply(app: &mut App, cmd: Cli) -> Result<(), String> {
    match cmd {
        Cli::Menu | Cli::Help | Cli::Version | Cli::Where => {}
        Cli::New(name) => {
            app.start_setup();
            if let Some(name) = name {
                app.setup.fields[0] = name;
            }
        }
        Cli::List => app.open_list(),
        Cli::Batch(which) => {
            let gid = resolve_group(app, &which)?;
            app.open_batch(gid);
        }
        Cli::View(which) => {
            let id = resolve_assessment(app, &which)?;
            app.open_view(id);
        }
        Cli::Entry(which) => {
            let id = resolve_assessment(app, &which)?;
            app.open_view(id);
            if let Some(g) = app.grid.as_mut() {
                g.apply_sort(None);
            }
            app.screen = Screen::Entry;
        }
        Cli::Consolidated(which) => {
            let gid = resolve_group(app, &which)?;
            app.open_consolidated(gid);
        }
        Cli::Attainment(which) => {
            let id = resolve_assessment(app, &which)?;
            app.open_view(id);
            app.attain_sel = 0;
            app.attain_mode = AttainMode::Assessment;
            app.screen = Screen::Attainment;
        }
        Cli::Export(which) => {
            let id = resolve_assessment(app, &which)?;
            app.open_view(id);
            app.on_key(KeyEvent::new(KeyCode::Char('x'), KeyModifiers::NONE));
        }
        Cli::Query(text) => {
            app.open_query(None, Screen::Menu);
            if let Some(text) = text {
                app.query.search = text;
                app.query.apply_filter();
            }
        }
        Cli::Student(text) => {
            app.open_student_lookup();
            app.student_view.lookup = text;
            if app.student_view.apply_lookup() {
                app.student_view.typing_lookup = false;
            } else {
                let msg = format!("No student found matching \"{}\".", app.student_view.lookup.trim());
                app.status = Some((msg, false));
            }
        }
    }
    Ok(())
}

fn parse_id(which: &str) -> Option<i64> {
    let which = which.trim();
    which.strip_prefix('#').unwrap_or(which).parse().ok()
}

fn resolve_assessment(app: &App, which: &str) -> Result<i64, String> {
    if let Some(id) = parse_id(which) {
        return match db::load(&app.conn, id).map_err(|e| e.to_string())? {
            Some(_) => Ok(id),
            None => Err(format!("assessment #{id} not found")),
        };
    }

    let needle = which.trim().to_ascii_lowercase();
    let mut found: Vec<(i64, String, String)> = Vec::new();
    for b in db::list_groups(&app.conn).map_err(|e| e.to_string())? {
        let Ok(Some((group, assessments))) = db::load_group(&app.conn, b.id) else { continue };
        for a in assessments {
            let hay = format!("{} {}", group.name, a.exam_name).to_ascii_lowercase();
            if hay.contains(&needle) {
                found.push((a.id, group.name.clone(), a.exam_name.clone()));
            }
        }
    }
    match found.len() {
        1 => Ok(found[0].0),
        0 => Err(format!("no assessment matches \"{which}\"")),
        n => Err(format!(
            "\"{which}\" matches {n} assessments ({}); use an id instead",
            found
                .iter()
                .take(4)
                .map(|(id, batch, exam)| format!("#{id} {batch}/{exam}"))
                .collect::<Vec<_>>()
                .join(", ")
        )),
    }
}

fn resolve_group(app: &App, which: &str) -> Result<i64, String> {
    if let Some(id) = parse_id(which) {
        return match db::load_group(&app.conn, id).map_err(|e| e.to_string())? {
            Some(_) => Ok(id),
            None => Err(format!("batch #{id} not found")),
        };
    }

    let needle = which.trim().to_ascii_lowercase();
    let mut found: Vec<(i64, String)> = Vec::new();
    for g in db::list_groups(&app.conn).map_err(|e| e.to_string())? {
        if g.name.to_ascii_lowercase().contains(&needle) {
            found.push((g.id, g.name));
        }
    }
    match found.len() {
        1 => Ok(found[0].0),
        0 => Err(format!("no batch matches \"{which}\"")),
        n => Err(format!(
            "\"{which}\" matches {n} batches ({}); use an id instead",
            found.iter().take(4).map(|(id, name)| format!("#{id} {name}")).collect::<Vec<_>>().join(", ")
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_args(args: &[&str]) -> Result<Invocation, String> {
        parse(&args.iter().map(|a| a.to_string()).collect::<Vec<_>>())
    }

    fn command(args: &[&str]) -> Cli {
        parse_args(args).unwrap().command
    }

    #[test]
    fn parses_commands_and_rejects_bad_ones() {
        assert_eq!(command(&[]), Cli::Menu);
        assert_eq!(command(&["list"]), Cli::List);
        assert_eq!(command(&["new", "CSDS", "A"]), Cli::New(Some("CSDS A".into())));
        assert_eq!(command(&["view", "3"]), Cli::View("3".into()));
        assert_eq!(command(&["entry", "CSDS", "A"]), Cli::Entry("CSDS A".into()));
        assert_eq!(command(&["consolidated", "CSDS-A"]), Cli::Consolidated("CSDS-A".into()));
        assert_eq!(command(&["attainment", "#4"]), Cli::Attainment("#4".into()));
        assert_eq!(command(&["export", "2"]), Cli::Export("2".into()));
        assert_eq!(command(&["query"]), Cli::Query(None));
        assert_eq!(command(&["query", "101"]), Cli::Query(Some("101".into())));
        assert_eq!(command(&["student", "Aarav"]), Cli::Student("Aarav".into()));
        assert_eq!(command(&["where"]), Cli::Where);
        assert_eq!(command(&["-h"]), Cli::Help);
        assert_eq!(command(&["--version"]), Cli::Version);
        assert_eq!(command(&["entry", "3", "--help"]), Cli::Help);
        assert!(parse_args(&["entry"]).is_err());
        assert!(parse_args(&["student"]).is_err());
        assert!(parse_args(&["nope"]).is_err());
    }

    #[test]
    fn parses_global_options() {
        let inv = parse_args(&["--theme", "light", "--db", "marks-test.db", "list"]).unwrap();
        assert_eq!(inv.command, Cli::List);
        assert_eq!(inv.theme, Some(Theme::Light));
        assert_eq!(inv.db.as_deref(), Some("marks-test.db"));

        let inv = parse_args(&["--db=custom.db", "--theme=dark"]).unwrap();
        assert_eq!(inv.command, Cli::Menu);
        assert_eq!(inv.theme, Some(Theme::Dark));
        assert_eq!(inv.db.as_deref(), Some("custom.db"));

        assert!(parse_args(&["--theme", "purple"]).is_err());
        assert!(parse_args(&["--db"]).is_err());
    }

    #[test]
    fn entry_command_opens_by_id_or_name_and_errors_on_unknown() {
        let conn = db::open_in_memory().unwrap();
        let id = db::create_batch_with_exam(&conn, "CSDS-A", "Mid Sem", 2, 2, None, &[]).unwrap();
        let mut app = App::new(conn);

        apply(&mut app, Cli::Entry(format!("#{id}"))).unwrap();
        assert_eq!(app.screen, Screen::Entry);
        assert_eq!(app.grid.as_ref().unwrap().id, Some(id));

        app.screen = Screen::View;
        apply(&mut app, Cli::Entry("mid sem".into())).unwrap();
        assert_eq!(app.screen, Screen::Entry);

        let mut app2 = App::new(db::open_in_memory().unwrap());
        assert!(apply(&mut app2, Cli::View("missing".into())).is_err());
        assert!(apply(&mut app2, Cli::View("77".into())).is_err());
    }
}
