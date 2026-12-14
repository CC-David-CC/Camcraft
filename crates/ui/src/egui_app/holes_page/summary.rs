//! The Drill Geometry tab's head and depth summary (#6370): the selected-hole
//! count with Detect holes beside it, and the floor, break-through basis,
//! point extension and deepest tip Z of the through holes. The numbers come
//! from the generator's own `drilling::through_tip_run`, so the Z shown is the
//! posted one. Provenance: our own UI over the motion kernel's drill depth
//! rule (the through-hole rule of machining handbooks); no vendor material.

use super::super::fields::{Ui, Unit, button, field, hint, list_row, units};
use camcraft_app::drilling::{self as d, BreakThroughFrom, CycleChoice, Hole};
use camcraft_app::tools::Tool;

/// What the depth summary says for the through holes of a Drill list.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::egui_app) struct TipSummary {
    /// The floor Z of the deepest through hole.
    pub(in crate::egui_app) floor_z: f64,
    /// The break-through run as stated (or the default), mm.
    pub(in crate::egui_app) run: f64,
    /// The basis the run is measured from.
    pub(in crate::egui_app) from: BreakThroughFrom,
    /// The drill point length added to the run, mm (0 from the tip).
    pub(in crate::egui_app) point: f64,
    /// The Z the deepest tip reaches.
    pub(in crate::egui_app) tip_z: f64,
}

/// The summary, or `None` where no through depth is known: a stated Bottom,
/// no through hole, an unknown tool or a refused tip angle.
pub(in crate::egui_app) fn tip_summary(
    holes: &[Hole],
    bottom_set: bool,
    lathe: bool,
    cycle: CycleChoice,
    tool: Option<&Tool>,
    break_through: Option<f64>,
    from: BreakThroughFrom,
) -> Option<TipSummary> {
    if bottom_set {
        return None;
    }
    let deepest = holes
        .iter()
        .filter(|h| h.through && h.floor_z.is_finite())
        .min_by(|a, b| a.floor_z.total_cmp(&b.floor_z))?;
    let from = if lathe { BreakThroughFrom::Tip } else { from };
    let run = break_through.unwrap_or(d::THROUGH_CLEAR);
    let tip_run = d::through_tip_run(tool?, cycle, run, from).ok()?;
    let clear = if run.is_finite() { run.max(0.0) } else { 0.0 };
    Some(TipSummary { floor_z: deepest.floor_z, run: clear, from, point: tip_run - clear, tip_z: deepest.floor_z - tip_run })
}

/// The Holes field head: the count of listed holes, with Detect holes beside
/// it. Sets `detect` when the button is clicked (one recognize pass per click).
pub(in crate::egui_app) fn head(ui: &mut Ui, count: usize, detect: &mut bool) {
    field(ui, "Holes");
    ui.horizontal(|ui| {
        list_row(ui, count_text(count));
        if button(ui, "Detect holes").clicked() {
            *detect = true;
        }
    });
}

/// "Selected holes: N".
pub(in crate::egui_app) fn count_text(count: usize) -> String {
    format!("Selected holes: {count}")
}

/// The two lines of the summary, in the document unit: the deepest tip Z
/// first (the value a shop checks), then what makes it up.
pub(in crate::egui_app) fn lines(s: &TipSummary, u: Unit) -> [String; 2] {
    let basis = match s.from {
        BreakThroughFrom::FullDiameter => "full diameter",
        BreakThroughFrom::Tip => "tip",
    };
    [
        format!("Deepest tip Z {}", units::len(s.tip_z, u, 3)),
        format!(
            "Floor Z {}, break-through {} from the {basis}, point extension {}",
            units::len(s.floor_z, u, 3),
            units::len(s.run, u, 3),
            units::len(s.point, u, 3)
        ),
    ]
}

/// Draw the summary above the hole list, so it shows without a scroll.
pub(in crate::egui_app) fn rows(ui: &mut Ui, u: Unit, s: Option<TipSummary>) {
    let Some(s) = s else { return };
    let [tip, detail] = lines(&s, u);
    list_row(ui, tip);
    hint(ui, &detail);
    hint(ui, "the deepest through hole; the tip Z is the Z the posted drill cycle reaches");
}
