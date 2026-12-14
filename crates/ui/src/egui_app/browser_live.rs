//! #6955: the generation words and the Cancel action of a Browser row.
//! `mark_live` writes the words of an operation in work onto its row, from
//! one snapshot for the whole pass (`State::generation_rows`), so a row
//! read costs no more than a scan of the few operations in work. The kit
//! draws the Cancel as the row's trailing action.
//! Provenance: our own code over the #4444 progress readings; no HSMWorks
//! material.

use solidcraft_ui_kit::TreeAction;

use super::browser_tree::Leaf;
use super::tree_rows::Row;
use super::tree_state::Tone;
use crate::state::State;

/// The trailing action of a row in work: "Cancel generation of <name>".
pub(super) const CANCEL_GEN: &str = "browser:cancel-generation:";
/// The trailing action of a refused row: "Show in Issues".
pub(super) const SHOW_ISSUES: &str = "browser:show-issues:";

/// The accessible name and tooltip of a refused row's action (#5887's
/// "Show <operation> in Issues").
pub(crate) fn show_issues_label(name: &str) -> String {
    format!("Show {name} in Issues")
}

/// The accessible name and tooltip of the Cancel of an operation's row.
pub(crate) fn cancel_label(name: &str) -> String {
    format!("Cancel generation of {name}")
}

/// Put the generation words on the operation rows in work. One snapshot
/// for the pass; nothing is built when no generation is in work.
pub(super) fn mark_live(state: &State, rows: &mut [Row], leaves: &[Leaf]) {
    if !state.gen_jobs.busy() {
        return;
    }
    let live = state.generation_rows();
    for (row, leaf) in rows.iter_mut().zip(leaves) {
        if let Leaf::Op(name) = leaf {
            row.live = live.of(name).map(|g| g.word.clone());
        }
    }
}

/// The owned texts that the rows' trailing actions borrow.
pub(super) struct RowActions {
    show: Vec<(String, String)>,
    cancel: Vec<(String, String)>,
}

impl RowActions {
    pub(super) fn new(rows: &[Row], keys: &[String]) -> Self {
        let pairs = |prefix: &str, text: &dyn Fn(&str) -> String| {
            rows.iter().zip(keys).map(|(row, key)| (format!("{prefix}{key}"), text(&row.label))).collect()
        };
        Self { show: pairs(SHOW_ISSUES, &show_issues_label), cancel: pairs(CANCEL_GEN, &cancel_label) }
    }

    /// Each row's trailing actions: a refused row's "Show in Issues", then
    /// the Cancel of a row in work.
    pub(super) fn of<'a>(&'a self, rows: &[Row]) -> Vec<Vec<TreeAction<'a>>> {
        let action = |icon, hover_only, (target, label): &'a (String, String)| TreeAction { icon, hover_only, label, reason: None, target };
        rows.iter()
            .enumerate()
            .map(|(ix, row)| {
                let mut acts = Vec::new();
                if row.state.as_ref().is_some_and(|st| st.tone == Tone::Refused) {
                    acts.extend(self.show.get(ix).map(|p| action("row_warning", false, p)));
                }
                if row.live.is_some() {
                    acts.extend(self.cancel.get(ix).map(|p| action("close", true, p)));
                }
                acts
            })
            .collect()
    }
}
