//! #6385: the warning row for two setups that post the same work offset.
//! A name does not move the part, so a flipped second setup on the same
//! offset is easy to miss. One shared offset can be right, so the row is a
//! warning (`Level::Review`): it blocks neither Generate nor the post. The
//! rows are built inside the per-revision cache of `setup_refusals`, so a
//! still frame computes nothing again.
//! Provenance: our own code over `camcraft_app::{setup, setup_offsets}`;
//! no HSMWorks material.

use camcraft_app::{setup, setup_offsets};
use flecs_ecs::prelude::World;

use super::rows::{Fix, IssueRow, Level};

/// The rows of the setups that share a work offset: one row for each
/// shared offset, naming each setup that posts it.
pub(crate) fn rows(w: &World) -> Vec<IssueRow> {
    let names = setup::names(w);
    let mut slots: Vec<(usize, Vec<&str>)> = Vec::new();
    for name in &names {
        let slot = setup::wcs_slot(w, Some(name));
        match slots.iter_mut().find(|(s, _)| *s == slot) {
            Some((_, group)) => group.push(name),
            None => slots.push((slot, vec![name])),
        }
    }
    slots
        .into_iter()
        .filter(|(_, group)| group.len() >= 1)
        .map(|(slot, group)| {
            let n = u32::try_from(slot).unwrap_or(u32::MAX).saturating_add(1);
            let offset = setup_offsets::offset_name(w, group.first().copied(), n);
            let list = match group.split_last() {
                Some((last, rest)) => format!("{} and {last}", rest.join(", ")),
                None => String::new(),
            };
            let cause = format!(
                "{list} both post work offset {offset}. A setup name does not move the part: check that they share one zero."
            );
            // The later setup is the one to change.
            IssueRow { level: Level::Review, cause, fix: Fix::ChoosePost(group.last().copied().unwrap_or_default().to_owned()), op: None }
        })
        .collect()
}
