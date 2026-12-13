## #6853 - Drill refuses a stored hole whose axis crosses part solid

**Decided.** `generate` for a mill Drill now checks each stored Z hole
against the model before the cycle is made
(`crates/app/src/operation/drill_solid.rs`). A vertical probe on the hole
axis counts facet crossings (parity). If there is a run of part solid longer
than 0.05 mm above the hole floor, the operation is refused. The message
names the hole (its index, XY and diameter) and the Z span of the solid, and
tells the user to detect the holes again. It does not tell the user to raise
the R plane. The check runs before the R-plane law, so R 6 and R 14 get the
same refusal.

- The solid is the part. That is the source model when it is a part
  (`part_solid`), with each body of a multi-model selection read on its own.
  When the source is the stock, it is the kept parts. A stock source with
  no kept part has nothing to judge.
- Three probe lines stand 1 µm off the axis at odd angles. Two of the three
  must agree before a hole is refused. The axis can pass exactly through a
  facet vertex (a cone tip), where one crossing count is not defined.
- A probe that reads an odd crossing count (an open mesh) gives no verdict
  for its line, so a leaky mesh does not refuse a good hole. The other
  laws (R plane, reach, verify) still apply.
- Lathe axial holes and cross (radial) holes are not changed. They have
  their own doors (`axial_doors`, `cross_drill`).

**Why.** The stored list is kept on purpose, so that a model edit cannot
silently redefine a hole (`HoleDto` doc). Until now nothing checked that the
list still fits the model. A stale or hand-typed hole drilled from R through
solid with status ok, and only the break-through notes showed. The R-plane
refusal at R 6 gave advice that led straight to that gouge.

**Dropped.**
- Run hole recognition again in `generate` and match the stored list
  against it. Recognition reads the whole mesh, folds counterbores, and has
  its own tolerances. A match by XY and radius would refuse holes that the
  user moved or typed by hand on purpose, and it costs one full recognition
  for each generate.
- Check only between the R plane and the hole entry. The issue's case at
  R 6 has air between R and the stored entry (the bore itself). The solid is
  above the mouth, so the whole axis above the floor is read.
- Sample points along the axis with a skew ray for each point. One vertical
  line gives all crossings in one pass over the facets.

**Cost to change later.** Small: one module and one call in the Drill Z arm
of `generate.rs`. A tighter check (the whole body disk, not the axis) would
replace `solid_on_axis` only.
