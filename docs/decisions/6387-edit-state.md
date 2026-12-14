## #6387 - one edit state per operation, read from the post gate's freshness verdict (slice 1)

**Decided.** `operation::edit_state_of` gives one of five states for an
operation: `NoPath`, `Current`, `UnresolvedSelection(reason)`,
`Regenerate` and `Failed`. Each state comes from one `OpStatus` of
`status_of`, the verdict that the post gate reads (`posting.rs`,
`gated_ops`). `Stale` splits into `UnresolvedSelection` when the source
body, a picked feature or a selection height does not resolve (the same
questions as `stale_reason`, with `selection_stale_reason` and
`missing_source`), and into `Regenerate` otherwise.
`operation::kept_overrides` gives the typed heights
(`HeightReference::Fixed`) of an operation with a selection source:
these are the values that a re-pick keeps. The module is
`crates/app/src/operation/edit_state.rs`, a child of `stamp_stale.rs`.

**Why.** The issue asks that each UI word comes from the state that the
post gate reads. A state that is built from the same `OpStatus` cannot
read "current" while the freshness clause refuses the post. The test
`stale_rapid_law::edit_state` pins this for each state against
`posting::program_ops`. `stamp.rs` and `posting.rs` are over 400 lines,
so the new code is in a new file. `stamp.rs` keeps its line count: the
`#[path]` attribute moved onto the `mod` line to make room for the
re-export.

**Dropped.**
- A "check to rerun" state (a valid path whose cumulative-stock check
  is out of date). The app has no fact for it: the rest digest is part
  of the one path stamp (`stamp.rs`, the `R` term), so an upstream change
  reads `Regenerate`, as at the post. A separate verification stamp is
  safety-floor work for slice 2.
- A stored "override" flag. The height reference is already the fact:
  a re-pick moves each selection height and keeps each `Fixed` height.
- The UI words. They are slice 2 (issues card, `rows.rs`).

**Cost to change.** Low. The state is derived on each read and is not
saved in the project file. A new `OpStatus` variant fails to compile
in `edit_state_of` until it gets a state.
