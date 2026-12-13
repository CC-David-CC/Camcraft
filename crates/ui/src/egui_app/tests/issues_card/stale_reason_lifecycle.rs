//! Lifecycle pins for #6629: a closed or replaced document leaves no kept
//! stale reason and no kept selection Z span that holds its mesh
//! allocation, without a later lookup of either memo (the rule that
//! `a_closed_document_frees_its_kept_meshes` pins for the setup bounds).

use std::sync::{Arc, Weak};

use camcraft_app::commands::ImportModel;
use camcraft_app::geometry::{Point3, Triangle, cube};
use camcraft_app::operation::{self, FeatureSel, GeoSel, SrcRef};

use crate::egui_app::issues_card::stale_reason_cache as cache;
use crate::state::{CommandKind, State};

/// A document with one model whose mesh both memos hold.
fn kept_document(name: &str) -> (State, Weak<[Triangle]>) {
    let mut st = State::new();
    st.land_import_for_test(format!("{name}.step").into(), ImportModel::from_mesh(name, cube(Point3::ZERO, Point3::new(4.0, 4.0, 6.0))));
    let e = camcraft_app::model::find_by_name(&st.world, name).expect("the model");
    let fid = camcraft_app::model::features_of(&st.world, &e).expect("features").faces.first().expect("a face").id;
    let picks = SrcRef::Selection(vec![GeoSel { entity: name.into(), feature: FeatureSel::Face(fid) }]);
    assert!(operation::selection_z_range(&st.world, None, &picks).is_ok(), "the span resolves");
    let _ = cache::reason_of(&st, &e, name);
    let weak = Arc::downgrade(&camcraft_app::model::facets_of(&st.world, &e).expect("facets"));
    assert!(cache::holds(&weak), "the reason is kept");
    assert!(camcraft_app::world::holds_kept_mesh(&weak), "the span is kept");
    (st, weak)
}

fn assert_freed(weak: &Weak<[Triangle]>) {
    assert_eq!(weak.strong_count(), 0, "the old document let go of the mesh");
    assert_eq!(cache::kept(), 0, "no stale reason of the old document is kept");
    assert!(!cache::holds(weak), "no kept reason holds the old allocation");
    assert!(!camcraft_app::world::holds_kept_mesh(weak), "no kept span holds the old allocation");
}

/// The × of the tab and New: the same document becomes an empty one.
#[test]
fn closing_a_document_frees_both_kept_meshes() {
    let (mut st, weak) = kept_document("closed6629");
    st.discard_confirmed = true;
    st.run(CommandKind::NewDocument);
    assert_freed(&weak);
}

/// Open: an empty project replaces the populated document.
#[test]
fn replacing_a_document_frees_both_kept_meshes() {
    let path = std::env::temp_dir().join(format!("camcraft-6629-empty-{}.camproj", std::process::id()));
    let mut empty = State::new();
    empty.run(CommandKind::SaveProjectFile(path.clone()));
    assert!(empty.status.starts_with("saved"), "{}", empty.status);
    drop(empty);
    let (mut st, weak) = kept_document("replaced6629");
    st.discard_confirmed = true;
    st.run(CommandKind::OpenProjectFile(path.clone()));
    let _ = std::fs::remove_file(&path);
    assert!(st.status.starts_with("opened"), "{}", st.status);
    assert_freed(&weak);
}
