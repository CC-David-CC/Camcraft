//! A bore that opens on the bottom and ends in a drill point.
//! Provenance: original plate-and-cone fixture for #6780. The 118°
//! included angle is the common twist-drill point; the mesh is ours.

use super::tests::{circle, circle_cw, drill_tool, params, ring_walls};
use super::{bottom_opening_note, drill, recognize, recognize_cross, CrossHole};
use crate::cl::MoveKind;
use crate::geometry::{Point3, Triangle};

const N: usize = 32;
const BORE_R: f64 = 5.0;
const SHOULDER_Z: f64 = 10.0;
const PART_Z: f64 = 20.0;

/// Axial length of a 118° drill point for radius `r`: the generator
/// stands 59° off the axis, so `r / tan(59°)`.
fn point_length(r: f64) -> f64 {
    r / 59.0_f64.to_radians().tan()
}

/// Flat annulus `r0..r1` at `z`. `up` is a +Z normal (material below).
fn annulus(r0: f64, r1: f64, z: f64, up: bool) -> Vec<Triangle> {
    let (a, b) = (circle(0.0, 0.0, r0, N), circle(0.0, 0.0, r1, N));
    let at = |p: (f64, f64)| Point3::new(p.0, p.1, z);
    let mut t = Vec::new();
    for i in 0..N {
        let j = (i + 1) % N;
        for [p, q, r] in [[a[i], b[i], b[j]], [a[i], b[j], a[j]]] {
            t.push(if up {
                Triangle::new(at(p), at(q), at(r))
            } else {
                Triangle::new(at(p), at(r), at(q))
            });
        }
    }
    t
}

/// Cone from the circle at `z_rim` to a tip at `z_tip`.
fn point_fan(z_rim: f64, z_tip: f64, r: f64) -> Vec<Triangle> {
    let rim = circle(0.0, 0.0, r, N);
    let tip = Point3::new(0.0, 0.0, z_tip);
    let mut t = Vec::new();
    for i in 0..N {
        let j = (i + 1) % N;
        let a = Point3::new(rim[i].0, rim[i].1, z_rim);
        let b = Point3::new(rim[j].0, rim[j].1, z_rim);
        t.push(Triangle::new(a, b, tip));
    }
    t
}

/// The same cone surface as `point_fan`, cut by extra rings. Ring
/// `t` sits at `rim + t * (tip - rim)`. Each band quad is split on
/// one diagonal, or on the other when `flip` is set.
fn ringed_point(z_rim: f64, z_tip: f64, r: f64, rings: &[f64], flip: bool) -> Vec<Triangle> {
    let rim = circle(0.0, 0.0, r, N);
    let tip = Point3::new(0.0, 0.0, z_tip);
    let at = |i: usize, t: f64| {
        let (x, y) = rim[i % N];
        Point3::new(x * (1.0 - t), y * (1.0 - t), z_rim + t * (z_tip - z_rim))
    };
    let mut out = Vec::new();
    for i in 0..N {
        let mut t0 = 0.0;
        for &t1 in rings {
            let (a, b, ai, bi) = (at(i, t0), at(i + 1, t0), at(i, t1), at(i + 1, t1));
            if flip {
                out.push(Triangle::new(a, b, ai));
                out.push(Triangle::new(b, bi, ai));
            } else {
                out.push(Triangle::new(a, b, bi));
                out.push(Triangle::new(a, bi, ai));
            }
            t0 = t1;
        }
        out.push(Triangle::new(at(i, t0), at(i + 1, t0), tip));
    }
    out
}

/// Plate Z 0..20. The bore opens on the bottom and ends in a 118°
/// point whose shoulder is at Z 10, inside the part. `cone` builds
/// the point from (rim Z, tip Z, radius).
fn bottom_opening(cone: impl Fn(f64, f64, f64) -> Vec<Triangle>) -> Vec<Triangle> {
    let mut m = ring_walls(&circle(0.0, 0.0, 20.0, N), 0.0, PART_Z);
    m.extend(ring_walls(&circle_cw(0.0, 0.0, BORE_R, N), 0.0, SHOULDER_Z));
    m.extend(annulus(BORE_R, 20.0, 0.0, false));
    m.extend(annulus(0.0, 20.0, PART_Z, true));
    m.extend(cone(SHOULDER_Z, SHOULDER_Z + point_length(BORE_R), BORE_R));
    m
}

/// The same plate, but the point is the floor of a bore that opens
/// on the top face. That one is a downward blind hole.
fn top_opening(cone: impl Fn(f64, f64, f64) -> Vec<Triangle>) -> Vec<Triangle> {
    let base = SHOULDER_Z;
    let mut m = ring_walls(&circle(0.0, 0.0, 20.0, N), 0.0, PART_Z);
    m.extend(ring_walls(&circle_cw(0.0, 0.0, BORE_R, N), base, PART_Z));
    m.extend(annulus(BORE_R, 20.0, PART_Z, true));
    m.extend(annulus(0.0, 20.0, 0.0, false));
    m.extend(cone(base, base - point_length(BORE_R), BORE_R));
    m
}

/// A top-mouth bore with this point is one downward blind hole.
fn assert_top_mouth_blind(mesh: &[Triangle]) {
    let holes = recognize(mesh);
    assert_eq!(holes.len(), 1, "{holes:?}");
    let h = holes[0];
    assert!(!h.through, "{h:?}");
    assert!((h.entry_z - PART_Z).abs() < 1e-6, "{h:?}");
    assert!((h.floor_z - SHOULDER_Z).abs() < 1e-6, "{h:?}");
    assert!(recognize_cross(mesh).is_empty());
}

#[test]
fn a_top_mouth_118_point_stays_downward_and_blind() {
    assert_top_mouth_blind(&top_opening(point_fan));
}

#[test]
fn a_bottom_opening_118_point_is_not_a_top_entry_through_hole() {
    assert_no_top_entry(&bottom_opening(point_fan));
}

/// Review of #6789: each fan triangle is cut by a ring 0.2 % of the
/// way to the tip. The ring radius is 4.99 mm, so no rim triangle
/// reaches more than `FIT_TOL` inward. The surface is the same cone.
#[test]
fn a_bottom_point_split_by_a_ring_near_the_rim_is_not_a_through_hole() {
    let cone = |z0, z1, r| ringed_point(z0, z1, r, &[0.002], false);
    assert_no_top_entry(&bottom_opening(cone));
    assert_top_mouth_blind(&top_opening(cone));
}

/// A second triangulation of the same cone: three uneven rings, one
/// exactly under the probe radius, and the other quad diagonal.
#[test]
fn a_bottom_point_split_by_uneven_rings_is_not_a_through_hole() {
    let cone = |z0, z1, r| ringed_point(z0, z1, r, &[0.001, 0.3, 0.5], true);
    assert_no_top_entry(&bottom_opening(cone));
    assert_top_mouth_blind(&top_opening(cone));
}

/// No downward hole, one blind +Z cross hole from the bottom face,
/// and the top-entry cycle is refused or names the bore.
fn assert_no_top_entry(mesh: &[Triangle]) {
    let down = recognize(mesh);
    let cross = recognize_cross(mesh);
    let tool = drill_tool(8.0);
    let mut cycle = params(&tool, &down);
    // R at the part top: the clearance check's own advice ("raise
    // Top of Part Z") puts the rapid here. A plunge from that plane
    // through the shoulder cuts the solid above the bore.
    cycle.r_z = 22.0;
    cycle.clearance_z = 30.0;
    let path_note = match drill(&cycle) {
        Ok(path) => {
            let plunges: Vec<_> = path
                .moves
                .iter()
                .filter(|m| m.kind == MoveKind::Plunge)
                .map(|m| (m.from.z, m.to.z))
                .collect();
            let cuts_solid = plunges
                .iter()
                .any(|(from, to)| *from > SHOULDER_Z && *to < SHOULDER_Z);
            format!("plunges {plunges:?} cuts_solid={cuts_solid}")
        }
        Err(e) => format!("drill refused: {e}"),
    };
    assert!(
        down.is_empty(),
        "a bottom bore is not a downward hole: {down:?}; cross {cross:?}; {path_note}"
    );
    assert_eq!(cross.len(), 1, "{cross:?}");
    assert!((cross[0].origin.z - 0.0).abs() < 1e-6, "{:?}", cross[0]);
    assert!((cross[0].dir.z - 1.0).abs() < 1e-9, "{:?}", cross[0]);
    assert!(
        !cross[0].through,
        "the point closes the inner end: {:?}",
        cross[0]
    );
    let note = bottom_opening_note(mesh, &cross[0]).unwrap_or_default();
    assert!(note.contains("opens on the bottom"), "{note}");
    assert!(note.contains("cut solid"), "{note}");
    assert!(!note.contains("raise"), "{note}");
    assert!(
        path_note.contains("no holes") || path_note.contains("opens on the bottom"),
        "no top-entry toolpath, and the refusal names the bore: {path_note}"
    );
}

/// #3555: a +Z blind cross hole with no bottom face around the mouth
/// is a side hole a setup turn pointed down, not this bore.
#[test]
fn a_downward_mouth_with_no_bottom_face_is_not_named() {
    let h = CrossHole {
        origin: Point3::new(10.0, 0.0, -35.0),
        dir: Point3::new(0.0, 0.0, 1.0),
        radius: 3.0,
        entry_d: 0.0,
        floor_d: -8.0,
        through: false,
    };
    assert!(bottom_opening_note(&[], &h).is_none());
}
