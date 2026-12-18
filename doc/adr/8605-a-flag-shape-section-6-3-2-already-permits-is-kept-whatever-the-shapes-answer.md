# 8605 — A flag shape section 6.3.2 already permits is kept, whatever the shapes answer

Session 3050. Status: **accepted**. Row: `annotations/printable-and-visible` (ISO 19005-2 and ISO
19005-4 section 6.3.2). Context: ISO 32000-2 §12.5.3 (Table 167), §12.5.6 (Table 171); ADRs 0177,
2210, 2851, 6150; `doc/todo/72` §4.

## Context

Ranked over the veraPDF corpus under `as-shown` and `as-if-printed`, the `not-built-yet` groups no ADR
argues were four of two documents each. Three are argued:
`logical-structure/role-map-terminates-at-a-standard-type` is the operator's `role-map` (ADR 6301),
part 4's `fonts/cid-system-info-agrees-with-the-cmap` names three collections (ADR 8486), and
`graphics/named-resources-are-defined`'s two name a colour space, pattern or shading that has no
empty value (`doc/todo/72` §2 item 5). The fourth is
`annotations/printable-and-visible` under `as-shown` at part 4: `6-3-2-t02-fail-a` and `-e`, each one
`Line` with its own appearance, refused by the flag plan's "outside the configured shapes".

`-a` states `/F 5`, Invisible and Print. ADR 2851 reads an `Invisible` bit on a Table 171 subtype as
the bits beside it, since Table 167 says it "[a]pplies only to annotations which do not belong to one
of the standard annotation types and for which no annotation handler is available". Beside it is
Print alone, which section 6.3.2 permits. But `AnnotationFlagAnswers::for_flags` answers only the two
failing shapes, hidden at rest and visible but not printing, and Print alone is neither, so the plan
stopped on a mark that is on the screen and on paper.

## Decision

`in_place::partition_flags` keeps an annotation whose shape flags `flags_permitted` passes, before
asking the configured shapes. It is in the population only because its stated `/F` fails, so the
one failing bit is that `Invisible`. `flags_permitting` writes it clear, which changes nothing drawn
or printed. The report's heading for kept annotations now covers both cases: a hidden mark now
shown, and an `Invisible` that goes with nothing else changed. Each line still gives the old and
new `/F`.

`-e` states `/F 268`: Print, NoZoom and ToggleNoView, with NoView clear. Table 167 makes ToggleNoView
"invert the interpretation of the NoView flag for annotation selection and mouse hovering", and this
reader does that (ADR 0177), so the line is hidden while the pointer is on it. Clearing the bit loses
that hover behaviour. Removing the annotation loses a mark that is shown at rest and printed. Neither
loss is one the shipped profiles name, so the refusal stays and Q2551 asks the owner.

## Consequences

- `-a` converts under `as-shown`; veraPDF 1.30 finds the output compliant at part 4, and it draws as
  the source draws. Under `as-if-printed` it already converted, by the site-wide removal: that
  removes a mark that prints for a bit that means nothing there, and it is the next item to take.
  The profile's `discard` is the operator's word for hidden annotations, which this one is not.
- Test: `invisible_on_a_standard_subtype_is_read_as_the_flags_beside_it` gains `/F 5` and `/F 21`
  at 2b and 4. Both fail on the old source.
