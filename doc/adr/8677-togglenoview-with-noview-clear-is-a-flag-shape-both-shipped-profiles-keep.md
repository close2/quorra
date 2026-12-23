# 8677 — ToggleNoView with NoView clear is a flag shape both shipped profiles keep

Session 3060. Status: **accepted**; the entry's condition amended by ADR 9818. Row: `annotations/printable-and-visible` (ISO 19005-2 and
ISO 19005-4 section 6.3.2). Context: ADRs 0177, 1234, 1285, 8605, 8621; `doc/questions/Q2551`,
`doc/questions/A2551`.

## Context

veraPDF's part 4 `6-3-2-t02-fail-e` is a `Line` with `/F 268`: Print, NoZoom and ToggleNoView, NoView
clear. Section 6.3.2 requires ToggleNoView clear. ISO 32000-2 Table 167 makes the bit "invert the
interpretation of the NoView flag for annotation selection and mouse hovering", so the line is drawn at
rest and printed, and hidden only under the pointer or while selected, which this reader does (ADR
0177). `as-shown` refused it (neither configured shape answered it) and `as-if-printed` removed a mark
that prints. Q2551 asked whether the shipped profiles should name a loss for it; the owner (A2551):
"i don't think a third profile is necessary. Just make it visible in the 2 profiles."

## Decision

- **A third flag shape, `hidden-on-hover`**: ToggleNoView and Print set, Hidden, Invisible and NoView
  clear, read as `shape_flags` reads them (an Invisible that means nothing on a standard subtype
  does not count, ADR 8621). `[site."annotations/printable-and-visible".shape."hidden-on-hover"]`
  answers it with `stop`, `discard` or `preserve`. ToggleNoView beside any other forbidden bit stays
  outside every shape and is refused.
- **Both shipped profiles answer it `preserve`.** The annotation stays and is written with
  `pdf_archive::flags_permitting`'s value, ToggleNoView clear and its other bits the producer's.
  Nothing drawn at rest or printed changes; the hiding under the pointer is what goes.
- **The loss is named twice**: per annotation in the report (its own heading, with the stated and
  written `/F`), and in the file's `xmpMM:History`, an entry naming each annotation. The entry is a
  condition: a packet that will not take it refuses the flag rewrite, and an annotation kept at this
  loss makes the packet one this conversion writes.
- **The shape is answered before either policy.** A profile that names it and neither other shape,
  which is `as-if-printed`, keeps its site-wide removal for every other annotation exactly as before;
  where the removal then takes nothing the row is met by the flags written in place
  (`AnnotationFlagsByShape`), and the no-cost readings of ADRs 6200 and 8621 do not fire while one is
  kept. A profile naming the other shapes asks this one beside them; where it does not name it, the
  shape keeps the answer it had (refused in a shaped plan, removed site-wide).
- **Not a `Loss` variant.** The shape row's `preserve` is the operator's answer; a second
  authorisation key for the same choice would let the two disagree.

## Consequences

- `-e` converts at part 4 under both shipped profiles; veraPDF 1.30.3 finds both outputs compliant
  and the source failing 6.3.2 test 2 only, and each output renders pixel for pixel as the source.
- The other profiles are unchanged: `keep-everything` already shows the whole population, and the
  `try` profiles name no shape.
