//! #6729: the first pass of each closed sketch chain, run on the part threads.
//! Each chain's region build, area controls and first contour read only that
//! chain's inputs, so the passes run together. A refusal or a panic of one
//! chain is a value in its slot (a panic reads as `PART_PANICKED`). The carried
//! top, the stitch and the refusals stay serial in `generate_plan`, in the same
//! chain order, so an earlier chain's refusal wins over a later chain's panic.
//!
//! Provenance: our own design (docs/decisions/6729-sketch-contour-threads.md). No vendor material consulted.

use crate::cl::Toolpath;
use crate::geo2d::{Loop, Region};
use crate::machining2d::{self, ContourParams, GenError, Side};

use super::super::{AreaCtx, apply_area_controls};
use super::ResolvedSketchChain;

/// The contour of one closed region, through the avoid spec when it is set.
pub(super) fn run_closed(
    reg: &Region,
    p: &ContourParams,
    spec_opt: Option<&crate::verify::AvoidSpec>,
) -> Result<Toolpath, GenError> {
    match spec_opt {
        Some(spec) => machining2d::contour_avoid(reg, p, spec),
        None => machining2d::contour(reg, p),
    }
}

/// The inputs and the first contour of one closed chain, before its carried top.
pub(super) struct FirstPass {
    pub(super) reg: Region,
    pub(super) c_cp: ContourParams,
    pub(super) eff_side: Side,
    pub(super) first: Result<Toolpath, GenError>,
}

/// The first pass of every closed chain, in input order. A refusal or a
/// panic of one chain is a value in its slot: a panic reads as
/// `PART_PANICKED`. So the fold returns an earlier chain's refusal first.
/// The `Err` return is kept for the part runner's own failures.
pub(super) fn first_passes(
    ordered: &[&ResolvedSketchChain],
    cp: &ContourParams,
    op_side: Side,
    area_ctx: Option<&AreaCtx>,
    spec_opt: Option<&crate::verify::AvoidSpec>,
) -> Result<Vec<Result<FirstPass, GenError>>, GenError> {
    camcraft_motion::parallel::map_parts(ordered, |item| {
        Ok(std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            one_pass(item, cp, op_side, area_ctx, spec_opt)
        }))
        .unwrap_or_else(|_| Err(GenError::Invalid(camcraft_motion::parallel::PART_PANICKED.to_owned()))))
    })
}

/// The first pass of one chain: its side, its region, its contour. A part
/// that starts after a cancel stops at once, because the 2D contour path has
/// no cancel point of its own.
fn one_pass(
    item: &ResolvedSketchChain,
    cp: &ContourParams,
    op_side: Side,
    area_ctx: Option<&AreaCtx>,
    spec_opt: Option<&crate::verify::AvoidSpec>,
) -> Result<FirstPass, GenError> {
    if camcraft_motion::cancel::requested() {
        return Err(GenError::Cancelled);
    }
    let eff_side = item.eff_side.unwrap_or(match op_side {
        Side::Inside => Side::Inside,
        _ => Side::Outside,
    });
    let single_raw = Region::new(vec![Loop::new(item.pts.clone())?])?;
    let mut local_ctx = area_ctx.cloned();
    if let Some(c) = &mut local_ctx {
        c.contour_side(eff_side == Side::Inside);
    }
    let reg = apply_area_controls(single_raw, local_ctx.as_ref())?;
    let mut c_cp = cp.clone();
    c_cp.side = eff_side;
    c_cp.climb = item.eff_climb;
    let first = run_closed(&reg, &c_cp, spec_opt);
    Ok(FirstPass { reg, c_cp, eff_side, first })
}
