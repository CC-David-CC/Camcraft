//! #6386: the Rest machining group names the earlier operations that
//! supply its stock, read from the generator's own chain (only the
//! operations that cut), and caches the read.
//! Provenance: our own page law over `camcraft_app::rest::rest_sources`.

use super::*;
use camcraft_app::cl::{Move, MoveKind, Toolpath as ClPath};
use camcraft_app::schema::Toolpath;

fn set_path(state: &State, name: &str, moves: Vec<Move>) {
    let e = model::find_by_name(&state.world, name).expect("op");
    e.entity_view(&state.world).set(Toolpath::new(ClPath { moves, ..Default::default() }, Vec::new()));
}

fn a_cut() -> Vec<Move> {
    vec![Move::new(MoveKind::Feed, Point3::new(0.0, 0.0, 5.0), Point3::new(5.0, 0.0, 5.0), Some(800.0))]
}

/// "P1" (cut) and "E2" (never generated) come before "P3", the rest pass.
fn rest_after_two(rest: RestParams) -> State {
    let mut state = opened_pocket(PocketStrategy::Auto, None);
    set_path(&state, "P1", a_cut());
    for (name, rest) in [("E2", None), ("P3", Some(rest))] {
        state.history.execute(
            &state.world,
            CreateOperation::new(&state.world, name, "EM-0400-2FL", SrcRef::Stock, pocket(PocketStrategy::Auto, rest))
                .expect("operation"),
        );
    }
    state.pending.push_back(CommandKind::Select(Some("P3".into())));
    state.drain_actions();
    state.ui_target = UiTarget::Operation("P3".into());
    state.sync_ops_ui();
    state
}

fn from_ops() -> RestParams {
    RestParams { source: RestSource::PreviousOperations, ..entered() }
}

#[test]
fn the_group_names_the_earlier_operations_that_cut_and_not_the_ones_that_did_not() {
    let mut h = page(rest_after_two(from_ops()));
    h.run();
    let line = "Rest from previous operations: P1";
    assert_eq!(h.query_all_by_label(line).count(), 1, "the open group names the source once");
    assert!(h.query_by_label("Rest from previous operations: P1, E2").is_none());
    fold_rest_group(&mut h);
    assert!(h.query_by_label(line).is_some(), "folded, the same names show");

    // E2 starts to cut: it joins the list, in program order.
    set_path(h.state(), "E2", a_cut());
    h.run_steps(2);
    assert!(h.query_by_label("Rest from previous operations: P1, E2").is_some(), "a new cut is a new source");
}

#[test]
fn an_entered_tool_names_no_operation_and_a_missing_cut_says_so() {
    let mut h = page(rest_after_two(entered()));
    h.run();
    assert!(
        h.query_all_by_label("Rest from previous operations: P1").next().is_none(),
        "the entered tool reads no earlier operation"
    );

    let state = rest_after_two(from_ops());
    set_path(&state, "P1", Vec::new());
    let mut h = page(state);
    h.run();
    assert!(
        h.query_by_label("Rest from previous operations: no earlier operation has cut a path").is_some(),
        "no operation that cut: the list is empty and says so, never a stale name"
    );
}

#[test]
fn a_still_frame_reads_the_chain_once_and_a_changed_input_reads_it_again() {
    let mut h = page(rest_after_two(from_ops()));
    h.run_steps(3);
    let builds = h.state().frame_cache.rest_sources.builds();
    assert_eq!(builds, 1, "the first frames read the chain once");
    h.run_steps(5);
    assert_eq!(h.state().frame_cache.rest_sources.builds(), builds, "a still frame reads nothing");
    set_path(h.state(), "E2", a_cut());
    h.run_steps(2);
    assert_eq!(h.state().frame_cache.rest_sources.builds(), builds + 1, "a moved input reads it once more");
}
