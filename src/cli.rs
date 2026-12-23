//! Command-line parsing and entry points for jumping straight into a screen.

use crate::app::{App, AttainMode, Screen};
use crate::db;
use crate::ui::Theme;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use rusqlite::Connection;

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
  export <id|name>           Export a batch without opening the UI
  import roster <id|name> <file>  Import a roster CSV/TXT into a batch
  query [text] [--json]      Open marks query; --json prints it instead
  student <text>             Open a student's marksheet (roll/PRN/name)
  where                      Print the database path
  help                       Show this help
  version                    Show the version

Options:
  --db <path>       Use a different database file
  --theme <theme>   Force the UI theme: dark (VIT Blue & White, default), light
                     (VIT Light), ocean, violet, paper or matrix (green)
  --format <fmt>    Export format: csv (default), typst, json or xlsx
  --json            Print machine-readable JSON (query)
  -h, --help        Show this help
  -V, -v, --version Show the version

<id|name> is a numeric id (a leading # is allowed) or a case-insensitive part
of the batch or exam name when it matches a single entry.

Examples:
  marks-entry-vit entry 3
  marks-entry-vit view CSDS-A
  marks-entry-vit export CSDS-A --format xlsx
  marks-entry-vit import roster CSDS-A students.csv
  marks-entry-vit query 23BCE --json
  marks-entry-vit --theme ocean list
";

#[derive(Clone, Debug, PartialEq)]
pub struct Invocation {
    pub command: Cli,
    pub db: Option<String>,
    pub theme: Option<Theme>,
    /// `--json`: machine-readable output for headless commands.
    pub json: bool,
    /// `--format <csv|typst|json|xlsx>` for headless exports.
    pub format: Option<String>,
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
    ImportRoster(String, String),
    Query(Option<String>),
    Student(String),
    Where,
    Help,
    Version,
}

pub fn parse(args: &[String]) -> Result<Invocation, String> {
    let mut db = None;
    let mut theme = None;
    let mut json = false;
    let mut format = None;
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
            theme = Some(parse_theme(it.next().ok_or("--theme needs a theme name")?)?);
        } else if let Some(v) = arg.strip_prefix("--theme=") {
            theme = Some(parse_theme(v)?);
        } else if arg == "--json" {
            json = true;
        } else if arg == "--format" {
            format = Some(it.next().ok_or("--format needs csv, typst, json or xlsx")?.clone());
        } else if let Some(v) = arg.strip_prefix("--format=") {
            format = Some(v.to_string());
        } else {
            words.push(arg.to_string());
        }
    }
    if let Some(fmt) = &format {
        if crate::app::ExportFormat::parse(fmt).is_none() {
            return Err(format!("unknown format \"{fmt}\" (use csv, typst, json or xlsx)"));
        }
    }
    let command = parse_command(&words)?;
    Ok(Invocation { command, db, theme, json, format })
}

fn parse_theme(v: &str) -> Result<Theme, String> {
    Theme::parse(v).ok_or_else(|| {
        let names: Vec<&str> = Theme::ALL.iter().map(|t| t.name()).collect();
        format!("unknown theme \"{}\" (use {})", v.trim(), names.join(", "))
    })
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
        "export" | "x" => target("id or name").map(Cli::Export),
        "import" => {
            let sub = rest.first().map(String::as_str).unwrap_or("");
            match sub {
                "roster" => {
                    let batch = rest
                        .get(1)
                        .ok_or("import roster needs a batch id or name")?
                        .clone();
                    let file = rest.get(2..).map(|r| r.join(" ")).unwrap_or_default();
                    if file.trim().is_empty() {
                        return Err("import roster needs a roster CSV/TXT file path".into());
                    }
                    Ok(Cli::ImportRoster(batch, file))
                }
                other => Err(format!("unknown import \"{other}\" (use: import roster <batch> <file>)")),
            }
        }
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
            let gid = resolve_group(&app.conn, &which)?;
            app.open_batch(gid);
        }
        Cli::View(which) => {
            let id = resolve_assessment(&app.conn, &which)?;
            app.open_view(id);
        }
        Cli::Entry(which) => {
            let id = resolve_assessment(&app.conn, &which)?;
            app.open_view(id);
            if let Some(g) = app.grid.as_mut() {
                g.apply_sort(None);
            }
            app.screen = Screen::Entry;
        }
        Cli::Consolidated(which) => {
            let gid = resolve_group(&app.conn, &which)?;
            app.open_consolidated(gid);
        }
        Cli::Attainment(which) => {
            let id = resolve_assessment(&app.conn, &which)?;
            app.open_view(id);
            app.attain_sel = 0;
            app.attain_mode = AttainMode::Assessment;
            app.screen = Screen::Attainment;
        }
        Cli::Export(which) => {
            let id = resolve_assessment(&app.conn, &which)?;
            app.open_view(id);
            app.on_key(KeyEvent::new(KeyCode::Char('x'), KeyModifiers::NONE));
        }
        Cli::ImportRoster(..) => {}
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
                app.set_status(msg, false);
            }
        }
    }
    Ok(())
}

fn parse_id(which: &str) -> Option<i64> {
    let which = which.trim();
    which.strip_prefix('#').unwrap_or(which).parse().ok()
}

fn resolve_assessment(conn: &Connection, which: &str) -> Result<i64, String> {
    if let Some(id) = parse_id(which) {
        return match db::load(conn, id).map_err(|e| e.to_string())? {
            Some(_) => Ok(id),
            None => Err(format!("assessment #{id} not found")),
        };
    }

    let needle = which.trim().to_ascii_lowercase();
    let mut found: Vec<(i64, String, String)> = Vec::new();
    for b in db::list_groups(conn).map_err(|e| e.to_string())? {
        let Ok(Some((group, assessments))) = db::load_group(conn, b.id) else { continue };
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

fn resolve_group(conn: &Connection, which: &str) -> Result<i64, String> {
    if let Some(id) = parse_id(which) {
        return match db::load_group(conn, id).map_err(|e| e.to_string())? {
            Some(_) => Ok(id),
            None => Err(format!("batch #{id} not found")),
        };
    }

    let needle = which.trim().to_ascii_lowercase();
    let mut found: Vec<(i64, String)> = Vec::new();
    for g in db::list_groups(conn).map_err(|e| e.to_string())? {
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

/// `export <batch> [--format ...]`: writes every assessment plus the
/// consolidated sheet of the batch and returns the written paths.
pub fn run_export(
    conn: &Connection,
    which: &str,
    format: Option<&str>,
) -> Result<Vec<String>, String> {
    let fmt = match format {
        Some(raw) => crate::app::ExportFormat::parse(raw)
            .ok_or_else(|| format!("unknown format \"{raw}\" (use csv, typst, json or xlsx)"))?,
        None => crate::app::ExportFormat::Csv,
    };
    let gid = resolve_group(conn, which)?;
    let (_, assessments) = db::load_group(conn, gid)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| format!("batch #{gid} not found"))?;
    let mut written = Vec::new();
    for a in &assessments {
        let res = match fmt {
            crate::app::ExportFormat::Csv => db::export_csv_ordered(conn, a.id, None),
            crate::app::ExportFormat::Typst => db::export_typst_ordered(conn, a.id, None),
            crate::app::ExportFormat::Json => db::export_assessment_json(conn, a.id, None),
            crate::app::ExportFormat::Xlsx => db::export_assessment_xlsx(conn, a.id, None),
        };
        written.push(res.map_err(|e| e.to_string())?);
    }
    let cs = crate::app::ConsolidatedState::build(conn, gid)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| format!("batch #{gid} not found"))?;
    let payload = cs.export_payload();
    let res = match fmt {
        crate::app::ExportFormat::Csv => db::export_consolidated_csv(
            &cs.group.name, cs.group.id, cs.has_roster, &payload.headers, &payload.subject_headers,
            &payload.rows,
        ),
        crate::app::ExportFormat::Typst => db::export_consolidated_typst(
            &cs.group.name, cs.group.id, cs.has_roster, &payload.headers, &payload.subject_headers,
            &payload.rows, &payload.subtitle,
        ),
        crate::app::ExportFormat::Json => db::export_consolidated_json(
            &cs.group.name, cs.group.id, cs.has_roster, &payload.headers, &payload.subject_headers,
            &payload.rows,
        ),
        crate::app::ExportFormat::Xlsx => db::export_consolidated_xlsx(
            &cs.group.name, cs.group.id, cs.has_roster, &payload.headers, &payload.subject_headers,
            &payload.rows,
        ),
    };
    written.push(res.map_err(|e| e.to_string())?);
    Ok(written)
}

/// `import roster <batch> <file>`: merges a roster into the batch.
pub fn run_import_roster(conn: &Connection, which: &str, file: &str) -> Result<String, String> {
    let gid = resolve_group(conn, which)?;
    let students = db::parse_students_csv(file)?;
    let count = students.len();
    db::import_group_students(conn, gid, &students).map_err(|e| e.to_string())?;
    Ok(format!("Imported {count} students into batch #{gid}."))
}

/// `query <text> --json`: prints matching records as a JSON array.
pub fn run_query_json(conn: &Connection, text: Option<&str>) -> Result<String, String> {
    let (_, records) = db::load_all_records(conn).map_err(|e| e.to_string())?;
    let terms: Vec<String> = text
        .unwrap_or("")
        .split_whitespace()
        .map(|t| t.to_ascii_lowercase())
        .collect();
    let filtered: Vec<&db::QueryRecord> = records
        .iter()
        .filter(|r| {
            if terms.is_empty() {
                return true;
            }
            let hay = format!(
                "{} {} {} {} {} {} {} {}",
                r.roll_number,
                r.prn,
                r.name,
                r.batch_name,
                r.exam_name,
                r.subject,
                r.subject_code,
                r.exam_type.label()
            )
            .to_ascii_lowercase();
            terms.iter().all(|t| hay.contains(t))
        })
        .collect();
    Ok(db::query_records_json(&filtered))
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
        assert_eq!(
            command(&["import", "roster", "3", "students.csv"]),
            Cli::ImportRoster("3".into(), "students.csv".into())
        );
        assert_eq!(
            command(&["import", "roster", "CSDS-A", "my roster.csv"]),
            Cli::ImportRoster("CSDS-A".into(), "my roster.csv".into())
        );
        assert_eq!(command(&["query"]), Cli::Query(None));
        assert_eq!(command(&["query", "101"]), Cli::Query(Some("101".into())));
        assert_eq!(command(&["student", "Aarav"]), Cli::Student("Aarav".into()));
        assert_eq!(command(&["where"]), Cli::Where);
        assert_eq!(command(&["-h"]), Cli::Help);
        assert_eq!(command(&["--version"]), Cli::Version);
        assert_eq!(command(&["entry", "3", "--help"]), Cli::Help);
        assert!(parse_args(&["entry"]).is_err());
        assert!(parse_args(&["student"]).is_err());
        assert!(parse_args(&["import"]).is_err());
        assert!(parse_args(&["import", "roster", "3"]).is_err());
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

        for (name, theme) in [
            ("vit", Theme::Dark),
            ("vit-light", Theme::Light),
            ("ocean", Theme::Ocean),
            ("violet", Theme::Violet),
            ("paper", Theme::Paper),
            ("matrix", Theme::Matrix),
        ] {
            let inv = parse_args(&["--theme", name]).unwrap();
            assert_eq!(inv.theme, Some(theme));
        }

        let inv = parse_args(&["--json", "--format", "xlsx", "query", "101"]).unwrap();
        assert_eq!(inv.command, Cli::Query(Some("101".into())));
        assert!(inv.json);
        assert_eq!(inv.format.as_deref(), Some("xlsx"));

        let inv = parse_args(&["--format=typst", "export", "2"]).unwrap();
        assert_eq!(inv.format.as_deref(), Some("typst"));

        assert!(parse_args(&["--theme", "purple"]).is_err());
        assert!(parse_args(&["--db"]).is_err());
        assert!(parse_args(&["--format", "yaml"]).is_err());
        assert!(parse_args(&["--format"]).is_err());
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

    #[test]
    fn headless_export_import_and_query_work() {
        let conn = db::open_in_memory().unwrap();
        let id = db::create_batch_with_exam(&conn, "CSDS-A", "Mid Sem", 2, 2, None, &[]).unwrap();
        let roster = std::env::temp_dir().join(format!("cli_roster_{}.csv", std::process::id()));
        std::fs::write(&roster, "PRN,Name,Roll\n231001,Aarav Sharma,101\n231002,Diya Patel,102\n").unwrap();

        let msg = run_import_roster(&conn, "CSDS-A", roster.to_str().unwrap()).unwrap();
        let _ = std::fs::remove_file(&roster);
        assert!(msg.contains("Imported 2"));

        db::set_mark(&conn, id, 0, 1, Some(8.0)).unwrap();
        let json = run_query_json(&conn, Some("Aarav")).unwrap();
        assert!(json.contains("Aarav Sharma"));
        assert!(!json.contains("Diya Patel"));

        let paths = run_export(&conn, "CSDS-A", Some("json")).unwrap();
        assert_eq!(paths.len(), 2); // the assessment + consolidated
        assert!(paths.iter().all(|p| p.ends_with(".json")));
        for p in &paths {
            assert!(std::path::Path::new(p).exists(), "{p} should exist");
        }
        let _ = std::fs::remove_dir_all("exports");
    }
}
