//! #6387 slice 1: what an edit did to one operation, read from the inputs
//! that the post gate's freshness clause reads (`status_of`) and from the
//! stale questions of `stale_reason` - never a second stamp or verdict.
//! Provenance: our own derivation over our own stamp and selection checks;
//! no HSMWorks material.

use flecs_ecs::prelude::{Entity, World};

use crate::model;
use crate::operation::{Height, HeightReference, OpStatus, SrcRef, missing_source, status_of};

/// The edit state of one operation. Derived on each read, never stored.
///
/// Each variant comes from one `OpStatus`, so the post gate (posting.rs,
/// `gated_ops`) and this state cannot disagree: only `Current` lets the
/// freshness clause of the post pass, and every other state blocks it.
/// The gate has other clauses (tool, review, spindle, verification); a
/// `Current` state says nothing about them.
///
/// Not modelled yet (slice 2): "check to rerun", a path that is still
/// valid while its cumulative-stock verification is out of date. The app
/// has no fact for it: the rest digest is part of the one path stamp, so
/// an upstream change reads `Regenerate` here, as at the post.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EditState {
    /// No path yet (`OpStatus::Never`): generate it.
    NoPath,
    /// The path matches every input that its stamp reads (`OpStatus::Ok`).
    Current,
    /// Stale, and a picked feature, the source body or a selection height
    /// does not resolve: pick again before a regenerate can work. Holds
    /// the reason, in the words of `stale_reason`.
    UnresolvedSelection(String),
    /// Stale, and every pick resolves: regenerate.
    Regenerate,
    /// The last generation failed for the live inputs (`OpStatus::Failed`).
    Failed,
}

impl EditState {
    /// True when the freshness clause of the post refuses this operation.
    #[must_use]
    pub fn blocks_post(&self) -> bool {
        !matches!(self, EditState::Current)
    }
}

/// The edit state of `entity`. A missing operation reads `NoPath`, as
/// `status_of` reads `Never`.
#[must_use]
pub fn edit_state_of(world: &World, entity: &Entity) -> EditState {
    match status_of(world, entity) {
        OpStatus::Ok => EditState::Current,
        OpStatus::Never => EditState::NoPath,
        OpStatus::Failed => EditState::Failed,
        OpStatus::Stale => match unresolved_of(world, entity) {
            Some(why) => EditState::UnresolvedSelection(why),
            None => EditState::Regenerate,
        },
    }
}

/// The source questions of `stale_reason`, in its order: the source body,
/// each picked feature, then each height measured from the selection.
fn unresolved_of(world: &World, entity: &Entity) -> Option<String> {
    let op = model::operation_of(world, entity)?;
    let picked = match &op.src {
        SrcRef::Stock => None,
        SrcRef::Entity(name) => model::find_by_name(world, name)
            .is_none()
            .then(|| format!("its geometry source '{name}' was deleted")),
        SrcRef::Selection(items) => super::selection_stale_reason(world, items),
    };
    if picked.is_some() {
        return picked;
    }
    let mut missing = None;
    op.params.for_each_height(|h| {
        if missing.is_none() && h.reference.is_selection() {
            missing = missing_source(world, op.setup.as_deref(), Some(&op.src), h.reference);
        }
    });
    missing.map(|m| format!("a height is measured from {m}"))
}

/// The heights that a re-pick keeps: typed values
/// (`HeightReference::Fixed`) of an operation that machines a selection.
/// A re-pick moves each height measured from the selection and leaves
/// these as typed. Empty for a stock or a body source, which has no
/// re-pick. The stamp digests these heights, so a changed value reads
/// `Regenerate`.
#[must_use]
pub fn kept_overrides(world: &World, entity: &Entity) -> Vec<Height> {
    let Some(op) = model::operation_of(world, entity) else {
        return Vec::new();
    };
    if !matches!(op.src, SrcRef::Selection(_)) {
        return Vec::new();
    }
    let mut kept = Vec::new();
    op.params.for_each_height(|h| {
        if h.reference == HeightReference::Fixed {
            kept.push(h);
        }
    });
    kept
}
