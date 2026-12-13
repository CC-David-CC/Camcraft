## #6827 - Regenerate toolpaths from the ribbon

**Decided.** Start `Regenerate all` immediately. Show progress and Cancel
in the Issues card, as for `Regenerate stale`.

**Why.** The user can stop a long job even when the program has few
operations. The number of operations alone gives no reliable time estimate.

**Dropped.** A confirmation dialog for large programs would need a threshold.
Users would still need Cancel during the job.

**Cost to change.** Add a prompt before the ribbon starts the batch and
test both answers. The worker can keep its progress and cancel controls.

### MCP

**Decided.** Track `MCP: Regenerate all` separately. Make regeneration of
current operations an explicit choice for a whole program.

**Why.** The synchronous `generate` handler and the background request
parser must accept the same choice. See `crates/app/src/mcp/tools.rs`
(`generate`) and `crates/app/src/mcp/background.rs` (`generate_call`).

**Dropped.** Changing the meaning of `generate` without arguments would
make existing scripts rebuild current operations.

**Cost to change.** Update both paths and their tests together. Regenerate
the tool reference and update the guide.
