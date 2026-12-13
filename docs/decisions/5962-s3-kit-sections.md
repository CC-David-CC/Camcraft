# 5962 slice 3: groups without a header switch draw as the kit section

- Decided: `layout::group`, `group_open` and `group_tip` draw through the
  kit's `section_with_key` when the call has no header switch (`enabled` is
  `None`). The disclosure state key stays `("camcraft.group", title)`.
- Why: the owner decision of 6 Dec 2026 says to conform to SolidCraft. The
  kit function exists at the pinned rev, so no rev bump and no new dependency.
- Dropped: a group with a header switch keeps its own header drawing. The
  kit section has no header checkbox. This gap goes to SolidCraft as a
  proposal. The local drawing is deleted when the kit has it.
- Dropped: the ad hoc collapsing headers (for example the one in
  `start_exit_rows.rs`) stay for a later slice.
- Cost to change: low. One branch in `group_inner`.
