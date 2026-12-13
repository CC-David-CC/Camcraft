## #6780 - A closed drill point is read from the surface, not from the mesh

**What was decided.** The end of a bore is closed by a floor that leaves
the end plane (a drill point, a dome, a frustum) when a probe along the
axis, from inside the bore, meets past that end a facet that lies wholly
inside the bore's own cylinder and within four radii of the end. Four
probes are used, each half a radius off the axis, on the 3-4-5 bearing
and its quarter turns. One probe that hits is enough.

**Why.** The first rule of PR #6789 asked for one triangle with two rim
vertices and a third vertex more than the fit tolerance inside the bore.
A finer triangulation of the same cone has no such triangle, and the
bore then read as a top-entry through hole: the drill cut the solid
above it (Prime Directive). The new rule reads where the surface is. It
does not read how the surface is cut into facets or which facets touch
the rim.

**The uncertain case.** A cap that only some probes meet reads closed.
Closed is the safe side: a closed inner end is never a through hole from
the far side.

**Considered and dropped.**
- A patch connected to the rim by shared edges, like the planar floor
  rule. A mesh with T-junctions breaks the connection, and the bore then
  reads open, which is the unsafe side.
- Any facet that a probe meets past the end, without the limit to the
  bore's cylinder. That makes a through hole above a second wall read
  blind, which changes holes that are correct today.
- Probes at more than one distance from the axis. The planar floor rule
  probes at half a radius, and a stepped hole with a pilot wider than
  that reads through. The same distance keeps a flat step and a conical
  step on one verdict.

**Cost to change later.** One function, `point_closes` in
`crates/motion/src/drilling/mouth.rs`, and the pins in
`crates/motion/src/drilling/tests_bottom_bore.rs`.
