//! #6300 slice A (UI audit #6292 group A): a failure that the status line
//! used to explain now shows a state word ("... - see Issues"), and the
//! reason stands here, one entry for each area, until the same area works
//! again, the user dismisses the row, or a new document replaces it.
//! The map is bounded by the number of areas (a fixed set of keys).
//! Provenance: our own code; no HSMWorks material involved.

use crate::state::State;
use std::collections::BTreeMap;

#[cfg(test)]
#[path = "status_reasons_tests.rs"]
mod tests;

/// The reasons of failed actions, by area ("Open", "Save", "Export", ...).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StatusReasons {
    by_area: BTreeMap<&'static str, String>,
}

impl StatusReasons {
    /// The areas and their reasons, in the order of the area names.
    pub(crate) fn iter(&self) -> impl Iterator<Item = (&'static str, &str)> {
        self.by_area.iter().map(|(a, r)| (*a, r.as_str()))
    }

    /// The reason of one area, if one stands.
    #[must_use]
    pub fn get(&self, area: &str) -> Option<&str> {
        self.by_area.get(area).map(String::as_str)
    }

    pub(crate) fn clear(&mut self) {
        self.by_area.clear();
    }
}

/// The status line of a failure: the word, then where the reason is.
#[must_use]
pub(crate) fn word_line(word: &str) -> String {
    format!("{} - see Issues", word.trim_end_matches(['.', ':']))
}

impl State {
    /// A failed action: the status line says `word` and points at the
    /// Issues card; the reason (also logged) is the row of `area`.
    pub(crate) fn fail(&mut self, area: &'static str, word: &str, reason: impl Into<String>) {
        let reason = reason.into();
        diag_warn!("{area}: {reason}");
        *self.status = word_line(word);
        self.issues_view.reasons.by_area.insert(area, reason);
    }

    /// The same area worked: its row goes.
    pub(crate) fn clear_reason(&mut self, area: &str) {
        self.issues_view.reasons.by_area.remove(area);
    }

    /// A new or opened document starts without the failures of the old one.
    pub(crate) fn clear_reasons(&mut self) {
        self.issues_view.reasons.clear();
    }

    /// The user dismissed the row of `area` (Issues card).
    pub(crate) fn dismiss_reason(&mut self, area: &str) {
        self.clear_reason(area);
    }
}

/// The area of the warnings that a post that wrote its file leaves.
const POST_WARNING: &str = "Post warning";

impl State {
    /// A post wrote its file with a warning (a program not judged, a
    /// non-blocking note): the status line says the word, the warning is
    /// a row of the Issues card (#6300).
    pub(crate) fn warn_post(&mut self, text: &str) {
        diag_warn!("post warning: {text}");
        let word = " - WARNING - see Issues";
        if !self.status.ends_with(word) {
            let line = format!("{}{word}", *self.status);
            *self.status = line;
        }
        let entry = self.issues_view.reasons.by_area.entry(POST_WARNING).or_default();
        if !entry.split("; ").any(|e| e == text) {
            if !entry.is_empty() {
                entry.push_str("; ");
            }
            entry.push_str(text);
        }
    }
}

#[cfg(test)]
impl State {
    /// What the shell says about a failure: the status line, then every
    /// reason of the Issues card (tests that name a file in a refusal).
    pub(crate) fn said(&self) -> String {
        let mut out = self.status.to_string();
        for (_, reason) in self.issues_view.reasons.iter() {
            out.push_str(" | ");
            out.push_str(reason);
        }
        out
    }
}
