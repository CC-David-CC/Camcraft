//! #6372: the playback readout (tip Z, work offset, deepest cut, fixture
//! verdict). Every assertion reads the whole text, so a value in the wrong
//! place goes red.
//! Provenance: our own tests over our own readout.

use camcraft_app::geometry::Point3;
use camcraft_app::sim::{Script, Seg};
use camcraft_app::units::Unit;

use crate::egui_app::issues_card::checks::{Check, CheckRow, Verdict};
use crate::sim_readout::{SimFacts, deepest_cut_z, fixture_phrase, line};

fn seg(from: [f64; 3], to: [f64; 3], feed: Option<f64>) -> Seg {
    Seg {
        from: Point3::new(from[0], from[1], from[2]),
        to: Point3::new(to[0], to[1], to[2]),
        arc: None,
        secs: 1.0,
        dwell: 0.0,
        feed,
        op: 0,
        abc: ([0.0; 3], [0.0; 3]),
        pl: 1.0,
        rl: 0.0,
        rot: None,
        work: None,
    }
}

/// A rapid to Z-10 (not a cut), a cut to Z-3, a cut on down to Z-5.
fn script() -> Script {
    let mut sc = Script { ops: vec!["Pocket1".into()], ..Default::default() };
    sc.segs.push(seg([0.0, 0.0, 5.0], [0.0, 0.0, -10.0], None));
    sc.segs.push(seg([0.0, 0.0, 5.0], [0.0, 0.0, -3.0], Some(300.0)));
    sc.segs.push(seg([0.0, 0.0, -3.0], [0.0, 0.0, -5.0], Some(300.0)));
    sc.cum = vec![1.0, 2.0, 3.0];
    sc.total = 3.0;
    sc
}

fn facts() -> SimFacts {
    SimFacts { deepest_cut_z: deepest_cut_z(&script()), wcs: vec![Some("G55".into())] }
}

fn row(check: Check, verdict: Verdict) -> CheckRow {
    CheckRow { check, verdict, cause: String::new() }
}

#[test]
fn the_deepest_cut_ignores_a_rapid_and_reads_the_lowest_fed_move() {
    assert_eq!(deepest_cut_z(&script()), Some(-5.0), "the rapid's -10 is not a cut");
    let mut rapid_only = Script::default();
    rapid_only.segs.push(seg([0.0; 3], [0.0, 0.0, -9.0], None));
    assert_eq!(deepest_cut_z(&rapid_only), None, "no cut, no depth");
    let mut nan = Script::default();
    nan.segs.push(seg([0.0; 3], [0.0, 0.0, f64::NAN], Some(1.0)));
    assert_eq!(deepest_cut_z(&nan), Some(0.0), "a non-finite point is skipped");
}

#[test]
fn the_tip_z_and_the_deepest_cut_read_one_script() {
    let sc = script();
    // At the end of the last cut the tip is at the deepest Z: the same
    // number, from the same segments.
    let l = line(&sc, 3.0, Unit::Millimeters, &facts(), &[]);
    assert_eq!(l, "Tip Z -5.000 mm \u{b7} WCS G55 \u{b7} Deepest cut Z -5.000 mm");
    // Mid second cut: the tip is above the deepest cut.
    let m = line(&sc, 1.5, Unit::Millimeters, &facts(), &[]);
    assert_eq!(m, "Tip Z 1.000 mm \u{b7} WCS G55 \u{b7} Deepest cut Z -5.000 mm");
}

#[test]
fn a_rapid_is_named_and_a_cut_is_not() {
    let sc = script();
    let r = line(&sc, 0.5, Unit::Millimeters, &facts(), &[]);
    assert_eq!(r, "Tip Z -2.500 mm (rapid) \u{b7} WCS G55 \u{b7} Deepest cut Z -5.000 mm");
    let c = line(&sc, 1.5, Unit::Millimeters, &facts(), &[]);
    assert!(!c.contains("(rapid)"), "{c}");
}

#[test]
fn the_readout_rides_the_unit_lens_and_says_when_nothing_cuts() {
    let sc = script();
    let i = line(&sc, 3.0, Unit::Inches, &facts(), &[]);
    assert!(i.starts_with("Tip Z -0.19685 in") && i.contains("Deepest cut Z -0.19685 in"), "{i}");
    let none = SimFacts { deepest_cut_z: None, wcs: vec![None] };
    let n = line(&sc, 3.0, Unit::Millimeters, &none, &[]);
    assert_eq!(n, "Tip Z -5.000 mm \u{b7} Deepest cut Z none", "no WCS is left out, not guessed");
}

#[test]
fn the_fixture_verdict_is_the_fixture_row_and_no_other() {
    let rows = [row(Check::Collision, Verdict::Failed), row(Check::Travel, Verdict::DidNotRun), row(Check::Fixture, Verdict::Passed)];
    assert_eq!(fixture_phrase(&rows).as_deref(), Some("Fixture check passed"));
    let rows = [row(Check::Collision, Verdict::Passed), row(Check::Fixture, Verdict::DidNotRun)];
    assert_eq!(fixture_phrase(&rows).as_deref(), Some("Fixture check did not run"));
    assert_eq!(fixture_phrase(&[row(Check::Collision, Verdict::Failed)]), None);
    let l = line(&script(), 3.0, Unit::Millimeters, &facts(), &rows);
    assert!(l.ends_with("Deepest cut Z -5.000 mm \u{b7} Fixture check did not run"), "{l}");
}
