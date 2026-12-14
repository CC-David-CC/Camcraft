//! #6595: the machine library sheet reads an axis stroke as "stroke N mm"
//! with the derived band explained, only where a check judges the stroke
//! and only for a millimetre file (the sheet shows the file's own unit).
//!
//! Gate map: covers app::machine::sheet.
//! Provenance: our own test, over the shipped Picomax file.

use camcraft_app::machine::library::{MachineEntry, MachineSource};

const PICOMAX: &str = include_str!("../../../../assets/machines/fehlmann-picomax55.mch");

fn row(text: &str, axis: &str) -> String {
    let e = MachineEntry::from_text("t", MachineSource::File("t.mch".into()), text);
    let g = e.groups.iter().find(|g| g.title == "Axes").expect("an Axes group");
    g.rows.iter().find(|(n, _)| n == axis).map(|(_, v)| v.clone()).unwrap_or_else(|| panic!("no {axis} row: {:?}", g.rows))
}

#[test]
fn the_sheet_shows_the_picomax_z_as_its_stroke_not_as_minus_to_plus() {
    let z = row(PICOMAX, "Z");
    assert!(z.starts_with("linear, stroke 147 mm (from the work origin: up to 147 mm either way; one program spans at most 147 mm)"), "{z}");
    assert!(!z.contains("-147"), "{z}");
}

#[test]
fn an_inch_file_keeps_the_old_travel_wording() {
    // The sheet shows the file's own unit; the wording names mm, so it is not used.
    let z = row(&PICOMAX.replace(r#""length": "mm""#, r#""length": "inch""#), "Z");
    assert!(z.starts_with("linear, travel -147 .. 147 in"), "{z}");
    assert!(!z.contains("stroke"), "{z}");
}

#[test]
fn a_linear_axis_that_no_check_judges_shows_no_stroke() {
    // A stroke on W is parsed, but check_span judges X, Y and Z only.
    let w = row(&PICOMAX.replace(r#""id": "z", "name": "Z""#, r#""id": "z", "name": "W""#), "W");
    assert!(w.starts_with("linear, travel -147 .. 147"), "{w}");
    assert!(!w.contains("stroke"), "{w}");
}
