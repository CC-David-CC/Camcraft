//! #6382: the side a 2D Chamfer's Auto resolved is drawn on the picked
//! rings in the viewport before Generate. The pins read the cached world
//! strokes the viewport projects, never pixels. The counting allocator
//! below pins that a still frame of the draw path costs no more than the
//! one memo hit the properties note makes (it clones nothing more).
//!
//! Provenance: our own display law over our own shell; no vendor material
//! consulted.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::Arc;

use camcraft_app::commands::{DxfOptions, ImportDxf};
use camcraft_app::machining2d::Side;
use camcraft_app::model;
use camcraft_app::operation::{self, FeatureSel, GeoSel, Height, HeightReference, OpParams, OpType, SrcRef};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::catalog;

use super::*;
use crate::pick_highlight::{ResolvedHighlights, WorldPolyline};
use crate::state::{CommandKind, State};

thread_local! {
    static COUNTING: Cell<bool> = const { Cell::new(false) };
    static ALLOCS: Cell<u64> = const { Cell::new(0) };
}

struct Counting;

// SAFETY: forwards every call to the system allocator unchanged; it only
// counts allocations of the thread that turned the count on.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        if COUNTING.try_with(Cell::get).unwrap_or(false) {
            let _ = ALLOCS.try_with(|n| n.set(n.get() + 1));
        }
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        unsafe { System.dealloc(p, l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        if COUNTING.try_with(Cell::get).unwrap_or(false) {
            let _ = ALLOCS.try_with(|c| c.set(c.get() + 1));
        }
        unsafe { System.realloc(p, l, n) }
    }
}

#[global_allocator]
static ALLOC: Counting = Counting;

/// How many allocations `f` makes on this thread.
fn allocs(f: impl FnOnce()) -> u64 {
    ALLOCS.with(|n| n.set(0));
    COUNTING.with(|c| c.set(true));
    f();
    COUNTING.with(|c| c.set(false));
    ALLOCS.with(Cell::get)
}

const TOOL: &str = "CM-0600-90";

/// A counter-clockwise outline, a bore, a clockwise square, an open run.
fn dxf() -> &'static str {
    "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n\
     0\nLWPOLYLINE\n8\nouter\n90\n4\n70\n1\n10\n0\n20\n0\n10\n120\n20\n0\n10\n120\n20\n80\n10\n0\n20\n80\n\
     0\nCIRCLE\n8\nbore\n10\n60\n20\n40\n40\n10\n\
     0\nLWPOLYLINE\n8\ncwbox\n90\n4\n70\n1\n10\n150\n20\n100\n10\n150\n20\n130\n10\n180\n20\n130\n10\n180\n20\n100\n\
     0\nLWPOLYLINE\n8\nrun\n90\n3\n70\n0\n10\n200\n20\n20\n10\n230\n20\n20\n10\n230\n20\n50\n\
     0\nENDSEC\n0\nEOF\n"
}

fn state_with(layers: &[&str]) -> State {
    let mut st = State::new();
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
    st.pending.push_back(CommandKind::CreateOperation {
        name: "Chamfer1".into(),
        tool: TOOL.into(),
        src: SrcRef::Selection(picks(layers)),
        params,
    });
    st.pending.push_back(CommandKind::Select(Some("Chamfer1".into())));
    st.drain_actions();
    st.sync_ops_ui();
    st
}

fn picks(layers: &[&str]) -> Vec<GeoSel> {
    layers.iter().map(|l| GeoSel { entity: "plate".into(), feature: FeatureSel::SketchLayer((*l).into()) }).collect()
}

fn chamfer_state(layer: &str) -> State {
    state_with(&[layer])
}

fn repick(st: &mut State, layers: &[&str]) {
    st.pending.push_back(CommandKind::SetOperationGeometry { name: "Chamfer1".into(), items: picks(layers) });
    st.drain_actions();
    st.sync_ops_ui();
}

/// The verdict the properties note reads, for the committed picks.
fn side_of(st: &State) -> Option<bool> {
    let op = model::find_by_name(&st.world, "Chamfer1").and_then(|e| model::operation_of(&st.world, &e)).expect("op");
    operation::contour_auto_side(&st.world, op.setup.as_deref(), &op.src, &st.op_ui.params)
}

fn set_side(st: &mut State, side: Side) {
    if let OpParams::Chamfer2D { side: s, .. } = &mut st.op_ui.params {
        *s = side;
    }
}

/// How many arrows point into the ring, and how many out of it, given the
/// ring's centre (the shaft runs from its foot to its tip).
fn into_and_out(strokes: &[Stroke3], c: [f64; 2]) -> (usize, usize) {
    let (mut into, mut out) = (0, 0);
    for (a, b) in strokes.iter().step_by(3) {
        let (da, db) = ((a[0] - c[0]).hypot(a[1] - c[1]), (b[0] - c[0]).hypot(b[1] - c[1]));
        if db < da {
            into += 1;
        } else {
            out += 1;
        }
    }
    (into, out)
}

fn ring_hl(id: u64, pts: &[[f64; 3]], closed: bool) -> ResolvedHighlights {
    ResolvedHighlights { id, polylines: vec![WorldPolyline { pts: pts.to_vec(), closed }], vertices: Vec::new() }
}

const SQUARE_CCW: [[f64; 3]; 4] = [[0.0, 0.0, 0.0], [20.0, 0.0, 0.0], [20.0, 20.0, 0.0], [0.0, 20.0, 0.0]];

#[test]
fn the_arrows_follow_the_side_auto_resolved_on_each_ring() {
    for (layer, centre, want) in [("bore", [60.0, 40.0], true), ("outer", [60.0, 40.0], false)] {
        let st = chamfer_state(layer);
        let side = side_of(&st).unwrap_or_else(|| panic!("{layer}: Auto resolves a side"));
        assert_eq!(side, want, "{layer}: a bore reads Inside, an outline Outside");
        let strokes = strokes(&st);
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

/// A clockwise ring (the reversed pick): the arrows still lie on the true
/// inside or outside, since the side is read off the ring's own winding.
#[test]
fn a_clockwise_ring_points_the_same_way_in_space() {
    let cw: Vec<[f64; 3]> = SQUARE_CCW.iter().rev().copied().collect();
    let c = [10.0, 10.0];
    for (inside, ring) in [(true, &cw), (false, &cw), (true, &SQUARE_CCW.to_vec()), (false, &SQUARE_CCW.to_vec())] {
        let strokes = build(&ring_hl(1, ring, true), inside);
        assert!(!strokes.is_empty());
        let (into, out) = into_and_out(&strokes, c);
        if inside {
            assert!(into > 0 && out == 0, "inside: {into} in, {out} out");
        } else {
            assert!(out > 0 && into == 0, "outside: {into} in, {out} out");
        }
    }
}

/// The importer turns a drawn clockwise polyline counter-clockwise, so a
/// clockwise ring reaches `build` only from a model edge: the arm is pinned
/// on `build` itself above.
#[test]
fn an_open_run_a_tilted_ring_and_a_degenerate_ring_draw_nothing() {
    assert!(build(&ring_hl(1, &SQUARE_CCW, false), true).is_empty(), "an open chain");
    assert!(build(&ring_hl(1, &SQUARE_CCW[..2], true), true).is_empty(), "two points");
    let tilted = [[0.0, 0.0, 0.0], [20.0, 0.0, 0.0], [20.0, 20.0, 10.0], [0.0, 20.0, 10.0]];
    assert!(build(&ring_hl(1, &tilted, true), true).is_empty(), "a tilted ring has no XY side");
    // The flat test is about spread, not level: a ring at Z 7.5 draws, and
    // the edge of the tolerance decides.
    let at = |z0: f64, dz: f64| [[0.0, 0.0, z0], [20.0, 0.0, z0], [20.0, 20.0, z0 + dz], [0.0, 20.0, z0]];
    assert!(!build(&ring_hl(1, &at(7.5, 0.0), true), true).is_empty(), "a flat ring at Z 7.5 draws");
    assert!(!build(&ring_hl(1, &at(7.5, 0.9e-4), true), true).is_empty(), "a spread just inside the tolerance (1e-4) still draws");
    assert!(build(&ring_hl(1, &at(7.5, 1.1e-4), true), true).is_empty(), "a spread just past the tolerance draws nothing");
    let line = [[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [20.0, 0.0, 0.0]];
    assert!(build(&ring_hl(1, &line, true), true).is_empty(), "a ring of no area");
    let st = chamfer_state("run");
    assert!(strokes(&st).is_empty(), "a picked open run draws nothing");
}

#[test]
fn a_refused_verdict_draws_nothing() {
    let st = state_with(&["bore", "outer"]);
    assert_eq!(side_of(&st), None, "rings that disagree give no verdict");
    assert!(strokes(&st).is_empty(), "no verdict, no arrows");
}

#[test]
fn the_cache_key_is_the_outline_and_the_verdict() {
    let mut slot = SideSlot::default();
    let a = cached(&mut slot, &ring_hl(1, &SQUARE_CCW, true), true);
    assert_eq!(slot.builds, 1);
    let again = cached(&mut slot, &ring_hl(1, &SQUARE_CCW, true), true);
    assert!(Arc::ptr_eq(&a, &again) && slot.builds == 1, "the same input reads the cache");
    let flipped = cached(&mut slot, &ring_hl(1, &SQUARE_CCW, true), false);
    assert_eq!(slot.builds, 2, "a new verdict rebuilds");
    assert_ne!(*a, *flipped, "and the arrows turn");
    cached(&mut slot, &ring_hl(2, &SQUARE_CCW, true), false);
    assert_eq!(slot.builds, 3, "a new outline rebuilds");
}

#[test]
fn a_changed_pick_or_side_moves_the_arrows_on_one_state() {
    let mut st = chamfer_state("bore");
    let bore = strokes(&st);
    let b0 = pick_highlight::lock(&st).side.builds;
    repick(&mut st, &["outer"]);
    let outer = strokes(&st);
    assert_eq!(pick_highlight::lock(&st).side.builds, b0 + 1, "a new pick builds once");
    assert_ne!(*bore, *outer, "and the arrows follow the new ring");
    set_side(&mut st, Side::Inside);
    assert!(strokes(&st).is_empty(), "a side the user chose is the page's word, no Auto arrows");
    set_side(&mut st, Side::Auto);
    assert_eq!(*strokes(&st), *outer, "Auto again draws the same arrows");
}

#[test]
fn a_still_frame_of_the_draw_path_builds_nothing_and_clones_no_operation() {
    let st = chamfer_state("bore");
    let mut marks = 0;
    for_each_mark(&st, 1.5, |_, _, _| marks += 1); // warm: one build
    assert!(marks > 0, "the arrows project to the screen");
    let builds = pick_highlight::lock(&st).side.builds;
    let walks = operation::selection_walks();
    // The floor: the one memo hit the properties note makes each frame, and
    // the selection outline's own per-frame key read. More than that is a
    // clone of the operation.
    let op = model::find_by_name(&st.world, "Chamfer1").and_then(|e| model::operation_of(&st.world, &e)).expect("op");
    let floor = allocs(|| {
        let _ = operation::contour_auto_side(&st.world, op.setup.as_deref(), &op.src, &st.op_ui.params);
        let _ = pick_highlight::resolved_selected(&st);
    });
    let frame = allocs(|| {
        for_each_mark(&st, 1.5, |_, _, _| {});
    });
    assert_eq!(pick_highlight::lock(&st).side.builds, builds, "a still frame builds no arrows");
    assert_eq!(operation::selection_walks(), walks, "a still frame walks no selection");
    assert!(frame <= floor, "the draw path allocates {frame}, the memo hit and the outline read {floor}: it clones more");
}

#[test]
fn a_non_auto_chamfer_costs_a_frame_nothing() {
    let mut st = chamfer_state("bore");
    set_side(&mut st, Side::Outside);
    assert_eq!(allocs(|| for_each_mark(&st, 1.5, |_, _, _| {})), 0);
}
