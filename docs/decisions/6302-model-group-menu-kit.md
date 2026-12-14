## #6302 - Model group picker on the kit menu (slice I)

**What was decided.** The model group chooser and the member checklist
(`model_group_menu.rs`) are rows of the kit menu popup (`Menu::popup`). A
group, a model, "New model group...", "Apply members" and "Cancel" are menu
rows. A member row is a check row that keeps the menu open.

**Behaviour kept.** The same commands and values are committed: one
`SetMembers` for a group pick or for Apply, one `Create` for "New model
group". A click on the group that holds the model changes nothing. A press
outside closes the picker only when it hangs on a Browser row. Escape does
not close the picker. The kit menu reports a close for Escape, a press
outside and a lost window focus; the picker does not read that report and
keeps its own rule. Tests pin each case.

**Why.** Audit group I of #6292: menus drawn by hand on an `Area` use the
kit menu. A hand-drawn panel with raw `ui.button`, `ui.checkbox` and
`ui.selectable_label` gave a second look for the same control.

**Dropped.** Escape as Cancel (docs/ui/structure.md section 2 says Escape is
Cancel for a prompt). The owner of this slice asked for no behaviour change.
A later issue can switch it on by reading `out.close`. The other hand-drawn
Area menus (ribbon group menu, View door) are other slices.

**Cost to change.** Low: one `out.close` branch in `draw_picker`.
