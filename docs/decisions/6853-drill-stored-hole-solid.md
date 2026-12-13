## #6853 - Drill refuses a stored hole with part solid over its mouth

**Decided.** `generate` for a mill Drill now checks each stored Z hole
against the model before the cycle is made
(`crates/app/src/operation/drill_solid.rs`). A vertical probe on the hole
axis counts facet crossings (parity). If there is a run of part solid longer
than 0.05 mm above the hole's stored entry Z, the operation is refused. The
message names the hole (its index, XY and diameter), its entry Z and the Z
span of the solid, and tells the user to detect the holes again. It does not
tell the user to raise the R plane. The check runs before the R-plane law,
so R 6 and R 14 get the same refusal.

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
the solid over its stored mouth with status ok, and only the break-through
notes showed. The R-plane refusal at R 6 gave advice that led straight to
that gouge. The stored entry Z is the list's own claim of where material
starts on the hole; part solid above it means the list is wrong for this
model.

**Dropped.**
- Refuse any part solid on the axis above the hole floor (the first draft).
  The quick gate showed that it refuses a pinned workflow: a hole entered by
  hand on a blank model (the model is the plate, the hole is not modelled),
  in `bore_cycle`, `drill_prior`, `drill_prior_kinds`, `drill_reach` and
  `drilling_cross`. Whether a hand-entered hole may drill a model that has
  no hole is a separate product question. This PR keeps that behaviour and
  closes the case of the issue, where the solid stands over the stored
  mouth.
- Run hole recognition again in `generate` and match the stored list
  against it. Recognition reads the whole mesh, folds counterbores, and has
  its own tolerances. A match by XY and radius would refuse holes that the
  user moved or typed by hand on purpose, and it costs one full recognition
  for each generate.
- Sample points along the axis with a skew ray for each point. One vertical
  line gives all crossings in one pass over the facets.

**Cost to change later.** Small: one module and one call in the Drill Z arm
of `generate.rs`. To refuse solid below the mouth as well (a hand-entered
hole in a blank model), change the start of the probe from `entry_z` to
`floor_z` in `solid_on_axis` and update the five suites above.

## Kept parts of a stock source are judged one part at a time (review of #6870)

**Chosen.** `keep_law::parts_in_stock` returns the facet range of each kept
part beside the concatenated facets, and the job carries the ranges
(`GenJob::keep_bodies`). The stock-source arm of the Drill passes them to
`stored_holes_in_air`, as the part-source arm passes `Material::bodies`.
Why: crossing parity reads one closed body. Two kept parts in one place
doubled each crossing, and the pairs became zero-length runs, so the hole
passed (the review probe at `d368f0c`).

**Dropped.**
- Signed crossings (a winding number) over the concatenated mesh. That
  needs a consistent facet winding, and an imported mesh does not promise
  one; parity does not.
- Split the concatenated mesh into connected parts by shared vertices. Two
  copies of one part in one place share every vertex and would merge again.

**Cost to change later.** Small: one more field on the job; each other
reader of `keep_parts` ignores the ranges.
