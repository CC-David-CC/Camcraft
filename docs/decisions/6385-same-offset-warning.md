## #6385 - same work offset warning

**Decided.** Two or more setups that post the same work offset give one
row in the Issues card at level Review (a warning). The row names every
setup that shares the offset and the offset word of the post. Its fix
opens the Post page of the last of the setups. It blocks neither Generate
nor the post: the post gate decides alone.

**Why.** A setup name does not move the part, so a flipped second setup
on G54 is easy to miss. One shared offset can be correct, so the row is
not a refusal. Level Review is the existing "current, with warnings to
read before the post" level.

**Dropped.**
- A new `Fix` variant that opens the WCS page, where the picker is. It
  changes the shared `Fix` enum and its matches, which other open Issues
  card PRs also change. The existing Post page fix is used.
- A row for each pair of setups. One row for each shared offset is shorter.
- Level Failed or a refusal in the post. The issue asks for a warning.

**Cost to change.** Low. The rows are in
`crates/ui/src/egui_app/issues_card/same_offset.rs`, built inside the
per-revision cache of `setup_refusals.rs`.
