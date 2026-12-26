# 10116 — A save refused is held under its cause, and its floor counts it

> **Amended by ADR 10241**: the refused saves of a rebuilt table are saved as copies, and `save_round_trip` judges each. The two
> lists by cause stay, as lists of copies; the floors count the saves again.

Status: **accepted**. ISO 32000-2 §7.5.5 (Table 15), §7.5.6; `CLAUDE.md` principle 1; ADRs 0334, 1011, 4309, 5933; A2196; asks Q2805.

## Context

`save_round_trip` had not judged a file since the project moved to this machine, which has no introspection data for poppler-glib. Given
the package unpacked (`GI_TYPELIB_PATH`, `LD_LIBRARY_PATH`), it was red. 88 saves were refused where its list named 23.

The 65 newcomers have one cause. Each file's newest section states a `/Root` numbered past its own `/Size`. ADR 5933 obeys Table 15 there: the entry
is ignored, the table then leads to no catalog, and the file is read by scanning. Every offset in the 65 tables is correct.
The refusal is right by the standard as this tree reads it. §7.5.6 leaves the old section in place and admits entries only for changed objects,
so an update chained to it makes a file whose other objects are still missing. ADR 5933 measured what drawing lost and did not say that saving ended.

## Decision

- **The 65 are a list of their own**, and a document enters it by its cause, computed from its newest section, never by its name alone. A
  file refused for any other reason still falls into the list of 23.
- **No floor is lowered.** 935 saves, 933 free texts and 80 field values were counted when the 65 still saved. Each of the 65 now counts in the place
  of the save it was, so a save lost for another reason still falls below the floor.
- **`issue15716.pdf`** joins the documents without a page, as it did in `corpus.rs`, for the reason ADR 5933 gives.
- **`issue9418.pdf`** leaves the files poppler cannot read: poppler 25.03 rebuilds it. Its save was then not seen, by our fault (ADR 10115), and is now.
- **`operator_list_cycle.pdf`** joins them: poppler 25.03 finds no page in the original.
- **A field with `/MaxLen 0` is not the one the gate fills.** Table 232 makes that the most characters its text may have, and ADR 2840 holds a
  value to it, so nothing typed there can be seen again. `bug1782564.pdf` begins with such a field; its second one is filled instead.
  A field whose value does not take is now named in the gate's print, with the reason.
- **Each test has its own directory**, emptied when it starts. Both saved one document under one name into the same place.
- **A missing package is one sentence** — the stage did not run, no saved file was judged, and what is missing — and the test fails with it.

## Consequences

The lists are those of the pinned mupdf 1.28.0, which `tools/batch.sh` names for every walk. The system's 1.25.1 fails on `poppler-67295-0.pdf` too.
Whether the 88 may be saved as a whole copy is the owner's to say (Q2805).
