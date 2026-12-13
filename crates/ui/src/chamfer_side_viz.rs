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
use camcraft_app::operation::{self, OpParams};

use crate::egui_app::colorvision::palette_of;
use crate::interact::project_uv;
use crate::pick_highlight::{self, ResolvedHighlights};
use crate::state::State;

/// Arrows on one ring, at most.
const PER_RING: usize = 4;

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

/// The verdict to draw: the open operation is a 2D Chamfer on Side Auto
/// and its picks resolve to a side.
fn verdict(state: &State) -> Option<bool> {
    if state.op_ui.name.is_empty() {
        return None;
    }
    let OpParams::Chamfer2D { side: Side::Auto, .. } = &state.op_ui.params else {
        return None;
    };
    // The committed picks, as the highlight draws them and the note reads them.
    let op = model::find_by_name(&state.world, &state.op_ui.name).and_then(|e| model::operation_of(&state.world, &e))?;
    let _s = crate::frame_cost::span("ui/viewport.chamfer_side.verdict");
    operation::contour_auto_side(&state.world, op.setup.as_deref(), &op.src, &state.op_ui.params)
}

/// The arrows of every closed ring of `hl`: the shaft and two head
/// strokes each, `inside` = into the ring.
fn build(hl: &ResolvedHighlights, inside: bool) -> Vec<Stroke3> {
    let mut out = Vec::new();
    for poly in hl.polylines.iter().filter(|p| p.closed && p.pts.len() >= 3) {
        let pts = &poly.pts;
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

/// The cached strokes for this frame (empty when nothing draws).
pub(crate) fn strokes(state: &State) -> Arc<Vec<Stroke3>> {
    let Some(inside) = verdict(state) else {
        return Arc::default();
    };
    let hl = pick_highlight::resolved_selected(state);
    let key = (hl.id, inside);
    let mut inner = pick_highlight::lock(state);
    if inner.side.key == Some(key) {
        return Arc::clone(&inner.side.strokes);
    }
    let built = Arc::new(build(&hl, inside));
    inner.side = SideSlot { key: Some(key), strokes: Arc::clone(&built), builds: inner.side.builds.saturating_add(1) };
    built
}

/// Calls `f(a, b, rgb)` for each arrow stroke, in viewport uv: the same
/// ink as the Boundary group's machined-side arrows. Allocates nothing on
/// a still frame.
pub(crate) fn for_each_mark(state: &State, aspect: f64, mut f: impl FnMut([f32; 2], [f32; 2], [f32; 3])) {
    let strokes = strokes(state);
    if strokes.is_empty() {
        return;
    }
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
