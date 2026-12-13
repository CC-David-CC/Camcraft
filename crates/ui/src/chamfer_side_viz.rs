//! #6382: the side that a 2D Chamfer's Auto resolved, drawn in the viewport
//! on the picked rings before Generate: a few arrows stand on each picked
//! closed ring and point to the side the tool will run on (into the ring
//! for Inside, out of it for Outside). The verdict is `contour_auto_side`,
//! the same memoized walk the properties note reads, so the arrows can
//! never name a side the generator does not take.
//!
//! The arrows are built once per input (the resolved pick outlines by
//! their cache id, and the verdict) and held in the pick-highlight cache
//! (crates/ui/AGENTS.md, "Frame cost"); a frame only projects them.
//!
//! Provenance: our own display design; no vendor material consulted.

use std::sync::Arc;

use camcraft_app::model;
use camcraft_app::machining2d::Side;
use camcraft_app::operation::{self, GeoSel, OpParams, SrcRef};
use camcraft_app::schema::Operation;
use flecs_ecs::prelude::*;

use crate::egui_app::colorvision::palette_of;
use crate::interact::project_uv;
use crate::pick_highlight::{self, ResolvedHighlights};
use crate::state::State;

/// Arrows on one ring, at most.
const PER_RING: usize = 4;

/// How far (mm) a ring's points may differ in Z and still count as horizontal.
const FLAT_EPS: f64 = 1e-4;

/// One world-space stroke of an arrow.
pub(crate) type Stroke3 = ([f64; 3], [f64; 3]);

/// The cached strokes for one (outline set, verdict) input.
#[derive(Default)]
pub(crate) struct SideSlot {
    key: Option<(u64, bool)>,
    strokes: Arc<Vec<Stroke3>>,
    /// Builds so far, for the still-frame pin.
    pub(crate) builds: u64,
}

/// Whether the open operation is a 2D Chamfer on Side Auto.
fn auto_chamfer(state: &State) -> bool {
    !state.op_ui.name.is_empty() && matches!(&state.op_ui.params, OpParams::Chamfer2D { side: Side::Auto, .. })
}

/// The verdict to draw for the rings `drawn`: only when they are the open
/// Chamfer's own committed picks. Another collector (the Setups face
/// picker, say) can own the drawn picks while the Chamfer stays open; its
/// rings carry no side of this operation (#6858 review).
fn verdict(state: &State, drawn: &[GeoSel]) -> Option<bool> {
    // The committed picks, as the highlight draws them and the note reads
    // them, borrowed in place: no clone of the operation (#6382 review).
    let e = model::find_by_name(&state.world, &state.op_ui.name)?;
    let _s = crate::frame_cost::span("ui/viewport.chamfer_side.verdict");
    e.entity_view(&state.world).try_get::<&Operation>(|op| {
        if !matches!(&op.src, SrcRef::Selection(items) if items.as_slice() == drawn) {
            return None;
        }
        operation::contour_auto_side(&state.world, op.setup.as_deref(), &op.src, &state.op_ui.params)
    })
    .flatten()
}

/// Whether the point `p` lies inside the XY shadow of ring `pts` (even-odd).
fn ring_contains(pts: &[[f64; 3]], p: [f64; 3]) -> bool {
    let n = pts.len();
    let mut inside = false;
    for i in 0..n {
        let (a, b) = (pts[i], pts[(i + 1) % n]);
        if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0] {
            inside = !inside;
        }
    }
    inside
}

/// The arrows of every closed ring of `hl`: the shaft and two head
/// strokes each. `inside` is the side of the selected region: into its
/// outer boundary and out of each hole in it. A ring held by an odd number
/// of the other selected rings at its level is such a hole, so its arrows
/// turn the other way round (the one nesting rule the region law uses).
pub(crate) fn build(hl: &ResolvedHighlights, inside: bool) -> Vec<Stroke3> {
    let mut out = Vec::new();
    let flat: Vec<&Vec<[f64; 3]>> = hl
        .polylines
        .iter()
        .filter(|p| p.closed && p.pts.len() >= 3)
        .map(|p| &p.pts)
        .filter(|pts| pts.iter().all(|p| p[2].is_finite() && (p[2] - pts[0][2]).abs() <= FLAT_EPS))
        .collect();
    for pts in flat.iter().copied() {
        let depth = flat
            .iter()
            .filter(|o| !std::ptr::eq(**o, pts) && (o[0][2] - pts[0][2]).abs() <= FLAT_EPS && ring_contains(o, pts[0]))
            .count();
        let inside = inside != (depth % 2 == 1);
        // A side mark that cannot be told from its XY shadow is worse than
        // none: only a horizontal ring draws (a tilted one draws nothing).
        let n = pts.len();
        let area: f64 = (0..n)
            .map(|i| {
                let (a, b) = (pts[i], pts[(i + 1) % n]);
                a[0] * b[1] - b[0] * a[1]
            })
            .sum();
        if !(area.is_finite() && area.abs() > 1e-9) {
            continue;
        }
        let perim: f64 = (0..n).map(|i| (pts[(i + 1) % n][0] - pts[i][0]).hypot(pts[(i + 1) % n][1] - pts[i][1])).sum();
        let len = (perim * 0.06).clamp(1.0, 12.0);
        // The left of a counter-clockwise ring is its inside.
        let left_is_in = area > 0.0;
        let step = n.div_ceil(PER_RING).max(1);
        for i in (0..n).step_by(step) {
            let (a, b) = (pts[i], pts[(i + 1) % n]);
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let l = dx.hypot(dy);
            if !(l.is_finite() && l > 1e-9) {
                continue;
            }
            let to_left = inside == left_is_in;
            let s = if to_left { 1.0 } else { -1.0 };
            let dir = [-dy / l * s, dx / l * s];
            let m = [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5, (a[2] + b[2]) * 0.5];
            let tip = [m[0] + dir[0] * len, m[1] + dir[1] * len, m[2]];
            out.push((m, tip));
            for turn in [2.6_f64, -2.6] {
                let (c, si) = (turn.cos(), turn.sin());
                let h = [dir[0] * c - dir[1] * si, dir[0] * si + dir[1] * c];
                out.push((tip, [tip[0] + h[0] * len * 0.35, tip[1] + h[1] * len * 0.35, m[2]]));
            }
        }
    }
    out
}

/// The slot's strokes for `(hl, inside)`: the held ones when the key is
/// unchanged, else a rebuild stored under the new key.
fn cached(slot: &mut SideSlot, hl: &ResolvedHighlights, inside: bool) -> Arc<Vec<Stroke3>> {
    let key = (hl.id, inside);
    if slot.key == Some(key) {
        return Arc::clone(&slot.strokes);
    }
    let built = Arc::new(build(hl, inside));
    *slot = SideSlot { key: Some(key), strokes: Arc::clone(&built), builds: slot.builds.saturating_add(1) };
    built
}

/// The cached strokes for this frame (empty when nothing draws).
#[cfg(test)]
pub(crate) fn strokes(state: &State) -> Arc<Vec<Stroke3>> {
    current(state).unwrap_or_default()
}

/// The strokes when an Auto Chamfer has a verdict; `None` costs no allocation.
fn current(state: &State) -> Option<Arc<Vec<Stroke3>>> {
    if !auto_chamfer(state) {
        return None;
    }
    let drawn = crate::interact::shown_picks(state);
    let inside = verdict(state, &drawn)?;
    let hl = pick_highlight::resolved_for(state, drawn);
    let mut inner = pick_highlight::lock(state);
    Some(cached(&mut inner.side, &hl, inside))
}

/// Calls `f(a, b, rgb)` for each arrow stroke, in viewport uv: the same
/// ink as the Boundary group's machined-side arrows. A still frame builds
/// no arrows and clones no operation; the verdict is the selection memo's
/// hit, the same one the properties note reads each frame.
pub(crate) fn for_each_mark(state: &State, aspect: f64, mut f: impl FnMut([f32; 2], [f32; 2], [f32; 3])) {
    let Some(strokes) = current(state).filter(|s| !s.is_empty()) else {
        return;
    };
    let rgb = palette_of(&state.world).bound_include;
    let mvp = state.cam.mvp(aspect);
    for (a, b) in strokes.iter() {
        if let (Some(a), Some(b)) = (project_uv(&mvp, *a), project_uv(&mvp, *b))
            && a != b
        {
            f(a, b, rgb);
        }
    }
}

#[cfg(test)]
#[path = "chamfer_side_viz_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "chamfer_side_viz_pick_tests.rs"]
mod pick_tests;
