# 3231 — Two readers of one entry agree, and a reference is followed

2026-12-23, `pdf-viewer-lane3`, branch `round-3231` on `eeb1b5cb1`. ADRs 9797 to 9804; no owner question (Q2732 unused).
Review 3223, groups G2, G3, G4, G6, G7, G9, G11 and G12: sixteen findings fixed, two found fixed beneath. A draft written without
a compiler was applied; it had two compile errors. Each new test was run against the base's code and failed there, except the
controls named so below. The owner's audit files are untouched.

- **T10** The objects of a `/DSS` update are every object its values are written in (ADR 9797). **T15** and **T27** are round
  3210's and 3236's; T15's test is `a_signature_on_a_kid_that_inherits_its_field_type_is_listed`, T27's two are new controls.
- **T03** A button with `/V` and no `/AS` shows the state `/V` names (ADR 9798, over ADR 3416 point 1).
- **T04, T05, T18, T28** An FDF's parent field is matched and inherited from, an empty partial name is a level, an array crosses
  as values, and an XFDF body is XML (ADR 9799). T28 is not followed for a multi-line field, whose line ends XFDF writes as LINE FEED.
- **T16** A `/Count` below the number of the node's own children is counted (ADR 9801).
- **T13, T17** A `/ToUnicode` array is read to its bracket; an absent `/WMode` is the CMap file's (ADR 9802).
- **T11** Title and Caption are block level (ADR 9803).
- **T02, T24** Fourteen markup subtypes have a window; a non-number in `/QuadPoints` leaves a link its `/Rect` (ADR 9804).
- **T06, T07, T08** An indirect name in `/Fields`, a thread's number, a navigation node's own links (ADR 9800).
- **T14** Three sentences corrected; an external object of another `/Type` is said (`model/xobject-type-wrong`).

**Changed from the draft.** A caret now has a window, so a caret grouped with a strike-out that states a `/Popup` had two windows of
the same words: the group has one, its primary's (`popup.rs`, ADR 9804), and two unit tests whose premise was a caret without a window
use a free text annotation. An array inside a `/ToUnicode` array takes its one code. Three functions were split for length.

**Pages that move.** Of the pinned corpus none (`raster_golden` 974 held, 0 moved). A census of the 5 202 local files and of every
tenth of the corpus cache (9 797 files, 40 pages each) finds T16 and T17 nowhere and T03 in two files of the Tika poppler set:
`poppler-75979-1.pdf` page 1 now shows its field's `/V /1` as one crossed button and the other blank, and `poppler-65306-0.pdf`
pages 1 to 3 their boxes' state (§12.7.5.2.3).

**Left.** The `filter_map(as_number)` readers outside these groups (`content/xobject.rs`, `content/pattern/tiling.rs`, `type3.rs`,
`soft_mask.rs`, `image/`, `pdf-colour`, `pdf-transform/src/redact*`), an overstated `/Count`, and a store in an object stream.
No teaching stage was stamped: every stage the gate names was stale on the base, from the trains beneath.

**Gates.** `final.sh` over 34 packages (the changed crates and every reverse dependency), the stamp equal at start and end: fmt 0,
clippy 0, bins 0, Windows lint 0, nextest 0 (11 851 passed; audit failures 0, expected 0), `turn_path` 0, `launch_path` 0, fuzz 0,
`corpus` 0, `raster_golden` 0, `drawn_while_read` 0. Rustdoc 101 on one link to a private item; the link was made plain text, and
rustdoc 0, fmt 0 and clippy of `pdf-model` 0 on that source. Conformance without `records` 100: 576 of 577, the teaching stamps
alone. Base and final: the `turn_path` rows equal, every `launch_path` instruction row within 0.13 % but one, 0.8 % lower. `records` alone: 0.
