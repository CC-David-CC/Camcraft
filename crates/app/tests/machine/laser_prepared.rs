//! #5858: a Laser Profile's geometry prepared outside the generation
//! dispatcher - a test builds the prepared profile directly (the plate's
//! through-silhouette as both the cut and the part) and the cut over it
//! is the cut the command's entry generates, move for move and note for
//! note, the laser's power note included.
//! Provenance: our own test over the holed plate of `laser_profile.rs`.

use super::laser_profile::{cut, holed_plate, laser_doc, laser_op, path};
use camcraft_app::geometry::slice;
use camcraft_app::operation::laser_op::{cut_laser, laser_params};
use camcraft_app::operation::sheet_profile::SheetProfile;
use camcraft_app::operation::{OpParams, ResolvedHeights};
use camcraft_tools::laser::laser_tool;

/// The footprint sampling of a profile's silhouette (the generator's
/// own `FOOTPRINT_SAMPLES`).
const SAMPLES: usize = 16;

#[test]
fn a_prepared_laser_profile_cuts_as_the_command_entry_does() {
    let (world, mut h) = laser_doc();
    cut(&world, &mut h, OpParams::LaserProfile(laser_op()));
    let entry = path(&world);
    let silhouette = slice::project(&holed_plate().facets, SAMPLES).expect("the plate's silhouette");
    let profile = SheetProfile { loops: silhouette.loops().to_vec(), chains: Vec::new(), part: silhouette, plate: None };
    let hs = ResolvedHeights { clearance: 10.0, top: Some(3.0), bottom: Some(0.0), face_top: None, retract: None };
    let p = laser_params(&laser_op(), &laser_tool(0.2), &hs, 0.0).expect("the laser's inputs stand");
    let (direct, warnings) = cut_laser(&p, &profile).expect("the prepared profile cuts");
    assert!(warnings.is_empty(), "{warnings:?}");
    assert!(!direct.moves.is_empty());
    assert_eq!(direct.moves, entry.moves, "the same moves through both doors");
    assert_eq!(direct.notes, entry.notes, "the same notes through both doors");
}
