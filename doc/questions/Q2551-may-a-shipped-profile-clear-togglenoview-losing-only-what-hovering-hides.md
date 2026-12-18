# Q2551 — May a shipped profile clear `ToggleNoView`, losing only what hovering hides?

Source: round 3050; ADR 8605; `crates/pdf-archive-convert/src/in_place.rs` (`partition_flags`).
Status: **open** — answered when `A2551-may-a-shipped-profile-clear-togglenoview-losing-only-what-hovering-hides.md` exists beside this file.

## What the round found

veraPDF's part 4 `6-3-2-t02-fail-e` is a `Line` with its own appearance and `/F 268`: Print, NoZoom and
ToggleNoView, with NoView clear. ISO 19005-4 section 6.3.2 requires ToggleNoView clear. ISO 32000-2
Table 167 makes the bit "invert the interpretation of the NoView flag for annotation selection and mouse
hovering". This reader does that (ADR 0177): the line is drawn at rest and printed, and is not drawn while
the pointer is on it or the annotation is selected.

The conversion has two ways to meet the row, and each loses something:

- **Clear the bit.** What is shown at rest and what prints stay the same, and the line now stays drawn
  under the pointer. No loss the shipped profiles name describes this.
- **Remove the annotation.** This is `hidden-annotation`, which `as-if-printed` takes for the whole site.
  It loses a mark that is on the screen and on paper.

## What the tree does meanwhile

`as-shown` refuses the file: the flag plan answers only hidden-at-rest and visible-nonprinting shapes,
and this is neither. `as-if-printed` removes the line. A configuration can answer it with `preserve` on
the site (`HiddenAnnotationShown`), which clears the bit.

## The ask

Should the shipped profiles name a loss for ToggleNoView, cleared where NoView is clear, so that what
shows at rest and what prints are kept and only the hover behaviour goes? **Recommended: yes**, as a third
flag shape that `as-shown` and `as-if-printed` both answer `preserve`, reported per annotation and in
`xmpMM:History`. The alternative, removing the annotation, loses more than a reader of either profile
would expect.
