## #6629 - The new mesh memos leave with their document

**Decided.** The selection Z span memo (`operation/heights_sel_memo.rs`)
moved from a thread-local store to one process store with a thread id
per entry, the same shape as the setup bounds memo of #5933. A new
`camcraft_app::world::forget_closed_document` drops every kept answer of
both stores, on every thread, that names a released mesh. `new_world`
calls it, and the UI calls it in `NewDocument` (the tab's close) and in
`reset_for_open`, after the old world and history are gone. The UI stale
reason memo (`issues_card/stale_reason_cache.rs`) is cleared in full at
the same two places. Pins: `a_closed_document_frees_its_kept_selection_spans`,
`a_new_document_frees_the_kept_selection_spans`,
`a_closed_document_frees_its_kept_entity_bounds` (app) and
`closing_a_document_frees_both_kept_meshes`,
`replacing_a_document_frees_both_kept_meshes` (UI).

**Why.** A `Weak<[Triangle]>` keeps the inline triangle allocation of a
dropped mesh until the entry goes. Before this, the two new memos pruned
only on their own next lookup, so a closed document's meshes stayed
allocated until another lookup. `new_world` alone was not enough: the
open path builds the new world before it drops the old one.

**Dropped.** A full clear of the two app stores: it is cheaper to reason
about, but the stores are shared by every thread of a process, so a clear
from one test thread would make the walk counter pins of other threads
flaky. Pruning dead entries frees the same memory once the owners are
released. A full clear stays right for the UI memo, which is the UI
thread's own and whose key holds the document version anyway.

**Cost to change.** Small: one function in `world.rs` and two calls in
`state.rs`. A new mesh memo hooks into `forget_closed_document`.
