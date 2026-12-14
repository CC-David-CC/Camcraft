//! #6370: the Drill Geometry tab at the smallest supported window, 1280x720:
//! the hole count, Detect holes and the depth summary all stay inside the
//! screen, with the list empty and with the detected hole of the public part
//! `testdata/models/hole_on_pocket_wall.step`. Optional page renders for PR
//! evidence: `CAMCRAFT_DRILL_SUMMARY_EVIDENCE_DIR`.
//! Provenance: our own page law; no vendor material consulted.
use super::*;
use camcraft_app::commands::{AddTool, CreateOperation};
use camcraft_app::operation::KindInfo;

fn shell(detect: bool) -> Harness<'static, ShellUi> {
    let mut h = Harness::builder().with_size(Vec2::new(1280.0, 720.0)).build_ui_state(frame, ShellUi::blank());
    let st = &mut h.state_mut().state;
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models/hole_on_pocket_wall.step");
    st.pending.push_back(CommandKind::ImportFile(path));
    st.settle();
    for (name, tool) in camcraft_app::tools::catalog() {
        st.history.execute(&st.world, AddTool::new(&st.world, name, tool).expect("tool"));
    }
    let drill = KindInfo::ALL.iter().position(|k| k.label == "Drill").expect("Drill");
    let mut params = crate::operations::retype(&crate::egui_app::dialog_tests::face(), drill);
    if let OpParams::Drill { holes, .. } = &mut params {
        holes.clear();
    }
    let op = CreateOperation::new(&st.world, "Op", "DR-0600", SrcRef::Entity("hole_on_pocket_wall".into()), params).expect("operation");
    st.history.execute(&st.world, op);
    crate::actions::target(st, UiTarget::Operation("Op".into()));
    st.op_tab = super::super::op_tabs::SEC_GEO;
    if detect {
        st.detect_holes("Op");
        st.drain_actions();
    }
    h.run_steps(4);
    h
}

fn evidence(h: &mut Harness<'static, ShellUi>, name: &str) {
    if let Some(dir) = std::env::var_os("CAMCRAFT_DRILL_SUMMARY_EVIDENCE_DIR") {
        let _gpu = crate::headless_gpu::gpu_guard();
        if let Ok(img) = h.render() {
            let _ = img.save(std::path::PathBuf::from(dir).join(format!("{name}.png")));
        }
    }
}

#[test]
fn the_drill_geometry_rows_fit_a_1280_by_720_window_empty_and_with_a_hole() {
    let _g = snapshot_guard();
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(1280.0, 720.0));
    for (detect, name) in [(false, "fit-empty"), (true, "fit-detected")] {
        let mut h = shell(detect);
        evidence(&mut h, &format!("1280x720-{name}"));
        let shown = structural::painted(&h);
        let mut want = vec!["Detect holes".to_owned()];
        want.push(if detect { "Selected holes: 1".to_owned() } else { "Selected holes: 0".to_owned() });
        if detect {
            want.push("Deepest tip Z -2.803".to_owned());
        }
        for text in want {
            let n = h.query_by_label(&text).unwrap_or_else(|| panic!("{name}: no {text:?}; painted {shown:?}"));
            assert!(screen.contains_rect(n.rect()), "{name}: {text:?} at {:?} is off the 1280x720 screen", n.rect());
        }
    }
}
