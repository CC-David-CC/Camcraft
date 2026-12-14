//! #6370: the Drill Geometry tab shows the selected-hole count with Detect
//! holes beside it, and a depth summary (floor, break-through basis, point
//! extension, deepest tip Z) whose tip Z is the one the generator posts. On
//! the public part `testdata/models/hole_on_pocket_wall.step`.
//! Optional page renders for PR evidence: `CAMCRAFT_DRILL_SUMMARY_EVIDENCE_DIR`.
//! Provenance: our own page law; no vendor material consulted.

use egui_kittest::kittest::Queryable;

use camcraft_app::commands::{AddTool, CreateOperation};
use camcraft_app::model;
use camcraft_app::operation::{self, KindInfo, OpParams, SrcRef};

use crate::egui_app::dialog_tests::{face, page};
use crate::egui_app::holes_page::summary;
use crate::egui_app::op_tabs::SEC_GEO;
use crate::egui_app::test_harness::Harness;
use crate::state::{CommandKind, State, UiTarget};
use super::kind;

const PART: &str = "hole_on_pocket_wall";

fn drill_page() -> Harness<'static, State> {
    let mut st = State::new();
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/models/hole_on_pocket_wall.step");
    st.pending.push_back(CommandKind::ImportFile(path));
    st.settle();
    for (name, tool) in camcraft_app::tools::catalog() {
        st.history.execute(&st.world, AddTool::new(&st.world, name, tool).expect("tool"));
    }
    let tool = operation::tool_gate::fitting_tools(&st.world, &KindInfo::ALL[kind("Drill")]).into_iter().find(|t| t == "DR-0600").expect("DR-0600 fits a drill");
    let mut params = crate::operations::retype(&face(), kind("Drill"));
    if let OpParams::Drill { holes, .. } = &mut params {
        holes.clear();
    }
    let op = CreateOperation::new(&st.world, "Op", &tool, SrcRef::Entity(PART.into()), params).expect("operation");
    st.history.execute(&st.world, op);
    st.pending.push_back(CommandKind::Select(Some("Op".into())));
    st.drain_actions();
    st.ui_target = UiTarget::Operation("Op".into());
    st.sync_ops_ui();
    st.op_tab = SEC_GEO;
    st.op_groups.show_only(st.op_ui.params.kind(), st.op_tab);
    st.properties_shown = true;
    st.panels_open.properties = true;
    let mut h = page(st);
    h.run();
    h
}

fn evidence(h: &mut Harness<'static, State>, name: &str) {
    if let Some(dir) = std::env::var_os("CAMCRAFT_DRILL_SUMMARY_EVIDENCE_DIR") {
        let _gpu = crate::headless_gpu::gpu_guard();
        if let Ok(img) = h.render() {
            let _ = img.save(std::path::PathBuf::from(dir).join(format!("{name}.png")));
        }
    }
}

#[test]
fn an_empty_drill_shows_a_zero_count_and_one_detect_holes_beside_it() {
    let mut h = drill_page();
    evidence(&mut h, "empty");
    assert!(h.query_by_label(&summary::count_text(0)).is_some(), "count of an empty list");
    assert_eq!(h.query_all_by_label("Detect holes").count(), 1, "one Detect holes");
    assert!(h.query_by_label_contains("Deepest tip Z").is_none(), "no summary without holes");
}

#[test]
fn detect_fills_the_count_and_the_summary_tip_is_the_posted_one() {
    let mut h = drill_page();
    h.get_by_label("Detect holes").click();
    h.run();
    evidence(&mut h, "detected");
    let st = h.state();
    let op = model::find_by_name(&st.world, "Op").and_then(|e| model::operation_of(&st.world, &e)).expect("Op");
    // The page draws the draft, so the draft is what the summary reads.
    let op = camcraft_app::schema::Operation { params: st.op_ui.params.clone(), ..op };
    let OpParams::Drill { holes, .. } = &op.params else { panic!("a drill") };
    assert!(!holes.is_empty(), "the part has a hole; status {:?}; direct {:?}", st.status, operation::detect_holes(&st.world, "Op", &op.params, op.setup.as_deref(), &op.src).map(|d| match d.params { OpParams::Drill { holes, cross, .. } => (holes.len(), cross.len(), d.skipped, d.undersize), _ => (0, 0, d.skipped, d.undersize) }));
    assert!(h.query_by_label(&summary::count_text(holes.len())).is_some(), "the count is the list length");
    let (path, _) = operation::generate(&st.world, &op, "Op").expect("the drill generates");
    let note = path.notes.iter().find(|n| n.contains("the deepest to Z")).cloned().expect("the generator says its deepest tip");
    let said = note.rsplit("the deepest to Z").next().unwrap_or("").trim().to_owned();
    let tool = model::find_by_name(&st.world, &op.tool).and_then(|t| model::tool_of(&st.world, &t));
    let OpParams::Drill { cycle, break_through, break_through_from, bottom_z, .. } = &op.params else { panic!("a drill") };
    let s = summary::tip_summary(holes, bottom_z.is_some(), false, *cycle, tool.as_ref(), *break_through, *break_through_from).expect("a summary");
    assert_eq!(camcraft_app::units::len(s.tip_z, camcraft_app::units::Unit::Millimeters, 3), said, "summary tip Z = posted tip Z");
    let line = summary::lines(&s, camcraft_app::units::Unit::Millimeters)[0].clone();
    assert!(h.query_by_label(&line).is_some(), "the page shows {line}");
}

/// Hostile inputs: no summary where no through depth is known, and a
/// non-finite break-through never gives a non-finite tip.
#[test]
fn the_summary_is_refused_where_no_through_depth_is_known() {
    use camcraft_app::drilling::{BreakThroughFrom, CycleChoice, Hole};
    let (_, tool) = camcraft_app::tools::catalog().into_iter().find(|(n, _)| *n == "DR-0600").expect("DR-0600");
    let hole = |through: bool, floor: f64| Hole { xy: camcraft_app::geo2d::Point2::new(0.0, 0.0), radius: 3.0, entry_z: 0.0, floor_z: floor, through, stepped: false };
    let from = BreakThroughFrom::FullDiameter;
    let go = |holes: &[Hole], bottom: bool, lathe: bool, t: Option<&camcraft_app::tools::Tool>, run: Option<f64>, f| summary::tip_summary(holes, bottom, lathe, CycleChoice::Auto, t, run, f);
    let through = [hole(true, 0.0)];
    let s = go(&through, false, false, Some(&tool), Some(1.0), from).expect("through hole");
    assert!((s.point - 1.803).abs() < 1e-3 && (s.tip_z + 2.803).abs() < 1e-3, "{s:?}");
    let tip = go(&through, false, false, Some(&tool), Some(1.0), BreakThroughFrom::Tip).expect("tip");
    assert!(tip.point.abs() < 1e-9 && (tip.tip_z + 1.0).abs() < 1e-9, "{tip:?}");
    assert_eq!(go(&through, false, true, Some(&tool), Some(1.0), from), Some(tip), "a lathe measures to the tip");
    assert!(go(&through, true, false, Some(&tool), None, from).is_none(), "a stated Bottom sets the depth");
    assert!(go(&[hole(false, -5.0)], false, false, Some(&tool), None, from).is_none(), "a blind hole breaks nothing through");
    assert!(go(&[], false, false, Some(&tool), None, from).is_none(), "an empty list");
    assert!(go(&through, false, false, None, None, from).is_none(), "an unknown tool");
    assert!(go(&[hole(true, f64::NAN)], false, false, Some(&tool), None, from).is_none(), "a non-finite floor");
    let nan = go(&through, false, false, Some(&tool), Some(f64::NAN), from).expect("a NaN run reads as none");
    assert!(nan.tip_z.is_finite() && nan.run == 0.0, "{nan:?}");
    let two = [hole(true, -2.0), hole(true, -8.0)];
    assert_eq!(go(&two, false, false, Some(&tool), Some(1.0), from).map(|s| s.floor_z), Some(-8.0), "the deepest hole");
}
