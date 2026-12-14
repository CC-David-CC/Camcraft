//! #6934: in an open operation with the pick on Models, a click selects the
//! whole model and makes no undo step (selection is not on the timeline).
//! One Ctrl+Z after it undoes that click only; the operation stays.
//! Provenance: our own undo-law test over our own shell; no vendor material.

use super::*;

fn ctrl_z(h: &mut Harness<'static, ShellUi>) {
    let ctrl = egui::Modifiers::COMMAND;
    h.input_mut().events.push(egui::Event::ModifiersChanged(ctrl));
    h.input_mut().events.push(egui::Event::Key { key: egui::Key::Z, physical_key: None, pressed: true, repeat: false, modifiers: ctrl });
    h.run_steps(2);
    h.state_mut().state.drain_actions();
    h.run();
}

fn models_click(h: &mut Harness<'static, ShellUi>) {
    h.state_mut().state.geo_pick = GeoPick::Model;
    let p = px_of(h.state(), top());
    click_viewport(h, egui::pos2(p[0], p[1]));
}

#[test]
fn one_ctrl_z_after_a_models_click_undoes_the_click_and_keeps_the_operation() {
    let (mut h, name) = harness();
    let before = model::selected_names(&h.state().state.world);
    models_click(&mut h);
    assert_eq!(h.state().state.status.as_str(), "selected plate", "the click selects the model");
    assert!(picks(&h, &name).is_empty(), "a Models click adds nothing to the operation");
    ctrl_z(&mut h);
    assert!(model::find_by_name(&h.state().state.world, &name).is_some(), "one Ctrl+Z keeps the operation");
    assert_eq!(model::selected_names(&h.state().state.world), before, "one Ctrl+Z undoes the click");
}

#[test]
fn a_second_ctrl_z_after_a_models_click_still_undoes_the_real_step() {
    let (mut h, name) = harness();
    models_click(&mut h);
    ctrl_z(&mut h);
    ctrl_z(&mut h);
    assert!(model::find_by_name(&h.state().state.world, &name).is_none(), "the next Ctrl+Z undoes the operation's creation");
}

#[test]
fn a_real_step_after_a_models_click_is_undone_first() {
    let (mut h, name) = harness();
    models_click(&mut h);
    let st = &mut h.state_mut().state;
    st.pending.push_back(CommandKind::DeleteByName(name.clone()));
    st.drain_actions();
    assert!(model::find_by_name(&st.world, &name).is_none(), "the operation is deleted");
    ctrl_z(&mut h);
    assert!(model::find_by_name(&h.state().state.world, &name).is_some(), "Ctrl+Z restores the deleted operation, not the click");
}
