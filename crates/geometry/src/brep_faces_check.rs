//! The vertex check of a B-rep face table (#6594): every vertex of every
//! facet must lie on the surface of its face, within the chord tolerance the
//! mesh was made at and one micrometre. A table that fails it is stale or
//! wrong and is dropped, never used (the load check of the project file).
//! Provenance: point-to-plane, point-to-cylinder and point-to-cone distance,
//! as any analytic-geometry text gives them. No HSMWorks material consulted.

use crate::brep_faces::{BrepFaces, FaceSurface};
use crate::geometry::{Point3, Triangle};

/// The slack above the chord (mm): one micrometre.
pub const VERTEX_SLACK_MM: f64 = 0.001;

fn sub(a: [f64; 3], b: Point3) -> [f64; 3] {
    [a[0] - b.x, a[1] - b.y, a[2] - b.z]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// The distance (mm) of `p` from `surface`, for a plane, cylinder or cone;
/// `None` for a face that is a spline or other (not checked) and for a
/// degenerate frame.
#[must_use]
pub fn distance_to(surface: &FaceSurface, p: Point3) -> Option<f64> {
    let direction = |axis: [f64; 3]| {
        let n = dot(axis, axis).sqrt();
        (n.is_finite() && n > 1e-12).then(|| [axis[0] / n, axis[1] / n, axis[2] / n])
    };
    match surface {
        FaceSurface::Plane { origin, normal } => {
            let n = direction(*normal)?;
            Some(dot(sub(*origin, p), n).abs())
        }
        FaceSurface::Cylinder { origin, axis, radius } => {
            let d = direction(*axis)?;
            let q = sub(*origin, p);
            let along = dot(q, d);
            let perp = [q[0] - along * d[0], q[1] - along * d[1], q[2] - along * d[2]];
            Some((dot(perp, perp).sqrt() - radius).abs())
        }
        FaceSurface::Cone { origin, axis, radius_at_origin, half_angle } => {
            let d = direction(*axis)?;
            let q = sub(*origin, p);
            let along = -dot(q, d);
            let perp = [q[0] + along * d[0], q[1] + along * d[1], q[2] + along * d[2]];
            let radius = radius_at_origin + along * half_angle.tan();
            Some((dot(perp, perp).sqrt() - radius).abs() * half_angle.cos().abs())
        }
        FaceSurface::Spline | FaceSurface::Other => None,
    }
}

impl BrepFaces {
    /// Check that each vertex of each facet lies on its face's plane,
    /// cylinder or cone within `chord_mm` + [`VERTEX_SLACK_MM`]. A spline or
    /// other face is not checked. `Err` names the first facet that fails, a
    /// chord that is not a finite length of zero or more, or a plane,
    /// cylinder or cone with a zero or not finite direction (it is not
    /// skipped: a table read from a file must not pass by a broken frame).
    pub fn vertex_check(&self, facets: &[Triangle]) -> Result<(), String> {
        if !self.chord_mm.is_finite() || self.chord_mm < 0.0 {
            return Err(format!("its chord {} is not a length", self.chord_mm));
        }
        let limit = self.chord_mm + VERTEX_SLACK_MM;
        for r in &self.ranges {
            let face = self.face(r.face).ok_or_else(|| format!("facets {}..{} name face {}, which is not in the table", r.start, r.end, r.face))?;
            let checked = !matches!(face.surface, FaceSurface::Spline | FaceSurface::Other);
            for i in r.start..r.end {
                let t = facets.get(i).ok_or_else(|| format!("facet {i} is not in the mesh"))?;
                for p in [t.a, t.b, t.c] {
                    match distance_to(&face.surface, p) {
                        Some(d) if d.is_nan() || d > limit => {
                            return Err(format!("facet {i} has a vertex {d:.6} mm off its face {} (limit {limit:.6} mm)", r.face));
                        }
                        None if checked => return Err(format!("face {} has no usable direction", r.face)),
                        _ => {}
                    }
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::brep_faces::{BodyKind, BodySpan, BrepFace};
    use crate::face_ranges::FacetRange;

    /// One facet on the plane z = 0, held by one face of `surface`.
    fn one(surface: FaceSurface, chord_mm: f64) -> (BrepFaces, Vec<Triangle>) {
        let facets = vec![Triangle::new(Point3::new(0.0, 0.0, 0.0), Point3::new(1.0, 0.0, 0.0), Point3::new(0.0, 1.0, 0.0))];
        let table = BrepFaces {
            ranges: vec![FacetRange { start: 0, end: 1, face: 0 }],
            faces: vec![BrepFace { surface, forward: true, edges: Vec::new(), body: 0 }],
            edges: Vec::new(),
            bodies: vec![BodySpan { kind: BodyKind::Solid, facets: 0..1, faces: 0..1, edges: 0..0 }],
            chord_mm,
        };
        (table, facets)
    }

    fn plane(normal: [f64; 3], z: f64) -> FaceSurface {
        FaceSurface::Plane { origin: [0.0, 0.0, z], normal }
    }

    #[test]
    fn vertex_check_passes_a_plane_its_facets_lie_on() {
        let (t, f) = one(plane([0.0, 0.0, 2.0], 0.0), 0.01);
        assert_eq!(t.vertex_check(&f), Ok(()));
        // Off by the chord plus less than the slack: still on.
        let (t, f) = one(plane([0.0, 0.0, 1.0], 0.0105), 0.01);
        assert_eq!(t.vertex_check(&f), Ok(()));
    }

    #[test]
    fn vertex_check_refuses_a_plane_past_the_chord_and_the_slack() {
        let (t, f) = one(plane([0.0, 0.0, 1.0], 0.0115), 0.01);
        assert!(t.vertex_check(&f).is_err());
    }

    #[test]
    fn vertex_check_refuses_a_degenerate_frame_instead_of_skipping_it() {
        for surface in [
            plane([0.0, 0.0, 0.0], 0.0),
            plane([f64::NAN, 0.0, 1.0], 0.0),
            FaceSurface::Cylinder { origin: [0.0; 3], axis: [0.0; 3], radius: 1.0 },
            FaceSurface::Cone { origin: [0.0; 3], axis: [0.0; 3], radius_at_origin: 1.0, half_angle: 0.1 },
        ] {
            let (t, f) = one(surface.clone(), 0.01);
            assert!(t.vertex_check(&f).is_err(), "{surface:?}");
        }
    }

    #[test]
    fn vertex_check_refuses_a_chord_that_is_not_a_length() {
        for chord in [f64::NAN, f64::INFINITY, -1.0] {
            let (t, f) = one(plane([0.0, 0.0, 1.0], 0.0), chord);
            assert!(t.vertex_check(&f).is_err(), "chord {chord}");
        }
    }

    #[test]
    fn vertex_check_does_not_check_spline_and_other_faces() {
        for surface in [FaceSurface::Spline, FaceSurface::Other] {
            let (t, f) = one(surface, 0.01);
            assert_eq!(t.vertex_check(&f), Ok(()));
        }
    }
}
