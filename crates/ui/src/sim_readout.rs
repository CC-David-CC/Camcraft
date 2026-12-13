//! The playback readout of #6372: the tip's Z, the work offset the
//! operation posts in, the deepest cutting Z and the fixture check's
//! verdict, shown beside the playback place.
//!
//! One source: the tip Z is `Script::at(t).pos.z` and the deepest cut is a
//! fold over the same `Script` segments the playhead walks, so the two
//! numbers cannot disagree. The fixture verdict is the Checks tab's own
//! row (`State::check_rows`), never a second walk. The per-script facts
//! (deepest cut, work offset per operation) are computed once per
//! `doc_version` (crates/ui/AGENTS.md "Frame cost"); a frame only reads.
//! Display only: no verify check, collision check or post reads this.
//! Provenance: our own display code; behaviour from Autodesk's public
//! simulation help (what a playback shows), no vendor material copied.

use std::sync::Arc;

use camcraft_app::sim::{Readout, Script};
use camcraft_app::units::Unit;

use crate::egui_app::issues_card::checks::{Check, CheckRow};
use crate::state::State;

/// The facts that belong to one script, not to one frame.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct SimFacts {
    /// The lowest Z any cutting (fed) move reaches, `None` with no cut.
    pub deepest_cut_z: Option<f64>,
    /// The work offset name each operation posts in, by `Script::ops`
    /// index (`None` when the operation is not found).
    pub wcs: Vec<Option<String>>,
}

/// The lowest Z of the fed moves of `sc`; a rapid never counts. A
/// non-finite point is skipped, so the answer is always finite or `None`.
/// A vertical-plane arc is Z-monotone (`cl::plane` splits it at an
/// extremum) and a helix is linear in Z, so a move's Z range is its
/// endpoints'.
#[must_use]
pub(crate) fn deepest_cut_z(sc: &Script) -> Option<f64> {
    let mut low: Option<f64> = None;
    let mut take = |z: f64| {
        if z.is_finite() {
            low = Some(low.map_or(z, |l| l.min(z)));
        }
    };
    for s in sc.segs.iter().filter(|s| s.feed.is_some()) {
        take(s.from.z);
        take(s.to.z);
    }
    low
}

fn facts_of(state: &State, sc: &Script) -> SimFacts {
    use camcraft_app::{model, setup};
    let wcs = sc
        .ops
        .iter()
        .map(|name| {
            let e = model::find_by_name(&state.world, name)?;
            let op = model::operation_of(&state.world, &e)?;
            Some(setup::wcs_name(&state.world, op.setup.as_deref()))
        })
        .collect();
    SimFacts { deepest_cut_z: deepest_cut_z(sc), wcs }
}

/// The script's facts: from the cache while `doc_version` is unchanged.
pub(crate) fn cached_facts(state: &mut State, sc: &Script) -> Arc<SimFacts> {
    if let Some((v, f)) = &state.sim_facts_cache
        && *v == state.doc_version
    {
        return Arc::clone(f);
    }
    let _s = crate::frame_cost::span("ui/sim_readout.facts");
    let f = Arc::new(facts_of(state, sc));
    state.sim_facts_cache = Some((state.doc_version, Arc::clone(&f)));
    f
}

fn suffix(unit: Unit) -> &'static str {
    match unit {
        Unit::Millimeters => "mm",
        Unit::Inches => "in",
    }
}

fn z_text(z: f64, unit: Unit) -> String {
    format!("{} {}", camcraft_app::units::len(z, unit, 3), suffix(unit))
}

/// The fixture row as a short phrase, or `None` with no such row.
#[must_use]
pub(crate) fn fixture_phrase(rows: &[CheckRow]) -> Option<String> {
    let r = rows.iter().find(|r| r.check == Check::Fixture)?;
    Some(format!("Fixture check {}", r.verdict.word()))
}

/// The readout line: `Tip Z .. · WCS .. · Deepest cut Z .. · Fixture check ..`.
/// A rapid says so in the tip field, so a move that is not a cut is never
/// read as one.
#[must_use]
pub(crate) fn line(sc: &Script, t: f64, unit: Unit, facts: &SimFacts, rows: &[CheckRow]) -> String {
    let f = sc.at(t);
    let mut parts = Vec::new();
    let rapid = if matches!(f.readout, Readout::Rapid) { " (rapid)" } else { "" };
    parts.push(format!("Tip Z {}{rapid}", z_text(f.pos.z, unit)));
    if let Some(w) = f.op.and_then(|i| facts.wcs.get(i)).and_then(|w| w.as_deref()) {
        parts.push(format!("WCS {w}"));
    }
    parts.push(match facts.deepest_cut_z {
        Some(z) => format!("Deepest cut Z {}", z_text(z, unit)),
        None => "Deepest cut Z none".to_owned(),
    });
    if let Some(p) = fixture_phrase(rows) {
        parts.push(p);
    }
    parts.join(" \u{b7} ")
}
