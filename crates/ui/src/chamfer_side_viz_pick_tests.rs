//! #6858 review: the Chamfer's side arrows belong to the Chamfer's own
//! picks. While another collector owns the drawn picks (the Setups face
//! picker), the open Chamfer draws no arrows on them.
//!
//! Provenance: our own display law; no vendor material consulted.

use camcraft_app::operation::{FeatureSel, GeoSel};

use super::tests::chamfer_state;
use super::*;

fn layer(name: &str) -> GeoSel {
    GeoSel { entity: "plate".into(), feature: FeatureSel::SketchLayer(name.into()) }
}

#[test]
fn a_setup_collector_owning_the_drawn_picks_gets_no_chamfer_arrows() {
    let mut st = chamfer_state("bore");
    assert!(!strokes(&st).is_empty(), "the Chamfer's own bore carries arrows");
    // The Setups face picker collects while the Chamfer stays open.
    crate::plane_pick::arm(&mut st, "Setup1");
    st.plane_pick.as_mut().expect("armed").picks.push(layer("outer"));
    assert_eq!(crate::interact::shown_picks(&st), vec![layer("outer")], "the collector's pick is the drawn one");
    assert!(strokes(&st).is_empty(), "an unrelated ring carries no arrows of this Chamfer");
    let mut marks = 0;
    for_each_mark(&st, 1.5, |_, _, _| marks += 1);
    assert_eq!(marks, 0, "and nothing is painted");
    // The collector ends: the Chamfer's own picks draw again.
    crate::plane_pick::disarm(&mut st);
    assert!(!strokes(&st).is_empty(), "the bore's arrows return");
}
