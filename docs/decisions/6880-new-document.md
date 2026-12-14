## #6880 - The blank document is one app function, and MCP gets `new_document`

**What was decided.**

- `world::blank_document(prev)` makes the blank document. It builds a
  fresh `world::new_world()` and copies only the user's preferences (the
  theme and the colour-vision remap, `world::carry_preferences`) from the
  document that it replaces.
- File > New in the window calls it, then retires the window's own state
  through the same `reset_for_open` that Open uses.
- MCP `new_document` calls it in a headless session and clears undo
  history, the file path, the read-only flag and the disk stamp, the same
  way `open_project` does.
- The old in-place reset (`clear_named` plus one setter for each singleton)
  is gone.

**Why.**

- A fresh world holds every document singleton at its default by
  construction. No hand-kept list can miss one.
- The old list had already missed six that the project file saves:
  `PostOptions`, `PostScriptOptions`, `ProgramInfo`, `ActiveSetup`,
  `WorkMaterialDef` and `RibbonPins`. A blank document kept them from the
  last document.
- Open already swaps in a fresh world (`new_world` + load), so the window
  copes with a world swap.
- Theme and colour vision are the user's preferences (#877). The project
  file neither saves nor loads them, so they carry over, as on Open.

**Unsaved changes (convention followed).**

- The window's New keeps its prompt (`hold_if_unsaved`), which runs before
  the command.
- A live MCP session refuses `new_document` (`LIVE_REFUSED`), as it
  refuses `open_project`: the tool would replace the user's document
  without that prompt. The refusal names File > New.
- A headless session does not check for unsaved changes, as
  `open_project` does not. Its tool description says that unsaved changes
  are not kept.
- While a background `generate` runs, `new_document` is refused, as
  `open_project` is, because it replaces the world where the worker's
  result lands.

**Considered and dropped.**

- A `reset_document(world)` that resets each singleton in place, in the
  existing world. It keeps the hand list that the issue names as the
  defect.
- A `Session::new_document`. The Session type is WP13 of #6875 and is not
  built here. `blank_document` is the function that WP13 can call.
- A `discard` or `force` flag for headless MCP. No headless tool has one
  today. A flag would be a new convention, not this package's.

**Side effects of the change.**

- File > New now also resets the hole scan and frames the (empty) view,
  as Open does.

**Cost to change later.** Low. One function, with two callers.
