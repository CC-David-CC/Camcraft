//! A stored hole list checked against the model (#6853): a Drill
//! operation keeps its holes, and a list that no longer matches the part
//! (an old detection, a hole typed by hand) can put a Z hole's mouth
//! under part solid. The cycle then feeds from its R plane down through
//! that solid to the stored mouth - a gouge that no R-plane or reach law
//! sees: with R raised over the solid they pass, and the depth is read
//! from the stored mouth. Each Z hole's axis above its stored entry Z
//! must be air in the part; a hole with part solid over its mouth is
//! refused by name, before the cycle is made. Below the entry the drill
//! cuts as before: a hole entered by hand in a blank model (the model is
//! the plate, the hole is not modelled) is drilled.
//!
//! Provenance: point-in-solid by ray crossing parity (the Jordan curve
//! theorem; standard computational geometry texts) and the barycentric
//! point-in-triangle test. Our own design notes; no vendor material
//! consulted.

use crate::drilling::Hole;
use crate::geometry::{Point3, Triangle};
use crate::machining2d::GenError;

/// The shortest run of solid over a hole's mouth that counts, mm: a
/// skin of rounding at the mouth is not a wrong hole.
const SOLID_RUN: f64 = 0.05;
/// How far each probe line stands off the axis, mm: a recognized hole's
/// axis can pass exactly through a facet vertex (a cone's tip), where a
/// crossing count is not defined. Three lines at small odd angles miss
/// the vertices; two of the three must agree before a hole is refused.
const PROBE_OFFSET: f64 = 1e-3;
const PROBE_ANGLES: [f64; 3] = [0.371, 2.473, 4.561];
/// A facet whose XY projection has less area than this is vertical to
/// the probe and is not crossed by it.
const FLAT_AREA: f64 = 1e-12;

/// Refuse the first Z hole whose axis, from `entry_z` up, crosses the
/// part `solid` (#6853). `solid` is the finished part the operation must
/// keep; an empty one (a stock source with no part kept) has nothing to
/// judge. A probe that reads an open mesh (an odd crossing count) gives
/// no verdict for its line, so a leaky mesh never refuses a good hole.
/// `bodies` are the facet ranges of a selection of several models
/// (`Material::bodies`): each is its own solid, so its crossings are
/// counted apart; empty is one body.
pub(super) fn stored_holes_in_air(
    holes: &[Hole],
    solid: &[Triangle],
    bodies: &[std::ops::Range<usize>],
) -> Result<(), GenError> {
    let whole = 0..solid.len();
    let ranges = if bodies.is_empty() { std::slice::from_ref(&whole) } else { bodies };
    for (i, h) in holes.iter().enumerate() {
        let run = ranges.iter().filter_map(|r| solid.get(r.clone())).find_map(|body| solid_on_axis(h, body));
        if let Some((lo, hi)) = run {
            return Err(GenError::invalid_at(
                format!(
                    "Drill: stored hole {} at ({:.3}, {:.3}), diameter {:.3}, has solid part over its entry Z {:.3}, \
                     from Z {lo:.3} to Z {hi:.3} - the drill would cut through it; the hole list does not match the \
                     model (an old detection or a hole entered by hand); detect the holes again, then generate",
                    i + 1,
                    h.xy.x,
                    h.xy.y,
                    2.0 * h.radius,
                    h.entry_z
                ),
                Point3::new(h.xy.x, h.xy.y, hi),
            ));
        }
    }
    Ok(())
}

/// The run of part solid on the hole's axis above its entry, when two of
/// the three probe lines agree that there is one (the first line's run).
fn solid_on_axis(h: &Hole, solid: &[Triangle]) -> Option<(f64, f64)> {
    if !(h.xy.x.is_finite() && h.xy.y.is_finite() && h.entry_z.is_finite()) {
        return None;
    }
    let off = if h.radius.is_finite() && h.radius > 0.0 { PROBE_OFFSET.min(0.1 * h.radius) } else { PROBE_OFFSET };
    let mut hits = 0;
    let mut first = None;
    for a in PROBE_ANGLES {
        let (x, y) = (h.xy.x + off * a.cos(), h.xy.y + off * a.sin());
        if let Some(run) = column_solid_above(solid, x, y, h.entry_z) {
            hits += 1;
            first.get_or_insert(run);
        }
    }
    if hits >= 2 { first } else { None }
}

/// The first run of solid on the vertical line at (`x`, `y`) above
/// `floor`, by crossing parity; None for air, or for an odd count (an
/// open mesh, no verdict).
fn column_solid_above(solid: &[Triangle], x: f64, y: f64, floor: f64) -> Option<(f64, f64)> {
    let mut zs: Vec<f64> = solid.iter().filter_map(|t| cross_z(t, x, y)).collect();
    if !zs.len().is_multiple_of(2) {
        return None;
    }
    zs.sort_by(f64::total_cmp);
    let (pairs, _) = zs.as_chunks::<2>();
    pairs.iter().find_map(|&[z0, z1]| {
        let lo = z0.max(floor);
        (z1 - lo > SOLID_RUN).then_some((lo, z1))
    })
}

/// The Z where the vertical line at (`x`, `y`) crosses the facet, if it
/// does (barycentric coordinates of the XY projection).
fn cross_z(t: &Triangle, x: f64, y: f64) -> Option<f64> {
    let (a, b, c) = (t.a, t.b, t.c);
    let det = (b.x - a.x) * (c.y - a.y) - (c.x - a.x) * (b.y - a.y);
    if !det.is_finite() || det.abs() < FLAT_AREA {
        return None;
    }
    let u = ((x - a.x) * (c.y - a.y) - (c.x - a.x) * (y - a.y)) / det;
    let v = ((b.x - a.x) * (y - a.y) - (x - a.x) * (b.y - a.y)) / det;
    if u < 0.0 || v < 0.0 || u + v > 1.0 {
        return None;
    }
    let z = a.z + u * (b.z - a.z) + v * (c.z - a.z);
    z.is_finite().then_some(z)
}

#[cfg(test)]
#[path = "drill_solid_tests.rs"]
mod tests;
