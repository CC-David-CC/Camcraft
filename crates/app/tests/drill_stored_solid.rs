//! Issue #6853: a Drill operation's stored hole list is checked against
//! the model at generate. A stale stored hole (a blind bore that opens on
//! the bottom face, kept as a through Z hole from the top) once generated
//! with status ok at an R plane over the part and drilled through 6 mm of
//! solid; at R 6 it was refused with advice to raise the R plane, which
//! led to the gouge. Both are now refused by name (part solid over the
//! stored mouth), and the message tells the user to detect the holes
//! again. A stored hole that matches the model still generates.
//! Provenance: our own fixtures, specced from the Prime Directive; no
//! vendor material.
//!
//! Gate map: covers app::operation (drill_solid's stored-hole law, the Z
//! arm of generate's Drill).
//! Lane shape: all tests here run in seconds.

use flecs_ecs::prelude::World;

use camcraft_app::commands::{AddTool, History, ImportModel};
use camcraft_app::drilling::{CycleChoice, Hole};
use camcraft_app::geo2d::Point2;
use camcraft_app::geometry::{Mesh, Point3, Triangle, cube};
use camcraft_app::operation::{self, Height, OpParams, SrcRef};
use camcraft_app::schema::Operation;
use camcraft_app::tools::catalog;
use camcraft_app::world::new_world;

const TOP: f64 = 12.0;
const BORE_TOP: f64 = 6.0;
const HALF: f64 = 2.05;

fn flip(t: &Triangle) -> Triangle {
    Triangle::new(t.a, t.c, t.b)
}

/// The 40 x 40 face at `z` around the square hole `2 HALF` wide at the
/// origin; `up` winds it to face +Z, else -Z.
fn ring(z: f64, up: bool, f: &mut Vec<Triangle>) {
    let o = [(-20.0, -20.0), (20.0, -20.0), (20.0, 20.0), (-20.0, 20.0)];
    let i = [(-HALF, -HALF), (HALF, -HALF), (HALF, HALF), (-HALF, HALF)];
    let p = |(x, y): (f64, f64)| Point3::new(x, y, z);
    for k in 0..4 {
        let n = (k + 1) % 4;
        let (a, b, c, d) = (p(o[k]), p(o[n]), p(i[n]), p(i[k]));
        if up {
            f.extend([Triangle::new(a, b, c), Triangle::new(a, c, d)]);
        } else {
            f.extend([Triangle::new(a, c, b), Triangle::new(a, d, c)]);
        }
    }
}

/// A 40 x 40 x 12 plate with a square bore at the origin, 6 mm deep.
/// `from_top`: the bore opens on the top face, blind to Z 6. Otherwise
/// it opens on the bottom face and stops at Z 6, under 6 mm of solid
/// (the part of #6853). Outward-wound.
fn plate(from_top: bool) -> Mesh {
    let outer = cube(Point3::new(-20.0, -20.0, 0.0), Point3::new(20.0, 20.0, TOP));
    let mut f: Vec<Triangle> = outer.facets[4..12].to_vec();
    if from_top {
        let inner = cube(Point3::new(-HALF, -HALF, BORE_TOP), Point3::new(HALF, HALF, TOP));
        f.extend(outer.facets[0..2].iter().cloned());
        ring(TOP, true, &mut f);
        f.extend(inner.facets[4..12].iter().map(flip));
        f.extend(inner.facets[0..2].iter().map(flip));
    } else {
        let inner = cube(Point3::new(-HALF, -HALF, 0.0), Point3::new(HALF, HALF, BORE_TOP));
        f.extend(outer.facets[2..4].iter().cloned());
        ring(0.0, false, &mut f);
        f.extend(inner.facets[4..12].iter().map(flip));
        f.extend(inner.facets[2..4].iter().map(flip));
    }
    Mesh::from_facets(f)
}

fn world_of(from_top: bool) -> (World, History) {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("plate", plate(from_top)));
    let t = catalog().into_iter().find(|(n, _)| *n == "DR-0400").map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, "DR-0400", t).expect("tool"));
    (world, h)
}

/// One stored Z hole at the origin from `entry_z` to `floor_z`.
fn drill_op(entry_z: f64, floor_z: f64, through: bool, r: f64) -> Operation {
    let hole = Hole { xy: Point2::new(0.0, 0.0), radius: 2.0, entry_z, floor_z, through, stepped: false };
    let params = OpParams::Drill {
        break_through: None,
        break_through_from: Default::default(),
        clearance_z: Height::fixed(r + 15.0),
        retract_z: None,
        top_z: Height::fixed(r),
        bottom_z: None,
        cycle: CycleChoice::Drill,
        peck: 0.0,
        dwell: 0.0,
        feed: 120.0,
        plunge_feed: 80.0,
        holes: vec![hole],
        cross: vec![],
        picks: Default::default(),
    };
    Operation {
        tool: "DR-0400".into(),
        src: SrcRef::Entity("plate".into()),
        params,
        stamp: None,
        setup: None,
        area: Default::default(),
        coolant: Default::default(),
        after: Default::default(),
        suppressed: false,
    }
}

#[test]
fn a_stored_through_hole_over_a_bottom_bore_is_refused_at_r6_and_r14() {
    let (world, _h) = world_of(false);
    for r in [BORE_TOP, 14.0] {
        // The stored list of #6853: a through hole entering at Z 6.
        let err = operation::generate(&world, &drill_op(BORE_TOP, 0.0, true, r), "").err();
        assert_eq!(err.as_ref().and_then(|e| e.location()), Some(Point3::new(0.0, 0.0, TOP)), "R {r}: {err:?}");
        let e = err.map(|e| e.to_string()).unwrap_or_else(|| panic!("R {r}: the drill through 6 mm of solid generated"));
        for word in ["stored hole 1 at (0.000, 0.000)", "solid part over its entry Z 6.000", "to Z 12.000", "detect the holes again"] {
            assert!(e.contains(word), "R {r}: the refusal names '{word}': {e}");
        }
        assert!(!e.contains("raise Top of Part Z"), "R {r}: the refusal must not advise a higher R plane: {e}");
    }
}

#[test]
fn a_stored_hole_that_matches_a_real_blind_hole_generates() {
    let (world, _h) = world_of(true);
    for r in [TOP, 14.0] {
        let (tp, _) = operation::generate(&world, &drill_op(TOP, BORE_TOP, false, r), "").unwrap_or_else(|e| panic!("R {r}: {e}"));
        assert!(!tp.cycles.is_empty(), "R {r}: the blind hole is drilled");
    }
}
