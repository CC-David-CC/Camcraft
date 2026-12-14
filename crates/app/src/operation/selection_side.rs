//! #6858: the region the generator reads from a selection's closed
//! loops (`Region::new`, nesting parity, overlapping rings fused), for the
//! viewport's side arrows: the viz asks this region where the tool side
//! lies, so it can never disagree with generation about holes. Provenance:
//! our own display law over `selection_geometry`; no vendor material.

use super::*;

/// The closed-loop region of `items` as `selection_geometry` and the
/// generators build it, or `None` when the selection has no closed loop or
/// refuses (the arrows then draw nothing).
#[must_use]
pub fn region(world: &World, setup: Option<&str>, items: &[GeoSel], params: &OpParams) -> Option<Region> {
    let (loops, _) = selection::selection_geometry(world, setup, items, params).ok()?;
    if loops.is_empty() {
        return None;
    }
    Region::new(loops).ok()
}
