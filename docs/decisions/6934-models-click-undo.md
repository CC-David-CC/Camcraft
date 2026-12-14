# 6934: undo after a Models click in an open operation

Chosen: the Models click stays a selection. Selection is not on the undo
timeline (`History::execute_ephemeral`). A one-step selection memory, kept
only while an operation is open, lets the next Undo restore the old
selection first. History is not touched, so a second Undo still undoes the
real step.

Dropped: making the click a history step (it would put selection on the
timeline for every click); making Undo skip the operation step (it would
skip a real step); a status line only (does not stop the deletion).
