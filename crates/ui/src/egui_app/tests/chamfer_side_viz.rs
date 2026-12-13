//! #6382: the side a 2D Chamfer's Auto resolved is drawn on the picked
//! rings in the viewport before Generate. The pins read the cached world
//! strokes the viewport projects, never pixels.
//!
//! Provenance: our own display law over our own shell; no vendor material
//! consulted.

use camcraft_app::commands::{DxfOptions, ImportDxf};
use camcraft_app::operation::{self, FeatureSel, GeoSel, HeightReference, OpType};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;

use super::*;
use crate::chamfer_side_viz;

const TOOL: &str = "CM-0600-90";

fn dxf() -> &'static str {
    "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n\
     0\nLWPOLYLINE\n8\nouter\n90\n4\n70\n1\n10\n0\n20\n0\n10\n120\n20\n0\n10\n120\n20\n80\n10\n0\n20\n80\n\
     0\nCIRCLE\n8\nbore\n10\n60\n20\n40\n40\n10\n\
     0\nENDSEC\n0\nEOF\n"
}

fn chamfer_state(layer: &str) -> State {
    chamfer_shell(layer).state
}

pub(super) fn chamfer_shell(layer: &str) -> ShellUi {
    let mut sh = ShellUi::blank();
    let st = &mut sh.state;
    st.pending.push_back(CommandKind::SetStock {
        shape: StockShape::Box { dx: 300.0, dy: 240.0, dz: 10.0 },
        pos: [0.0, 0.0, 0.0],
        yaw_deg: 0.0,
    });
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
    st.pending.push_back(CommandKind::AddTool { name: TOOL.into(), tool });
    st.drain_actions();
    let cmd = ImportDxf::from_bytes(&st.world, None, "plate.dxf", dxf().as_bytes(), &DxfOptions::default()).expect("dxf");
    st.history.execute(&st.world, cmd);
    let mut params = operation::seed_params(OpType::Chamfer2D.ordinal());
    if let OpParams::Chamfer2D { top_z, clearance_z, .. } = &mut params {
        *top_z = Height::of(HeightReference::TopOfStock, 0.0);
        *clearance_z = Height::of(HeightReference::TopOfStock, 10.0);
    }
    let pick = GeoSel { entity: "plate".into(), feature: FeatureSel::SketchLayer(layer.into()) };
    st.pending.push_back(CommandKind::CreateOperation {
        name: "Chamfer1".into(),
        tool: TOOL.into(),
        src: SrcRef::Selection(vec![pick]),
        params,
    });
    st.pending.push_back(CommandKind::Select(Some("Chamfer1".into())));
    st.drain_actions();
    st.sync_ops_ui();
    sh
}

/// How many arrows point into the ring, and how many out of it, given the
/// ring's centre (the shaft runs from its foot to its tip).
fn into_and_out(strokes: &[chamfer_side_viz::Stroke3], c: [f64; 2]) -> (usize, usize) {
    let (mut into, mut out) = (0, 0);
    for (a, b) in strokes.iter().step_by(3) {
        let (da, db) = ((a[0] - c[0]).hypot(a[1] - c[1]), (b[0] - c[0]).hypot(b[1] - c[1]));
        if db < da { into += 1 } else { out += 1 }
    }
    (into, out)
}

/// The verdict the properties note reads, for the committed picks.
fn side_of(st: &State) -> Option<bool> {
    let op = model::find_by_name(&st.world, "Chamfer1").and_then(|e| model::operation_of(&st.world, &e)).expect("op");
    operation::contour_auto_side(&st.world, op.setup.as_deref(), &op.src, &st.op_ui.params)
}

fn set_side(st: &mut State, side: camcraft_app::machining2d::Side) {
    if let OpParams::Chamfer2D { side: s, .. } = &mut st.op_ui.params {
        *s = side;
    }
}

#[test]
fn the_arrows_follow_the_side_auto_resolved_on_each_ring() {
    for (layer, centre, want) in [("bore", [60.0, 40.0], true), ("outer", [60.0, 40.0], false)] {
        let st = chamfer_state(layer);
        let side = side_of(&st).unwrap_or_else(|| panic!("{layer}: Auto resolves a side"));
        assert_eq!(side, want, "{layer}: a bore reads Inside, an outline Outside");
        let strokes = chamfer_side_viz::strokes(&st);
        assert!(!strokes.is_empty(), "{layer}: the picked ring carries arrows");
        assert_eq!(strokes.len() % 3, 0, "{layer}: a shaft and two head strokes each");
        let (into, out) = into_and_out(&strokes, centre);
        if side {
            assert!(into > 0 && out == 0, "{layer}: Inside points into the ring ({into} in, {out} out)");
        } else {
            assert!(out > 0 && into == 0, "{layer}: Outside points out of the ring ({into} in, {out} out)");
        }
    }
}

#[test]
fn a_chosen_side_or_no_picks_draws_no_arrows_and_a_still_frame_builds_none() {
    let mut st = chamfer_state("bore");
    let first = chamfer_side_viz::strokes(&st);
    assert!(!first.is_empty());
    let builds = crate::pick_highlight::lock(&st).side.builds;
    for _ in 0..4 {
        let again = chamfer_side_viz::strokes(&st);
        assert!(std::sync::Arc::ptr_eq(&first, &again), "a still frame reads the cache");
    }
    assert_eq!(crate::pick_highlight::lock(&st).side.builds, builds, "a still frame builds no arrows");
    set_side(&mut st, camcraft_app::machining2d::Side::Inside);
    assert!(chamfer_side_viz::strokes(&st).is_empty(), "a side the user chose is the page's word, no Auto arrows");
    set_side(&mut st, camcraft_app::machining2d::Side::Auto);
    assert_eq!(chamfer_side_viz::strokes(&st).len(), first.len(), "Auto again draws the same arrows");
}
