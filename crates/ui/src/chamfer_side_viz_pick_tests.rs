//! #6858 review: the Chamfer's side arrows belong to the Chamfer's own
//! picks. While another collector owns the drawn picks (the Setups face
//! picker), the open Chamfer draws no arrows on them.
//!
//! Provenance: our own display law; no vendor material consulted.

use camcraft_app::model;
use camcraft_app::operation::{FeatureSel, GeoSel};

use super::tests::{self, chamfer_state};
use super::*;

fn layer(name: &str) -> GeoSel {
    GeoSel { entity: "plate".into(), feature: FeatureSel::SketchLayer(name.into()) }
}

#[test]
fn a_setup_collector_owning_the_drawn_picks_gets_no_chamfer_arrows() {
    let mut st = chamfer_state("bore");
    assert!(!strokes(&st).is_empty(), "the Chamfer's own bore carries arrows");
    // The Setups face picker collects while the Chamfer stays open.
    crate::plane_pick::arm(&mut st, "Setup1");
    st.plane_pick.as_mut().expect("armed").picks.push(layer("outer"));
    assert_eq!(crate::interact::shown_picks(&st), vec![layer("outer")], "the collector's pick is the drawn one");
    assert!(strokes(&st).is_empty(), "an unrelated ring carries no arrows of this Chamfer");
    let mut marks = 0;
    for_each_mark(&st, 1.5, |_, _, _| marks += 1);
    assert_eq!(marks, 0, "and nothing is painted");
    // The collector ends: the Chamfer's own picks draw again.
    crate::plane_pick::disarm(&mut st);
    assert!(!strokes(&st).is_empty(), "the bore's arrows return");
}

/// Every closed chain of the plate's top, as picks: the outer edge, then the bore.
fn top_rings(st: &State) -> Vec<GeoSel> {
    use camcraft_app::geometry::feature;
    let e = model::find_by_name(&st.world, "part").expect("part");
    let f = model::features_of(&st.world, &e).expect("features");
    let mut picks = Vec::new();
    for c in feature::chains(&f) {
        let pts = feature::chain_points(&f, &c);
        if c.closed && !pts.is_empty() && pts.iter().all(|p| (p[2] - tests::TOP).abs() < 1e-9) {
            picks.push(GeoSel { entity: "part".into(), feature: FeatureSel::Chain(c.id) });
        }
    }
    picks
}

/// #6858 review: an annular selection (outer edge and bore) has one side
/// for the region. At the bore the region's outside is the hole, so the
/// arrows follow the same rule as generation's offset and point into the
/// hole when the region side is Outside.
#[test]
fn an_annulus_selection_turns_the_bore_arrows_with_the_hole() {
    let mut st = tests::model_state(false);
    let rings = top_rings(&st);
    assert_eq!(rings.len(), 2, "the top has an outer edge and a bore");
    st.pending.push_back(crate::state::CommandKind::SetOperationGeometry { name: "Chamfer1".into(), items: rings });
    st.drain_actions();
    st.sync_ops_ui();
    let side = tests::side_of(&st).expect("Auto resolves a side for the annulus");
    let strokes = strokes(&st);
    let centre = [tests::CX, tests::CY];
    let (bore, outer): (Vec<_>, Vec<_>) = strokes.chunks(3).partition(|c| (c[0].0[0] - centre[0]).hypot(c[0].0[1] - centre[1]) < tests::R + 1.0);
    let (b_in, b_out) = tests::into_and_out(&bore.concat(), centre);
    let (o_in, o_out) = tests::into_and_out(&outer.concat(), centre);
    assert!(b_in + b_out > 0 && o_in + o_out > 0, "both rings carry arrows");
    if side {
        assert!(o_in > 0 && o_out == 0, "region Inside: the outer edge points in ({o_in} in, {o_out} out)");
        assert!(b_out > 0 && b_in == 0, "region Inside: the bore points out of the hole ({b_in} in, {b_out} out)");
    } else {
        assert!(o_out > 0 && o_in == 0, "region Outside: the outer edge points out ({o_in} in, {o_out} out)");
        assert!(b_in > 0 && b_out == 0, "region Outside: the bore points into the hole ({b_in} in, {b_out} out)");
    }
}

#[test]
fn nested_rings_alternate_and_stacked_rings_do_not_nest() {
    let sq = |lo: f64, hi: f64, z: f64| vec![[lo, lo, z], [hi, lo, z], [hi, hi, z], [lo, hi, z]];
    let hl = |rings: Vec<Vec<[f64; 3]>>| ResolvedHighlights {
        id: 1,
        polylines: rings.into_iter().map(|pts| crate::pick_highlight::WorldPolyline { pts, closed: true }).collect(),
        vertices: Vec::new(),
    };
    // Three nested squares, region Inside: in, out, in.
    let s = build(&hl(vec![sq(0.0, 60.0, 0.0), sq(10.0, 50.0, 0.0), sq(20.0, 40.0, 0.0)]), true);
    let dirs: Vec<bool> = s.chunks(3).map(|c| {
        let ((a, b), centre) = (c[0], [30.0, 30.0]);
        (b[0] - centre[0]).hypot(b[1] - centre[1]) < (a[0] - centre[0]).hypot(a[1] - centre[1])
    }).collect();
    assert_eq!(dirs.len(), 12, "four arrows on each ring");
    assert!(dirs[0..4].iter().all(|d| *d) && dirs[4..8].iter().all(|d| !*d) && dirs[8..12].iter().all(|d| *d), "{dirs:?}");
    // The same square at another level is no container.
    let s = build(&hl(vec![sq(0.0, 60.0, 0.0), sq(10.0, 50.0, 5.0)]), true);
    assert!(s.chunks(3).all(|c| (c[0].1[0] - 30.0).hypot(c[0].1[1] - 30.0) < (c[0].0[0] - 30.0).hypot(c[0].0[1] - 30.0)), "two stacked rings both point in");
}
