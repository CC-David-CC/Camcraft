//! #5962 slice 3: a group without a header switch is the kit's section: one
//! disclosure that folds on a click, opens by its default, and keeps its body.
//! Provenance: our own tests over the seam's group helper.

use egui::accesskit::Role;
use egui::Vec2;
use egui_kittest::kittest::Queryable;

use crate::egui_app::test_harness::Harness;

fn harness(open: bool) -> Harness<'static, bool> {
    let mut h = Harness::builder().with_size(Vec2::new(480.0, 240.0)).build_ui_state(
        move |ui, installed: &mut bool| {
            // The kit heading needs its weight families: bind them first.
            if !std::mem::replace(installed, true) {
                solidcraft_ui_kit::type_face::install_weight_families(ui.ctx());
                ui.ctx().request_repaint();
                return;
            }
            super::group_open(ui, "Retract Z", None, open, |ui| super::list_row(ui, "Offset 10.0 mm"));
        },
        false,
    );
    h.run();
    h
}

fn shown(h: &Harness<'_, bool>) -> bool {
    h.query_by_label("Offset 10.0 mm").is_some()
}

/// The section header is one disclosure that says whether it is open, and
/// a click on it folds the body away and opens it again.
#[test]
fn a_group_without_a_switch_is_a_kit_disclosure_that_folds() {
    let mut h = harness(true);
    assert!(shown(&h), "an open-by-default group draws its body");
    let header = h.get_by_role_and_label(Role::DisclosureTriangle, "Retract Z");
    header.click();
    h.run();
    h.run();
    assert!(!shown(&h), "a click folds the body");
    h.get_by_role_and_label(Role::DisclosureTriangle, "Retract Z").click();
    h.run();
    h.run();
    assert!(shown(&h), "a second click opens it again");
}

/// A group that starts closed draws no body until it is opened.
#[test]
fn a_group_that_starts_closed_draws_no_body() {
    let mut h = harness(false);
    assert!(!shown(&h), "a closed-by-default group draws no body");
    h.get_by_role_and_label(Role::DisclosureTriangle, "Retract Z").click();
    h.run();
    h.run();
    assert!(shown(&h), "a click opens it");
}

/// A group with a header switch keeps its own header (the kit has no
/// header switch yet): the switch is there and an off group draws no body.
#[test]
fn a_group_with_a_switch_keeps_its_header_and_hides_an_off_body() {
    let mut h = Harness::builder().with_size(Vec2::new(480.0, 240.0)).build_ui_state(
        |ui, on: &mut bool| {
            super::group(ui, "Retract Z", Some(on), |ui| super::list_row(ui, "Offset 10.0 mm"));
        },
        false,
    );
    h.run();
    assert!(h.query_by_role_and_label(Role::CheckBox, "Use Retract Z").is_some());
    assert!(h.query_by_label("Offset 10.0 mm").is_none(), "an off group draws no body");
}
