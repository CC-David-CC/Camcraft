## #6386 - Pocket: the Rest machining group names the earlier operations that supply its stock

**Decided.**
- New `camcraft_app::rest::rest_sources(world, name, setup)`. It is the generator's own chain (`chain_of`) filtered on `cut`, the filter that `prior_digest` and the staged rest simulation use. It returns the names in program order, or the carry refusal that generation reports. An earlier operation that cut nothing (never generated, empty path, probe) is not a source.
- The 2D Pocket Rest machining group shows the names in its folded summary and in one line under the "Rest stock from" row: "Rest from previous operations: <names>". With no cutting operation ahead the line says "no earlier operation has cut a path". A refused carry shows the refusal. The entered-tool source names no operation, because the generator reads none.
- The read is cached on `State` (`frame_cache.rest_sources`). The key is the operation name, its setup and `prior_digest`, the same digest the operation's stamp reads. A still frame walks no chain.
- A draft operation that does not exist yet shows no names.

**Why.** Every name on the page comes from the data the generator reads, so the page cannot name an operation that the path does not use.

**Dropped.**
- Changed-region display: needs the stale region of the earlier operation; a later slice.
- 2D Adaptive: its page has no Rest group yet (#1446). The group is a larger slice; this PR is `Refs`.
- The floor-layer test (Entered tool cannot see it): the generator side is pinned by `a_roughing_pass_that_stops_above_the_floor_leaves_the_whole_pocket`; the entered-tool half is not added here.

**Cost to change.** Low: one function in `rest/across.rs`, one cache file and one summary function.
