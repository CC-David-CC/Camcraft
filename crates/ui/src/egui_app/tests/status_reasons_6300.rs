//! #6300 slice A (UI audit #6292 group A): a failed open, save, drop,
//! panel setup or export tells only a state word on the status line; its
//! reason is a row of the Issues card, with a Dismiss fix. A post that
//! wrote its file with a warning does the same at the Review level.
//! Provenance: our own tests over our own UI; no HSMWorks material.
//!
//! Gate map: covers ui::state (status_reasons) and ui::egui_app::issues_card.

use std::path::PathBuf;

use crate::egui_app::issues_card::rows::{self, Fix, IssueRow, Level};
use crate::state::{CommandKind, State};

fn run(state: &mut State, k: CommandKind) {
    state.pending.push_back(k);
    state.drain_actions();
}

fn row_of(state: &State, area: &str) -> Option<IssueRow> {
    rows::collect(state).into_iter().find(|r| r.fix == Fix::Dismiss(area.to_owned()))
}

fn bar_says_only_the_word(state: &State, word: &str, reason_part: &str) {
    assert!(state.status.starts_with(word), "{}", *state.status);
    assert!(state.status.contains("see Issues"), "{}", *state.status);
    assert!(!state.status.contains(reason_part), "the bar must not repeat the reason: {}", *state.status);
}

#[test]
fn a_failed_open_is_one_row_and_the_bar_says_the_word() {
    let mut state = State::new();
    let gone = PathBuf::from("no-such-folder-6300").join("gone.camproj");
    run(&mut state, CommandKind::OpenProjectFile(gone));
    bar_says_only_the_word(&state, "open failed", "no-such-folder-6300");
    let row = row_of(&state, "Open").expect("the reason is a row of the card");
    assert_eq!(row.level, Level::Failed);
    assert!(row.cause.starts_with("Open: ") && row.cause.contains("no-such-folder-6300"), "{}", row.cause);
}

#[test]
fn a_failed_save_is_one_row_and_dismiss_removes_it() {
    let mut state = State::new();
    let bad = std::env::temp_dir().join("camcraft-6300-no-folder").join("a").join("out.camproj");
    run(&mut state, CommandKind::SaveProjectFile(bad));
    bar_says_only_the_word(&state, "save failed", "camcraft-6300-no-folder");
    let row = row_of(&state, "Save").expect("the reason is a row of the card");
    assert!(row.cause.contains("camcraft-6300-no-folder") || row.cause.starts_with("Save: "), "{}", row.cause);
    rows::collect(&state);
    crate::egui_app::issues_card::apply(&mut state, row.fix);
    assert!(row_of(&state, "Save").is_none(), "Dismiss removes the row");
}

#[test]
fn a_new_document_starts_without_the_old_failures() {
    let mut state = State::new();
    state.fail("Export", "stock export refused", "no stock");
    assert!(row_of(&state, "Export").is_some());
    run(&mut state, CommandKind::NewDocument);
    assert!(row_of(&state, "Export").is_none(), "the failures belong to the document that was open");
}

#[test]
fn a_failed_panel_setup_write_is_a_row() {
    let dir = std::env::temp_dir().join(format!("camcraft-6300-panel-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("make the test folder");
    let blocker = dir.join("blocker");
    std::fs::write(&blocker, b"not a folder").expect("write the blocker");
    let mut state = State::new();
    state.load_panel_setups_from(blocker.join("setups.json"));
    state.remember_setup("Wide");
    bar_says_only_the_word(&state, "panel setup choice not written", "setups.json");
    let row = row_of(&state, "Panel setup").expect("the reason is a row of the card");
    assert_eq!(row.level, Level::Failed);
}

#[test]
fn the_warning_of_a_post_is_a_review_row_not_a_status_line() {
    let mut state = State::new();
    *state.status = String::from("posted 1 file(s) to out");
    state.warn_post("the stock was not judged");
    state.warn_post("the stock was not judged");
    assert_eq!(*state.status, "posted 1 file(s) to out - WARNING - see Issues");
    let row = row_of(&state, "Post warning").expect("the warning is a row of the card");
    assert_eq!(row.level, Level::Review);
    assert_eq!(row.cause.matches("the stock was not judged").count(), 1, "{}", row.cause);
}

#[test]
fn a_refused_drop_and_a_refused_command_line_open_are_rows() {
    let mut state = State::new();
    crate::launch_file::queue(&mut state, &["notes.txt".to_owned()], false);
    bar_says_only_the_word(&state, "open refused", "notes.txt");
    let row = row_of(&state, "Open").expect("the reason is a row of the card");
    assert!(row.cause.contains("notes.txt is not a model or project file"), "{}", row.cause);
}
