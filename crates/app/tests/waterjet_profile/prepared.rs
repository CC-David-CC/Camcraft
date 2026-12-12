//! #5858: a Waterjet Profile's geometry prepared outside the generation
//! dispatcher - a test builds the prepared profile directly (the plate's
//! through-silhouette as both the cut and the part) and the cut over it
//! is the cut the command's entry generates, move for move and note for
//! note.
//! Provenance: our own test over the holed plate of `waterjet_profile.rs`.

use super::*;
use camcraft_app::geometry::slice;
use camcraft_app::operation::sheet_profile::SheetProfile;
use camcraft_app::operation::waterjet_op::{cut_waterjet, waterjet_params};
use camcraft_app::operation::ResolvedHeights;

/// The footprint sampling of a profile's silhouette (the generator's
/// own `FOOTPRINT_SAMPLES`).
const SAMPLES: usize = 16;

#[test]
fn a_prepared_waterjet_profile_cuts_as_the_command_entry_does() {
    let (world, mut h) = waterjet_doc();
    cut(&world, &mut h, OpParams::WaterjetProfile(waterjet_op()));
    let entry = path(&world);
    let silhouette = slice::project(&holed_plate().facets, SAMPLES).expect("the plate's silhouette");
    let profile = SheetProfile { loops: silhouette.loops().to_vec(), chains: Vec::new(), part: silhouette, plate: None };
    let hs = ResolvedHeights { clearance: 25.0, top: Some(5.0), bottom: Some(0.0), face_top: None, retract: None };
    let p = waterjet_params(&waterjet_op(), &waterjet_tool(0.8), &hs, 0.0).expect("the waterjet's inputs stand");
    let (direct, warnings) = cut_waterjet(&p, &profile).expect("the prepared profile cuts");
    assert!(warnings.is_empty(), "{warnings:?}");
    assert!(!direct.moves.is_empty());
    assert_eq!(direct.moves, entry.moves, "the same moves through both doors");
    assert_eq!(direct.notes, entry.notes, "the same notes through both doors");
}
