//! The full-width marks as independent work items (#4444): any order of
//! the work gives the same guide as the serial loop, bit for bit; a runner
//! that loses or reorders a result is refused by name; the caller's check
//! stops the work with its own refusal.

use super::guide_kit::{around, circle, outline, p, pocket, rect};
use camcraft_pathkernel::guide::{Circle, GuideChoice, GuidePlanner, GuideSet, RingPlanner, RingRef, RingsChoice};
use camcraft_pathkernel::{KernelRegion, Refusal, Verdict};

const TOL: f64 = 1e-3;

fn rings(reference: RingRef, first: f64, step: f64, count: Option<u32>) -> GuideChoice {
    GuideChoice::Rings(RingsChoice::new(reference, first, step, None, count).unwrap())
}

/// The cases of the ring planner: disc, waist (full-width stretches and
/// clean-up rings), clean-up rings, a ring count, rings that end at the
/// stock edge, an open ring in a bay, exact circle rings, and a refusal.
fn cases() -> Vec<(&'static str, KernelRegion, GuideChoice)> {
    let disc = || pocket(circle(0.0, 0.0, 20.0, 256), vec![], 3.0);
    let waist = || pocket(outline(&[circle(-25.0, 0.0, 15.0, 192), circle(25.0, 0.0, 15.0, 192), rect(-12.0, -4.0, 12.0, 4.0)]), vec![], 2.0);
    let bay = vec![p(-20.0, -10.0), p(-3.0, -10.0), p(-3.0, 6.0), p(3.0, 6.0), p(3.0, -10.0), p(20.0, -10.0), p(20.0, 10.0), p(-20.0, 10.0)];
    let circ = Circle::new(p(0.0, 0.0), 17.0).unwrap();
    vec![
        ("disc", disc(), rings(RingRef::Boundary, 0.0, 4.0, None)),
        ("disc clean-up", disc(), rings(RingRef::Boundary, 0.0, 6.0, None)),
        ("disc count", disc(), rings(RingRef::Boundary, 0.0, 6.0, Some(1))),
        ("waist", waist(), rings(RingRef::Boundary, 0.0, 3.0, None)),
        ("waist part", waist(), rings(RingRef::Part, 0.0, 3.0, None)),
        ("stock edge", around(rect(0.0, 0.0, 20.0, 20.0), rect(-20.0, -10.0, 40.0, 30.0), 4.0), rings(RingRef::Part, 0.0, 2.0, None)),
        ("open ring", around(bay, rect(-30.0, -12.0, 30.0, 18.0), 1.0), rings(RingRef::Part, 0.0, 1.5, None)),
        ("circle", disc(), GuideChoice::Rings(RingsChoice::new(RingRef::Boundary, 0.0, 2.0, Some(circ), None).unwrap())),
        ("no ring", disc(), rings(RingRef::Boundary, 18.0, 2.0, Some(1))),
    ]
}

/// FNV-1a over the debug text of a result: `{:?}` of an f64 is the
/// shortest text that reads back to the same bits.
fn digest(v: &Result<Verdict<GuideSet>, Refusal>) -> u64 {
    format!("{v:?}").bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3))
}

#[test]
fn ring_guide_digests() {
    // A record for the before/after comparison of #4444 slice S5, read from
    // the gate log: one line per case.
    for (name, r, g) in cases() {
        eprintln!("S5-DIGEST {name}: {:016x}", digest(&RingPlanner.guide(&r, &g, TOL)));
    }
}
