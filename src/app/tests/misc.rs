use super::*;

#[test]
fn menu_t_cycles_themes_and_persists_the_choice() {
    use crate::ui::Theme;
    let conn = db::open_in_memory().unwrap();
    let mut app = App::new(conn);
    let start = crate::ui::current_theme();
    let mut expected = start;
    for _ in 0..Theme::ALL.len() {
        app.on_key(KeyEvent::new(KeyCode::Char('t'), KeyModifiers::NONE));
        expected = expected.next();
        assert_eq!(crate::ui::current_theme(), expected);
        let saved = db::get_setting(&app.conn, "theme").unwrap();
        assert_eq!(saved, expected.name());
    }
    assert_eq!(crate::ui::current_theme(), start);
}

#[test]
fn command_palette_filters_and_runs_a_command() {
    let conn = db::open_in_memory().unwrap();
    let mut app = App::new(conn);
    app.on_key(KeyEvent::new(KeyCode::Char(':'), KeyModifiers::NONE));
    assert!(matches!(app.modal, Some(Modal::CommandPalette { .. })));
    for c in "saved".chars() {
        app.on_key(KeyEvent::new(KeyCode::Char(c), KeyModifiers::NONE));
    }
    app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
    assert_eq!(app.screen, Screen::List);
}

#[test]
fn help_overlay_opens_scrolls_and_closes() {
    let mut app = App::new(db::open_in_memory().unwrap());
    app.on_key(KeyEvent::new(KeyCode::Char('?'), KeyModifiers::NONE));
    assert!(matches!(app.modal, Some(Modal::Help { scroll: 0 })));
    app.on_key(KeyEvent::new(KeyCode::Down, KeyModifiers::NONE));
    assert!(matches!(app.modal, Some(Modal::Help { scroll: 1 })));
    app.on_key(KeyEvent::new(KeyCode::PageDown, KeyModifiers::NONE));
    assert!(matches!(app.modal, Some(Modal::Help { scroll: 9 })));
    app.on_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
    assert!(app.modal.is_none());
}

#[test]
fn ctrl_c_asks_for_confirmation_before_quitting() {
    let mut app = App::new(db::open_in_memory().unwrap());
    app.on_key(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL));
    assert!(!app.quit);
    assert!(matches!(&app.modal, Some(Modal::Confirm(_, Action::Quit))));
    app.on_key(KeyEvent::new(KeyCode::Char('n'), KeyModifiers::NONE));
    assert!(!app.quit);
    assert!(app.modal.is_none());
    app.on_key(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL));
    app.on_key(KeyEvent::new(KeyCode::Char('y'), KeyModifiers::NONE));
    assert!(app.quit);
}

#[test]
fn status_messages_persist_expire_and_keep_history() {
    use std::time::{Duration, Instant};
    let mut app = App::new(db::open_in_memory().unwrap());
    app.set_status("Saved something.", true);
    app.on_key(KeyEvent::new(KeyCode::Down, KeyModifiers::NONE));
    assert_eq!(app.status.as_ref().unwrap().0, "Saved something.");

    app.status_at = Some(Instant::now() - Duration::from_secs(10));
    assert!(app.tick());
    assert!(app.status.is_none());
    assert!(app.message_history().iter().any(|(m, ok)| m == "Saved something." && *ok));

    // Errors stay until replaced or a screen change.
    app.set_status("Something failed.", false);
    app.status_at = Some(Instant::now() - Duration::from_secs(20));
    assert!(!app.tick());
    assert_eq!(app.status.as_ref().unwrap().0, "Something failed.");
    app.on_key(KeyEvent::new(KeyCode::Char('v'), KeyModifiers::NONE));
    assert_eq!(app.screen, Screen::List);
    assert!(app.status.is_none());
}

#[test]
fn export_menu_preselects_last_format_and_remembers_status_path() {
    let conn = db::open_in_memory().unwrap();
    let id = db::create_batch(&conn, "UsabilityExport", 1, 1, None, &[Some(10.0)]).unwrap();
    db::set_roll(&conn, id, 0, "101").unwrap();
    db::set_mark(&conn, id, 0, 1, Some(8.0)).unwrap();
    let mut app = App::new(conn);
    app.open_view(id);

    app.on_key(KeyEvent::new(KeyCode::Char('x'), KeyModifiers::NONE));
    assert!(matches!(&app.modal, Some(Modal::ExportMenu { sel: 0, .. })));
    for _ in 0..3 {
        app.on_key(KeyEvent::new(KeyCode::Down, KeyModifiers::NONE));
    }
    app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
    assert!(app.modal.is_none());
    assert_eq!(app.last_export_format, ExportFormat::Xlsx);
    assert_eq!(db::get_setting(&app.conn, "export_format").as_deref(), Some("xlsx"));
    let msg = &app.status.as_ref().unwrap().0;
    assert!(msg.contains("Exported") && msg.contains("exports"), "{msg}");

    app.on_key(KeyEvent::new(KeyCode::Char('x'), KeyModifiers::NONE));
    assert!(matches!(&app.modal, Some(Modal::ExportMenu { sel: 3, .. })));
    let _ = std::fs::remove_dir_all("exports/UsabilityExport");
}

#[test]
fn message_modal_needs_escape_or_enter() {
    let mut app = App::new(db::open_in_memory().unwrap());
    app.modal = Some(Modal::Message("boom".into()));
    app.on_key(KeyEvent::new(KeyCode::Char('x'), KeyModifiers::NONE));
    assert!(matches!(app.modal, Some(Modal::Message(_))));
    app.on_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
    assert!(app.modal.is_none());
}
