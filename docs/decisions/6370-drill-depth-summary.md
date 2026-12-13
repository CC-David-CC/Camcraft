## #6370 - Drill Geometry tab: hole count beside Detect holes, and a depth summary

**Decided.** The Holes field of a Drill operation now starts with one row:
"Selected holes: N" and the Detect holes button. The button moved from below
the list to this row, so an empty operation shows the count and the recovery
action together. The summary of floor, break-through basis, point extension
and deepest tip Z sits under the list. It covers the through holes of the
list as one summary (the deepest hole), not one block for each hole.

**Source of the numbers.** The summary calls `drilling::through_tip_run`, the
function the generator calls for the posted tip run, with the same cycle,
tool, break-through and basis. A test compares the summary tip Z with the
generator's own note on the public part `hole_on_pocket_wall.step`.

**No summary.** A stated Bottom (the floors are set by hand), a list with no
through hole, an unknown tool and a refused tip angle show no summary. The
summary never shows a guessed value.

**Dropped.** One summary block for each hole (long at 1280x720); a summary
for blind holes (a blind hole breaks nothing through, its tip is its floor);
a summary on Bore and Thread (the issue names Drill only).

**Not done.** The issue names the refusal of an empty Drill. That refusal is
the Generate button's refusal line, not the Geometry tab. This change does
not move that line. A cross (radial) hole has no summary.
