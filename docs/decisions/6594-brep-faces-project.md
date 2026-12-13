## #6594 - The B-rep face table in the project file (slice S1b)

Source: the plan of #6594, the maintainer's order on the issue that takes
the recommendations M1 to M7 with its conditions (a) to (d), and the owner's
decision O4. S1a (`6594-brep-faces.md`) recorded M1 to M7 for the import.
This file records what S1b does under each of them, the owner questions
that are still open, and the choices of this slice. This slice changes no
facet, stamp, toolpath or posted G-code.

### M1 to M7 in this slice

- **M1 (`tri_face` is a contract):** not touched. The stored ranges are the
  ranges that S1a built from `tri_face`; the load trusts them only when they
  tile the facets that load with them.
- **M2 (read-only `kernel::brep_view`):** not touched. The load reads no
  kernel code.
- **M3 (arc angles from the vertices):** not touched. An edge is stored as
  S1a read it, `Unread` included, and loads as it was stored.
- **M4 (store the table, optional field):** done here. See "The key" below.
- **M5 (which tolerance an edge carries):** not touched. The stored
  `tolerance` is the stated one, as in S1a. O4 (the measured gap) belongs
  to the slice that adds it.
- **M6 (sheets and partial meshes):** the body kind is stored and loads
  back (`solid`, `sheet`, `partial`).
- **M7 (`forward`):** stored and loads back.

### The key

- **Chosen:** the optional key `EntityDto.brep_faces`
  (`project/brep_faces_dto.rs`): serde default, not written when there is
  no table, read leniently, and no `PROJECT_VERSION` step. Condition (a)
  holds: `EntityDto` has no `deny_unknown_fields` (the same as
  `source_faces`), so an older build ignores the key and opens the file
  (pin `an_older_reader_ignores_the_key`). Only a table that
  `brep_faces::of` gives (one that stands for the facets now) is saved.
- **Why:** re-reading the STEP file at each open is slow, needs a new mesh,
  and depends on the pinned kernel version (M4).
- **Dropped:** a version step (it makes an older build refuse the file,
  which condition (a) does not allow).
- **Cost to change:** low. A later build can drop the key; older files then
  open without a table.

### The load check

- **Chosen:** a table lands only when all of these hold, in this order: the
  key reads; the ranges tile the facets and every id is inside the table
  (`BrepFaces::tiles`); every body span is inside the facets, faces and
  edges; every vertex of a plane, cylinder or cone face is within the
  table's chord plus `VERTEX_SLACK_MM` of its surface
  (`BrepFaces::vertex_check`, `geometry/src/brep_faces_check.rs`). Else the
  model opens without the table, and the load gives one note:
  `model '<name>': its B-rep face table <why>; it is dropped, and the model
  opens without it` (pins `a_key_that_does_not_read_is_dropped_and_the_file_opens`,
  `a_table_that_does_not_tile_or_fit_the_facets_is_dropped_at_load`,
  `a_table_for_other_facets_is_dropped_at_load`).
- **Why:** the Prime Directive asks for a visible diagnostic. A load note
  reaches the user; a log line alone does not.
- **Dropped:** a log line only (the `source_faces` precedent); refusing the
  file (condition (a)).
- **Cost to change:** low.

### The vertex check refuses a broken frame

- **Chosen:** `vertex_check` now fails a plane, cylinder or cone whose
  direction is zero or not finite, and a chord that is not a finite length
  of zero or more. Before, such a face was skipped as if it were a spline
  (pins `vertex_check_refuses_a_degenerate_frame_instead_of_skipping_it`,
  `vertex_check_refuses_a_chord_that_is_not_a_length`).
- **Why:** a table read from a file must not pass the check by a broken
  frame. The import does not run the check. The `model_brep` readout of
  the plate still reads `ok` (test
  `the_interface_plate_tiles_its_facets_and_keeps_its_cylinders`), and so
  does the geometry test of `step::faces` that runs the check.
- **Dropped:** a second check only in the loader (two checks of one law).
- **Cost to change:** low.

### The chord of the check comes from the table

- **Chosen:** the check uses the chord that the stored table states. A file
  that states a very large chord weakens the vertex check of its own table
  only. It cannot refuse a file or move a facet, and no slice uses the
  table for output yet.
- **Why:** the model keeps no other record of the chord it was meshed at.
- **Dropped:** a fixed upper limit (no source for a number).
- **Cost to change:** S2 and S3a, which use the table for output, check the
  faces they use again against the facets (plan, S2 step 3).

### A face id past `u32`

- **Chosen:** the ranges are read as `(usize, usize, u32)`; a face past
  `u32` does not read, and the table is dropped with the note.
- **Why:** no cast in the loader.
- **Cost to change:** none; the file form is the same JSON array.

### Open owner questions (taken without asking)

The owner has not answered these. Each takes the plan's recommended
option. None of them changes this slice.

- **O1:** a hole on a modelled thread takes the minor diameter, and the
  readout gives both values. Applies to S2.
- **O2:** a targeted stamp salt plus the table digest, not a version bump.
  Applies to S2, S3a and S3b.
- **O3:** the hole source stays out of `Hole`. Applies to S2.
- **O5:** a post header note on an exact ride. Applies to S3a.
- **O6:** sub-issues S1a to S4; #6550 closes with S2 and #6546 with S3a.
  This PR only refers to #6594; it opens no sub-issue.
