//! #6168: a stock-covered V-groove on a Rotary Offset part is refused by
//! name, for each groove depth, groove width and bar length (#6381
//! review). The sloping walls of the groove never cover its own floor.
//!
//! Gate map (M4.4): covers camcraft_motion::multiaxis (rotary offset
//! refusal on the unwrapped stock radius, V-groove cover rays).
//! Lane shape (M4.4): all tests here run in seconds.
//! Provenance: the groove fixture is this crate's own revolve; the
//! refusal words are the app arm's. No vendor material.

use super::rotary_uncut::{control, params, refused, revolve, stock_at};
use camcraft_motion::geometry::Triangle;
use camcraft_motion::multiaxis::rotary_offset_in;

/// Skin r5 with a V-groove between `v0` and `v1`, its single floor
/// station at (`floor_r`, `vf`). Each sloping wall has an outer-radius
/// vertex, so it is not a cover of the floor (#6381 review).
fn v_groove(n_circ: usize, v0: f64, (floor_r, vf): (f64, f64), v1: f64) -> Vec<Triangle> {
    revolve(
        n_circ,
        &[
            (0.0, 0.0),
            (5.0, 0.0),
            (5.0, v0),
            (floor_r, vf),
            (5.0, v1),
            (5.0, 24.0),
            (0.0, 24.0),
        ],
    )
}

#[test]
fn a_narrow_v_groove_is_refused() {
    let part = v_groove(16, 10.0, (3.1, 10.15), 10.3);
    let err = rotary_offset_in(&part, Some(&stock_at(8.0)), &params(8.0), &control())
        .expect_err("stock stands in the narrow V-groove");
    assert!(refused(&err), "{err}");
    assert!(err.ghost().is_some(), "the moves ride the refusal: {err}");
}

#[test]
fn an_asymmetric_or_wider_v_groove_is_refused() {
    for (n, v0, floor, v1) in [
        (16, 10.0, (3.0, 10.05), 10.4),
        (64, 10.0, (3.0, 10.05), 10.4),
        (16, 9.5, (2.5, 10.0), 10.5),
        (32, 9.0, (3.5, 10.6), 11.0),
    ] {
        let err = rotary_offset_in(
            &v_groove(n, v0, floor, v1),
            Some(&stock_at(8.0)),
            &params(8.0),
            &control(),
        )
        .expect_err("stock stands in the V-groove");
        assert!(refused(&err), "{n} segments, V {v0}..{v1}: {err}");
    }
}

/// The refusal of a V-groove is local: it does not depend on the length
/// of the bar around it, nor on how deep or how narrow the groove is
/// (#6381 review). The cover ray of a floor vertex stays inside the
/// groove and under the refusal floor for each class. The floor r4.94 is
/// 0.06 mm under the skin: just past the 0.05 mm that counts as stock.
#[test]
fn a_v_groove_is_refused_for_each_depth_width_and_bar_length() {
    for span in [24.0, 2400.0] {
        for floor_r in [3.1, 4.94] {
            for width in [0.001, 0.1] {
                let part = revolve(
                    16,
                    &[
                        (0.0, 0.0),
                        (5.0, 0.0),
                        (5.0, 10.0),
                        (floor_r, 10.0 + width / 2.0),
                        (5.0, 10.0 + width),
                        (5.0, span),
                        (0.0, span),
                    ],
                );
                let mut p = params(8.0);
                p.top_z = span;
                let case = format!("bar {span}, floor r{floor_r}, groove {width}");
                let err = match rotary_offset_in(&part, Some(&stock_at(8.0)), &p, &control()) {
                    Ok(path) => panic!(
                        "{case}: stock stands in the V-groove, but Ok with {} moves",
                        path.moves.len()
                    ),
                    Err(e) => e,
                };
                assert!(refused(&err), "{case}: {err}");
                assert!(err.ghost().is_some(), "{case}: {err}");
            }
        }
    }
}
