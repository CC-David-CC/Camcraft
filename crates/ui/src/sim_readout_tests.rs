//! #6372: the pure parts of the playback readout (depth per operation, the
//! text of each field). Every assertion reads the whole text or the whole
//! vector, so a value in the wrong place goes red. The world-backed
//! readout is tested in `egui_app/tests/playback_card/readout.rs`.
//! Provenance: our own tests over our own readout.

use camcraft_app::cl::{ArcMove, ArcPlane};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::Point3;
use camcraft_app::sim::{Script, Seg};
use camcraft_app::units::Unit;

use crate::egui_app::issues_card::checks::Verdict;
use crate::sim_readout::{Deepest, Tail, deepest_by_op, tail_text, tip_text};

fn seg(op: usize, from: [f64; 3], to: [f64; 3], feed: Option<f64>) -> Seg {
    Seg {
        from: Point3::new(from[0], from[1], from[2]),
        to: Point3::new(to[0], to[1], to[2]),
        arc: None,
        secs: 1.0,
        dwell: 0.0,
        feed,
        op,
        abc: ([0.0; 3], [0.0; 3]),
        pl: 1.0,
        rl: 0.0,
        rot: None,
        work: None,
    }
}

fn script(ops: usize, segs: Vec<Seg>) -> Script {
    let mut sc = Script { ops: (0..ops).map(|i| format!("Op{i}")).collect(), ..Default::default() };
    sc.segs = segs;
    sc
}

#[test]
fn each_operation_keeps_its_own_lowest_fed_z_and_a_rapid_never_counts() {
    let sc = script(
        3,
        vec![
            seg(0, [0.0, 0.0, 5.0], [0.0, 0.0, -10.0], None),
            seg(0, [0.0, 0.0, 5.0], [0.0, 0.0, -3.0], Some(300.0)),
            seg(0, [0.0, 0.0, -3.0], [0.0, 0.0, -5.0], Some(300.0)),
            seg(1, [0.0, 0.0, 9.0], [0.0, 0.0, -1.0], Some(300.0)),
            seg(2, [0.0, 0.0, 0.0], [0.0, 0.0, -20.0], None),
        ],
    );
    assert_eq!(deepest_by_op(&sc), vec![Some(-5.0), Some(-1.0), None], "op 2 only rapids: no cut");
}

#[test]
fn a_move_of_another_operation_index_is_ignored_not_misfiled() {
    let sc = script(1, vec![seg(0, [0.0; 3], [0.0, 0.0, -2.0], Some(1.0)), seg(7, [0.0; 3], [0.0, 0.0, -9.0], Some(1.0))]);
    assert_eq!(deepest_by_op(&sc), vec![Some(-2.0)], "a seg that names no operation of the script is skipped");
}

#[test]
fn a_non_finite_point_is_skipped_and_never_the_depth() {
    let nan = f64::NAN;
    let all_nan = script(1, vec![seg(0, [0.0, 0.0, nan], [0.0, 0.0, nan], Some(1.0))]);
    assert_eq!(deepest_by_op(&all_nan), vec![None], "only non-finite points: no depth, not NaN");
    let low = script(1, vec![seg(0, [0.0, 0.0, f64::NEG_INFINITY], [0.0, 0.0, -4.0], Some(1.0))]);
    assert_eq!(deepest_by_op(&low), vec![Some(-4.0)], "-inf is not a depth");
    let from_nan = script(1, vec![seg(0, [0.0, 0.0, nan], [0.0, 0.0, -4.0], Some(1.0))]);
    assert_eq!(deepest_by_op(&from_nan), vec![Some(-4.0)]);
}

#[test]
fn a_helix_and_a_vertical_arc_read_their_endpoint_low() {
    let mut helix = seg(0, [10.0, 0.0, 2.0], [0.0, 10.0, -3.0], Some(1.0));
    helix.arc = Some(ArcMove { center: Point2::new(0.0, 0.0), ccw: true, plane: ArcPlane::Xy });
    let mut vertical = seg(1, [10.0, 0.0, 0.0], [0.0, 0.0, -4.0], Some(1.0));
    vertical.arc = Some(ArcMove { center: Point2::new(-4.0, 0.0), ccw: false, plane: ArcPlane::Xz });
    assert_eq!(deepest_by_op(&script(2, vec![helix, vertical])), vec![Some(-3.0), Some(-4.0)]);
}

#[test]
fn the_tip_field_names_a_rapid_and_refuses_a_frame_it_cannot_state() {
    assert_eq!(tip_text(Some(-2.5), true, Unit::Millimeters), "Tip Z -2.500 mm (rapid)");
    assert_eq!(tip_text(Some(1.0), false, Unit::Millimeters), "Tip Z 1.000 mm");
    assert_eq!(tip_text(Some(-5.0), false, Unit::Inches), "Tip Z -0.19685 in");
    assert_eq!(tip_text(None, false, Unit::Millimeters), "Tip Z not posted (flipped Z or tilted WCS)");
}

#[test]
fn the_tail_states_each_field_in_order_and_leaves_out_what_it_does_not_know() {
    let full = Tail { wcs: Some("G55".into()), deepest: Some(Deepest::Z(-15.0)), fixture: Some(Verdict::DidNotRun), unit: Unit::Millimeters };
    assert_eq!(tail_text(&full), "WCS G55 \u{b7} Deepest cut Z -15.000 mm \u{b7} Fixture did not run");
    let none = Tail { deepest: Some(Deepest::NoCut), fixture: Some(Verdict::Passed), ..full.clone() };
    assert_eq!(tail_text(&none), "WCS G55 \u{b7} Deepest cut Z none \u{b7} Fixture passed");
    let unposted = Tail { deepest: Some(Deepest::NotPosted), fixture: Some(Verdict::Failed), ..full.clone() };
    assert_eq!(tail_text(&unposted), "WCS G55 \u{b7} Deepest cut Z not posted \u{b7} Fixture failed");
    let bare = Tail { wcs: None, deepest: None, fixture: None, unit: Unit::Millimeters };
    assert_eq!(tail_text(&bare), "", "before the first move there is nothing to add");
    let inch = Tail { unit: Unit::Inches, ..full };
    assert!(inch.deepest == Some(Deepest::Z(-15.0)) && tail_text(&inch).contains("Deepest cut Z -0.59055 in"), "{}", tail_text(&inch));
}
