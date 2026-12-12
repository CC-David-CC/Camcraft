## #6509 - Trace edge follow: the path slice

The reporter asked for this slice in chat: Trace follows a 3D model edge
with a control point and can cut part of a loop. Form mills stay refused
(#3369) until the gouge check and the stock simulation read the tool
outline (#3370, #3371).

**What was decided**

- **A record on Trace, not a new kind.** `OpParams::Trace` gets an optional
  `edge` record: `radial` and `depth` (the control point's distance from the
  tool axis and its height above the tip, mm), `side` (`on`, `left`,
  `right`, `outside`, `inside`) and an optional `keep` (two plan points).
  Absent, the Trace is the planar trace, byte for byte.
- **The path law.** The tool stays vertical. In plan view the axis is the
  edge offset by `radial` to the stated side (`camcraft-geometry`'s region
  offset for a closed loop, its side offset for an open chain). Each path
  point takes the height of its nearest foot on the edge (the higher foot
  of a tie), less `depth`. Points are at most 0.5 mm apart.
- **Climb sense.** The material is on the right of the travel (clockwise
  spindle): outside a closed loop the travel is clockwise, inside it is
  counter-clockwise; left of an open chain it follows the drawn direction,
  right of it the travel runs back.
- **Depth passes.** `depth` is reached in steps of the Trace's `stepdown`.
  A stepdown that needs more than `MAX_PASSES` (100 000) passes, and a path
  of more than `MAX_EDGE_MOVES` (5 000 000) moves, are refused by name
  before the path is built (review of PR #6661).
- **The kept run.** `keep` holds two plan points. A closed loop is cut from
  the foot of the first point forward (in the travel sense) to the foot of
  the second; an open chain keeps the stretch between the two feet in its
  drawn direction. One kept run is for one picked edge. A kept run of a
  closed loop is offset as an open chain in the loop's travel sense, so
  the side sign turns with that sense: outside is the left of a clockwise
  travel and the right of a counter-clockwise one.
- **The gouge law.** An edge-follow Trace is not a mark: `is_mark_kind` is
  false for it and its depth law is `Keep` (the solid law, nothing
  excused). A cut into the part blocks the post unless the model shows the
  cut. The planar Trace keeps the mark law. The keep law holds for an
  edge follow on each source that is the part: the pocket family's
  "no stock region, nothing to keep" reading does not apply, because the
  picked edges are the part's own.
- **The hop plane.** The planner checks the hop plane only against the
  highest point of the picked edges. A rapid at that plane over a taller
  part feature is judged by the same solid law as each other move, and it
  blocks the post (`a_hop_through_a_taller_feature_is_judged_and_blocks_the_post`).
- **The stamp.** The whole edge-follow record (radius, height, side and
  kept run) is part of the operation's generation stamp, after a tag. A
  planar Trace keeps the stamp bytes that it had.
- **The plunge.** Each pass rapids down to `plunge_height` over the higher
  of Top Z and the pass start, then plunges at the plunge feed. Bottom Z is
  a floor: a tip under it is refused by name.
- **Refused by name in this slice:** a 3+2 tilt, a sketch (DXF) source, a
  start or exit pick, 'Do not touch' items, a vertical edge stretch, a side
  that does not fit the chain, an inside offset wider than the loop, a
  retract plane under the edge, and a kept run with more than one edge.
- **File step v99.** A file whose Trace states the record writes v99, above
  every other conditional step (v98 is #4718's floor stock step), so an
  older reader refuses it instead of posting a planar trace that the
  author did not see.
- **Old planner only.** The record is planned by the old Trace planner.
  The path kernel's Trace recipe (#4891) does not plan it yet.

**Why**

- A record on Trace keeps the operation that users and other CAM products
  call a trace; a new kind would repeat the registry, UI and file rows.
- The nearest-foot height is the edge height under the control point,
  which is what the control point follows. The higher foot of a tie keeps
  the tip off the lower of two near stretches.
- The keep law is the strict one. A mark budget is for an engraved line,
  not for a cut whose depth and offset the user types.

**Considered and dropped**

- A mark budget from the control point: dropped. The budget would excuse
  a cut that the model does not show.
- A start and exit pick for the partial loop (#3325): dropped for this
  slice. A pick only moves the start; the kept run needs two ends.
- A viewport pick for the kept run: left for a later slice. This slice sets
  it through MCP `edit_operation` and the UI shows whether one is set.

**Cost to change later**

- The record is additive. A later slice can add the kept-run pick, the
  tilt, the start and exit picks and the form mill without a file step
  other than its own.
