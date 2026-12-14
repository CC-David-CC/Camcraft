## #6372 - Playback readout: tip Z, work offset, deepest cut, fixture verdict

**Decided.**
- The playback place gets a second line with four more fields: the tip Z, the work offset
  of the current operation, the deepest cutting Z, and the verdict of the
  Fixture check. A rapid move says `(rapid)` after the tip Z.
- The tip Z is `Script::at(t).pos.z`. The deepest cut is the lowest Z of
  the fed moves of the same `Script`. Both read one script, so they cannot
  disagree.
- The fixture verdict is the Fixture row of the Checks tab, read from the
  Checks cache (`State::check_rows`). There is no second walk.
- The deepest cut and the work offsets are computed once per
  `doc_version` (`sim_readout::cached_facts`). A frame only reads them.

**Why.** The issue asks for a readout that explains what a verified pass
covered. One source for each number removes the case where the readout and
the verify result differ.

**Dropped.**
- Per-body fixture coverage. The Checks rows hold the names of operations,
  not bodies. A per-body list needs a new check output; it is a follow-up.
- Arc sampling for the deepest Z. A vertical-plane arc is Z-monotone
  (`cl::plane`), so its endpoints give the range.
- One long line. The place line stayed one line, and at 1280x720 it cut the
  readout. The readout now has its own second line under the place; the
  whole text is its hover text, so a narrow card loses nothing.

**Cost to change.** One module (`crates/ui/src/sim_readout.rs`) and the
place line in `playback_card.rs`.
