//! #6372: the playback card states the tip Z, the work offset, the deepest
//! cutting Z and the fixture verdict, from the caches the Checks tab and
//! the script already use. The label is matched whole, so a value in the
//! wrong place goes red.
//! Provenance: our own tests over our own playback card.

use super::*;

use crate::egui_app::issues_card::checks::Check;
use crate::sim_readout::deepest_cut_z;

fn expected(h: &mut Harness<'static, ShellUi>) -> String {
    let st = &mut h.state_mut().state;
    let sc = crate::egui_app::shell::cached_script(st);
    let z = |v: f64| camcraft_app::units::len(v, Unit::Millimeters, 3);
    let deepest = deepest_cut_z(&sc).expect("the seed cuts");
    let f = sc.at(0.0);
    let op = sc.ops[0].clone();
    let setup = camcraft_app::model::find_by_name(&st.world, &op)
        .and_then(|e| camcraft_app::model::operation_of(&st.world, &e))
        .and_then(|o| o.setup);
    let wcs = camcraft_app::setup::wcs_name(&st.world, setup.as_deref());
    let fixture = st.check_rows().into_iter().find(|r| r.check == Check::Fixture).expect("a fixture row");
    format!(
        "Tip Z {} mm \u{b7} WCS {wcs} \u{b7} Deepest cut Z {} mm \u{b7} Fixture check {}",
        z(f.pos.z),
        z(deepest),
        fixture.verdict.word(),
    )
}

#[test]
fn the_card_states_tip_z_wcs_deepest_cut_and_the_fixture_verdict() {
    let mut h = card_at(1400.0);
    let text = expected(&mut h);
    assert!(h.query_by_label(&text).is_some(), "the readout line reads: {text}");
    // The place keeps its own line: the op and the verb, nothing else.
    assert!(h.query_by_label("Contour1 \u{b7} STANDBY").is_some(), "the place line is unchanged");
}

#[test]
fn a_still_frame_computes_the_readout_once() {
    let mut h = card_at(1400.0);
    let facts = h.state().state.sim_facts_cache.as_ref().map(|(_, f)| std::sync::Arc::clone(f)).expect("facts built");
    let rows = h.state().state.checks_cache.computed();
    h.run_steps(5);
    let again = h.state().state.sim_facts_cache.as_ref().map(|(_, f)| std::sync::Arc::clone(f)).expect("facts kept");
    assert!(std::sync::Arc::ptr_eq(&facts, &again), "the facts are the same Arc on a still frame");
    assert_eq!(h.state().state.checks_cache.computed(), rows, "the Checks rows are not computed again");
    // A changed document builds the facts again.
    h.state_mut().state.doc_version += 1;
    h.run_steps(3);
    let changed = h.state().state.sim_facts_cache.as_ref().map(|(_, f)| std::sync::Arc::clone(f)).expect("facts rebuilt");
    assert!(!std::sync::Arc::ptr_eq(&facts, &changed), "a new document version computes them again");
}
