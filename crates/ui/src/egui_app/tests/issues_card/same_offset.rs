//! #6385: two setups that post the same work offset show one warning row in
//! the Issues card. The row is a warning, not a refusal: it names both
//! setups and the offset, and it blocks neither Generate nor the post.
//! Gate map: covers ui::egui_app::issues_card (same_offset, rows).
//! Provenance: our own tests over our own UI; no HSMWorks material.

use super::*;

fn run(state: &mut State, k: CommandKind) {
    state.pending.push_back(k);
    state.drain_actions();
}

fn two_setups() -> State {
    let mut state = State::new();
    run(&mut state, CommandKind::CreateSetup { name: None, datum_from: None });
    run(&mut state, CommandKind::CreateSetup { name: None, datum_from: None });
    state
}

fn same_offset(state: &State) -> Vec<rows::IssueRow> {
    rows::collect(state).into_iter().filter(|r| r.cause.contains("work offset")).collect()
}

/// Two setups that both post G54 get one warning that names both and the
/// offset. The row is not a failure, so nothing is blocked.
#[test]
fn two_setups_with_the_same_work_offset_get_one_warning() {
    let state = two_setups();
    let found = same_offset(&state);
    assert_eq!(found.len(), 1, "{found:?}");
    let cause = &found[0].cause;
    assert!(cause.contains("Setup1") && cause.contains("Setup2"), "names both setups: {cause}");
    assert!(cause.contains("G54"), "names the offset: {cause}");
    assert!(matches!(found[0].level, Level::Review | Level::Note), "a warning, not a failure: {:?}", found[0].level);
    let counts = Counts::from_rows(&rows::collect(&state));
    assert_eq!(counts.failed, 0, "the warning blocks no Generate and no post");
}

/// Two setups with different work offsets show no warning, and the warning
/// goes again when one setup moves to a different offset.
#[test]
fn different_work_offsets_show_no_warning() {
    let mut state = two_setups();
    assert_eq!(same_offset(&state).len(), 1);
    run(&mut state, CommandKind::SetSetupWorkOffset { setup: "Setup2".into(), slot: Some(1) });
    assert!(same_offset(&state).is_empty(), "G54 and G55 differ: {:?}", same_offset(&state));
    run(&mut state, CommandKind::SetSetupWorkOffset { setup: "Setup2".into(), slot: Some(0) });
    assert_eq!(same_offset(&state).len(), 1, "both on G54 again");
}

/// One setup, or a document without a setup, has nothing to clash with.
#[test]
fn one_setup_shows_no_warning() {
    let mut state = State::new();
    assert!(same_offset(&state).is_empty());
    run(&mut state, CommandKind::CreateSetup { name: None, datum_from: None });
    assert!(same_offset(&state).is_empty());
}

/// A third setup on its own offset is not named in the warning.
#[test]
fn only_the_clashing_setups_are_named() {
    let mut state = two_setups();
    run(&mut state, CommandKind::CreateSetup { name: None, datum_from: None });
    run(&mut state, CommandKind::SetSetupWorkOffset { setup: "Setup3".into(), slot: Some(2) });
    let found = same_offset(&state);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(!found[0].cause.contains("Setup3"), "{}", found[0].cause);
}
