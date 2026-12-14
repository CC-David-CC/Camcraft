//! #6302 slice H: the fixture dialogs' figure rows are kit rows of the form
//! seam (`prop_row`), not raw `egui::Grid` rows. A row's help rides its
//! label as the description, which only a seam row gives. Driven through the
//! real dialog code in a kittest harness; no pixels.
//! Gate map: covers ui::egui_app::fixture_vise_dialog,
//! ui::egui_app::fixture_plate_dialog, ui::egui_app::fixture_accessory_dialog.
//! Provenance: our own structural tests; no HSMWorks material involved.

use egui::Vec2;
use egui::accesskit::Role;
use egui_kittest::kittest::{NodeT, Queryable};

use crate::egui_app::test_harness::Harness;
use crate::state::{CommandKind, State};

use crate::egui_app::fixture_library_dialog::window;

fn opened(cmd: CommandKind) -> Harness<'static, State> {
    let mut state = State::new();
    state.pending.push_back(cmd);
    let mut h = Harness::builder().with_size(Vec2::new(900.0, 1100.0)).build_ui_state(
        |ui, st: &mut State| {
            st.drain_actions();
            window(ui.ctx(), st);
        },
        state,
    );
    h.run();
    h.run_steps(2);
    h
}

fn description(h: &Harness<'static, State>, label: &str) -> Option<String> {
    h.get_by_role_and_label(Role::Label, label).accesskit_node().description()
}

/// A self-centering vise's dovetail and grip rows carry their help on the
/// label; a row without help carries none.
#[test]
fn the_self_centering_vise_rows_carry_their_help_on_the_label() {
    let mut h = opened(CommandKind::BuiltinViseDialog(String::new()));
    h.get_by_label("80 mm self-centering").click();
    h.run_steps(3);
    let lip = description(&h, "Dovetail lip height").unwrap_or_default();
    assert!(lip.contains("A dovetail jaw"), "lip help: {lip:?}");
    let grip = description(&h, "Grip step depth").unwrap_or_default();
    assert!(grip.contains("A grip jaw"), "grip help: {grip:?}");
    assert_eq!(description(&h, "Min opening"), None, "a row without help has none");
}

/// The yaw row says why only quarter turns work, while the fit is on, and
/// says nothing otherwise.
#[test]
fn the_vise_yaw_row_names_the_quarter_turn_only_while_the_fit_is_on() {
    let mut state = State::new();
    let cmd = camcraft_app::commands::SetStock::new(
        &state.world,
        camcraft_app::stock::StockShape::Box { dx: 60.0, dy: 40.0, dz: 20.0 },
        camcraft_app::schema::Location::default(),
    );
    state.history.execute(&state.world, cmd.expect("stock"));
    state.doc_version += 1;
    state.pending.push_back(CommandKind::BuiltinViseDialog(String::new()));
    let mut h = Harness::builder().with_size(Vec2::new(900.0, 1100.0)).build_ui_state(
        |ui, st: &mut State| {
            st.drain_actions();
            window(ui.ctx(), st);
        },
        state,
    );
    h.run_steps(3);
    assert_eq!(description(&h, "Turn about Z (yaw)"), None, "no hint while the fit is off");
    assert!(h.query_by_label("Jaw opening").is_some(), "by pose the opening is typed");
    h.get_by_label("Fit to the stock (jaws open to it)").click();
    h.run_steps(3);
    let yaw = description(&h, "Turn about Z (yaw)").unwrap_or_default();
    assert!(yaw.contains("Quarter turn"), "yaw hint: {yaw:?}");
    assert!(h.query_by_label("Jaw opening").is_none(), "a fit hides the typed opening");
}

/// The plate dialog's figure and placement rows are seam rows: each label is
/// a label node and each field takes its name.
#[test]
fn the_plate_dialog_rows_name_their_fields() {
    let h = opened(CommandKind::FixturePlateDialog(String::new()));
    for label in ["Length (X)", "Pitch X", "First hole Y", "Thread diameter", "Corner X", "Corner Y", "Top Z", "Turn about Z (yaw)"] {
        let field = h.get_all_by_role_and_label(Role::SpinButton, label).count();
        assert_eq!(field, 1, "{label}: one field named by its row");
    }
}
