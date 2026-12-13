//! #5148: an SVG drawing is placed on the stock of a setup from the UI -
//! a viewport drop and the Stock page's import path dispatch a `.svg` to
//! `ImportSvg` as one undoable command, with the same no-stock refusal as
//! a `.dxf`. A unitless SVG is refused by name, never placed at a guessed
//! size. Structural (world state, status line); no pixels.
//! Provenance: our own tests over our own shell and the #1880 command.
//!
//! Gate map (#5148): covers ui::state (state_sketch), ui::egui_app
//! (dxf_drop, file_drop).

use std::path::PathBuf;
use std::sync::Arc;

use super::dxf_profile::{drop_file, place, stock_only};
use super::*;
use camcraft_app::sketch;

use crate::state::DxfSource;

/// An 80 x 40 mm plate: physical size stated, one closed rectangle.
const PLATE: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="80mm" height="40mm" viewBox="0 0 80 40"><rect x="10" y="10" width="40" height="20"/></svg>"#;
/// No physical size: only drawing units.
const UNSIZED: &str = r#"<svg viewBox="0 0 4 2"><rect width="4" height="2"/></svg>"#;

fn svg(name: &str, text: &str) -> DxfSource {
    DxfSource::Bytes { name: name.to_owned(), data: Arc::from(text.as_bytes()) }
}

fn temp_svg(tag: &str, file: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("camcraft-svg-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("make the test folder");
    let p = d.join(file);
    std::fs::write(&p, PLATE).expect("write the drawing");
    p
}

#[test]
fn a_sized_svg_is_placed_through_import_svg_in_one_undo_step() {
    let mut h = stock_only();
    place(&mut h, svg("plate.svg", PLATE), None);
    let status = h.state().state.status.clone();
    let w = &h.state().state.world;
    let (_, s) = sketch::find(w, "plate").expect("placed");
    let (lo, hi) = s.data.bounds().expect("bounds");
    assert!(((hi.x - lo.x) - 40.0).abs() < 1e-6, "read at the file's stated size: {status}");
    for word in ["placed SVG profile plate", "Millimeters", "1 closed"] {
        assert!(status.contains(word), "the summary names {word}: {status}");
    }
    assert!(h.state().state.dxf_units_prompt.is_none(), "a sized SVG asks nothing");
    h.state_mut().state.pending.push_back(CommandKind::Undo);
    h.run();
    assert!(sketch::find(&h.state().state.world, "plate").is_none(), "one Ctrl+Z takes it away");
}

#[test]
fn a_unitless_svg_is_refused_by_name_and_never_placed_at_a_guessed_size() {
    let mut h = stock_only();
    place(&mut h, svg("free.svg", UNSIZED), None);
    let status = h.state().state.status.clone();
    assert!(sketch::sketches(&h.state().state.world).is_empty(), "nothing lands: {status}");
    assert!(status.contains("SVG profile not placed") && status.contains("physical size"), "refused by name: {status}");
}

#[test]
fn a_dropped_svg_lands_on_the_stock_or_asks_for_one() {
    let path = temp_svg("drop", "Drop.SVG");
    let mut h = Harness::builder().with_size(Vec2::new(1280.0, 720.0)).build_ui_state(frame, ShellUi::blank());
    h.run();
    drop_file(&mut h, &path);
    let status = h.state().state.status.clone();
    assert!(sketch::sketches(&h.state().state.world).is_empty(), "no stock, no profile");
    assert!(
        status.contains("Drop.SVG is an SVG profile") && status.contains("make a stock first"),
        "refused by name: {status}"
    );

    let mut h = stock_only();
    drop_file(&mut h, &path);
    let status = h.state().state.status.clone();
    assert!(sketch::find(&h.state().state.world, "Drop").is_some(), "placed: {status}");
    assert!(status.contains("placed SVG profile"), "through ImportSvg: {status}");
    let _ = std::fs::remove_dir_all(path.parent().expect("folder"));
}
