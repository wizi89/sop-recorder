# Step numbers are labels, taken from the file name

> Partly superseded by [ADR 0007](./0007-a-recording-is-one-file-outside-the-output-folder.md): the step number is stored in the recording's file, not taken from a file name. It is still a label that never changes.

A step's number is the `NN` in `step_NN.png`, given at capture and never changed. A failed capture or
a deleted step leaves a gap; nothing is renumbered, and the UI and every command address a step by
this number, never by its position in a list. Renumbering on delete was rejected: boxes, sidecars and
the server's pairing of screenshots with step metadata all key on the number, and renaming files
mid-review would open a window where they disagree.

## Consequences

- The server receives `step_NN` parts that may skip numbers and pairs them with the per-step metadata
  in ascending order (see `docs/server-contract.md`).
- Deleting a step does not cut the narration, so what was said during it can appear in a neighbouring
  step of the guide.
