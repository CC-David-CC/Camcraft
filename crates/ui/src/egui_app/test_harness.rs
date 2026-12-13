//! The one test harness of the UI tests: egui_kittest's `Harness` with
//! CamCraft's own unnamed-widget check in place of kittest's built-in one.
//!
//! egui_kittest 0.37 fails a test when a visible input widget has no
//! accessible name. Every harness turns kittest's check off
//! (`with_accessibility_check(false)`) and runs [`unnamed_widgets`]
//! instead, at the same moments: after a `run` that settled, and before a
//! snapshot. It is kittest's check with no exception: #5229 removed the old
//! dock and its unnamed resize handles, the one widget it once skipped.
//! Provenance: egui_kittest 0.37 `Harness::check_accessibility` (MIT OR
//! Apache-2.0), read over the AccessKit tree.

use egui::accessibility::is_input;

use egui_kittest::kittest::{AccessKitNode, NodeT as _};
use std::ops::{Deref, DerefMut};
use std::time::Duration;

/// egui_kittest's harness with CamCraft's unnamed-widget check.
pub(crate) struct Harness<'a, S = ()> {
    inner: egui_kittest::Harness<'a, S>,
    check: bool,
}

/// egui_kittest's builder; it builds a [`Harness`] with our check.
pub(crate) struct HarnessBuilder<S = ()> {
    inner: egui_kittest::HarnessBuilder<S>,
    check: bool,
}

impl<'a, S> Deref for Harness<'a, S> {
    type Target = egui_kittest::Harness<'a, S>;
    fn deref(&self) -> &Self::Target {
        &self.inner
    }
}

impl<S> DerefMut for Harness<'_, S> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.inner
    }
}

impl<S> Default for HarnessBuilder<S> {
    fn default() -> Self {
        Self { inner: egui_kittest::Harness::<S>::builder().with_accessibility_check(false), check: true }
    }
}

impl<S> HarnessBuilder<S> {
    pub(crate) fn with_size(mut self, size: impl Into<egui::Vec2>) -> Self {
        self.inner = self.inner.with_size(size);
        self
    }
    pub(crate) fn with_pixels_per_point(mut self, pixels_per_point: f32) -> Self {
        self.inner = self.inner.with_pixels_per_point(pixels_per_point);
        self
    }
    pub(crate) fn with_step_dt(mut self, step_dt: f32) -> Self {
        self.inner = self.inner.with_step_dt(step_dt);
        self
    }
    pub(crate) fn renderer(mut self, renderer: impl egui_kittest::TestRenderer + 'static) -> Self {
        self.inner = self.inner.renderer(renderer);
        self
    }
    /// Turns OUR check on or off; kittest's own check stays off.
    pub(crate) fn with_accessibility_check(mut self, check: bool) -> Self {
        self.check = check;
        self
    }
    #[track_caller]
    pub(crate) fn build_ui_state<'a>(self, mut app: impl FnMut(&mut egui::Ui, &mut S) + 'a, state: S) -> Harness<'a, S> {
        let mut faces = false;
        let app = move |ui: &mut egui::Ui, s: &mut S| {
            if kit_faces_pending(ui, &mut faces) {
                return;
            }
            app(ui, s);
        };
        Harness::settled(self.inner.build_ui_state(app, state), self.check)
    }
}

impl HarnessBuilder<()> {
    #[track_caller]
    pub(crate) fn build_ui<'a>(self, mut app: impl FnMut(&mut egui::Ui) + 'a) -> Harness<'a> {
        let mut faces = false;
        let app = move |ui: &mut egui::Ui| {
            if kit_faces_pending(ui, &mut faces) {
                return;
            }
            app(ui);
        };
        Harness::settled(self.inner.build_ui(app), self.check)
    }
}

impl<'a> Harness<'a> {
    #[track_caller]
    pub(crate) fn new_ui(app: impl FnMut(&mut egui::Ui) + 'a) -> Self {
        Harness::<()>::builder().build_ui(app)
    }
}

impl<'a, S> Harness<'a, S> {
    pub(crate) fn builder() -> HarnessBuilder<S> {
        HarnessBuilder::default()
    }

    /// kittest builds a harness with `run_ok`, which checks only when the
    /// ui settled; the same test here (no immediate repaint pending).
    #[track_caller]
    fn settled(inner: egui_kittest::Harness<'a, S>, check: bool) -> Self {
        let h = Self { inner, check };
        let root = h.inner.output().viewport_output.get(&egui::ViewportId::ROOT);
        if root.is_some_and(|v| v.repaint_delay != Duration::ZERO) {
            h.check_names();
        }
        h
    }

    #[track_caller]
    fn check_names(&self) {
        if !self.check {
            return;
        }
        let unnamed = unnamed_widgets(&self.inner);
        assert!(
            unnamed.is_empty(),
            "{} widget(s) lack accessible name (CamCraft check, egui_app/test_harness.rs). The widgets:\n{}",
            unnamed.len(),
            unnamed.join("\n")
        );
    }

    /// kittest's `run`, then our check (kittest checks after it settles).
    #[track_caller]
    pub(crate) fn run(&mut self) -> u64 {
        let steps = self.inner.run();
        self.check_names();
        steps
    }

    // `try_run` and `run_ok` shadow kittest's, so that no settled run
    // skips the check through the Deref (no test calls them today).
    #[allow(dead_code)]
    #[track_caller]
    pub(crate) fn try_run(&mut self) -> Result<u64, egui_kittest::ExceededMaxStepsError> {
        let out = self.inner.try_run();
        if out.is_ok() {
            self.check_names();
        }
        out
    }

    #[allow(dead_code)]
    #[track_caller]
    pub(crate) fn run_ok(&mut self) -> Option<u64> {
        let out = self.inner.run_ok();
        if out.is_some() {
            self.check_names();
        }
        out
    }

    #[track_caller]
    pub(crate) fn snapshot(&mut self, name: impl Into<String>) {
        self.check_names();
        self.inner.snapshot(name);
    }

    #[track_caller]
    pub(crate) fn snapshot_options(&mut self, name: impl Into<String>, options: &egui_kittest::SnapshotOptions) {
        self.check_names();
        self.inner.snapshot_options(name, options);
    }
}

/// #5962 slice 3: the kit's section heading draws in its semibold family,
/// which a bare test context does not have (egui panics on a family with no
/// fonts). The first frame binds the kit's weight families and draws
/// nothing; the app (which installs its own faces) does the same through
/// the theme.
pub(crate) fn kit_faces_pending(ui: &egui::Ui, done: &mut bool) -> bool {
    if std::mem::replace(done, true) {
        return false;
    }
    solidcraft_ui_kit::type_face::install_weight_families(ui.ctx());
    ui.ctx().request_repaint();
    true
}

/// Every visible, editable input widget without an accessible name.
/// kittest's rule: a label or a
/// placeholder that is not blank names a widget.
pub(crate) fn unnamed_widgets<S>(h: &egui_kittest::Harness<'_, S>) -> Vec<String> {
    h.root()
        .children_recursive()
        .map(|node| node.accesskit_node())
        .filter(|node| is_input(node.role()) && !node.is_hidden())
        .filter(|node| !node.data().is_read_only())
        .filter(|node| !has_name(node))
        .map(|node| describe(&node))
        .collect()
}

fn has_name(node: &AccessKitNode<'_>) -> bool {
    let label = node.label().is_some_and(|l| !l.trim().is_empty());
    let placeholder = node.data().placeholder().is_some_and(|p| !p.trim().is_empty());
    label || placeholder
}


fn describe(node: &AccessKitNode<'_>) -> String {
    let ancestor = std::iter::successors(node.parent(), AccessKitNode::parent)
        .find_map(|a| a.label())
        .map_or_else(String::new, |label| format!(" inside {label:?}"));
    format!("{:?} at {:?}{ancestor}", node.role(), node.raw_bounds())
}
