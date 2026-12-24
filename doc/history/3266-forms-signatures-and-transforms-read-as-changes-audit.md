# 3266 — Forms, signatures and transforms, read as changes

2026-12-24, `pdf-viewer-audit3266`, `round-3266` at `3d0e67bb3`. A read-only audit; no code changed.

- **Subject.** Half of round 3256: signatures, transforms, syntax, scripts, FormCalc, XFA forms, the virtual file system and fuzzing.
  Round 3265 reads the drawing half.
- **Result.** [Review 3266](../reviews/3266-forms-signatures-and-transforms-read-as-changes-audit.md), `3266-C01` to `C11`: 1 high,
  2 medium, 8 low. C07 weighs on the train, though main has the same fault.
- **The one to fix first.** C07: an object with `/FT` is ranked as a field whatever the signed file uses it for. A layer configuration
  prepared so can be changed after signing, and the change reads as a fill, or as a time stamp that no level counts.
- **With it, C01.** ADR 9893's list of the entries that name an annotation lacks three the standard has, so a permitted edit of
  such a note is reported as one the signature forbids.
- **Also found.** A script queued behind a question still reads an old choice value and old layers and annotations; more than 4 096
  different edits in one run make none; a refused trigger's fields never reach the realm; a font program can lose its first line
  behind a wrong indirect length; a character reference with leading zeros is not recognised when removed words are looked for.
- **The second pass** read what the first had left and added C07 to C11: also `/T` taken for an annotation's name in other actions, an
  XFA value left marked as a group, an overwrite refused where the mode is right already, and holes in a shading the page keeps.
- **Question.** None.
- **Not covered.** What lies away from every change in three `xfa-form` layout files, and the ledger's notes.
- Six fix groups, and no two share a file.

**Gates.** None ran: the round changed no code and its brief forbids building, so there was nothing for a gate
to judge. No gate ran (0 of 0).
