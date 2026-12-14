# 7190 — Page 338's optional section under ADR 3917's `occur` defaults

Session 2873. Status: **accepted**. Closes review 2318's X12. Context: XFA 3.3 pages 263, 338,
339, 340, 341, 357, 786; ADRs 3917, 7150. Code: `crates/xfa-form/src/template.rs` (`Occur::read`),
`crates/xfa-form/src/merge.rs` (read, not changed). Tests: `xfa-form`
`template::tests::page_338s_optional_section_reads_a_maximum_of_its_minimum`, `tests/occur_defaults.rs`.

## Context

ADR 3917 reads an absent `max` as the `min`'s value: page 786 says the attribute defaults to the
value of the `min` property, and pages 263, 340, 341 and 357 build on that, Example 9.17 among
them. Page 338's prose says the opposite of its own Example 9.4: the nameless subform around
`DeliveryInstructions`, whose `occur` states `min="0"` alone, has no minimum and a default
maximum of one. No erratum settles it (review 2318), and no test held the template
the text prints where the two readings part.

## What the tests show

- **The template.** Under ADR 3917 the section reads `min` 0, `max` 0, `initial` 0. It does not
  vary, so it makes no template dynamic on its own; page 338's reading would make it vary between 0
  and 1, and page 333's test would call a template whose only varying `occur` it is dynamic.
- **The merge.** Example 9.4 merged with an order whose data carries `DeliveryInstructions`: no
  instance of the section, and no field, under either reading. The section is nameless, so
  transparent to binding (page 193); past its minimum of 0 an instance could come only from its
  field's indirect match (pages 346–347), which the merge declines out loud. So the Form DOM is the
  same under both readings, and the one difference is whether that decline is reported: under ADR
  3917's reading no further instance is permitted, so nothing is declined.

## Decision

The reading stands. Page 786 is the attribute's own definition, the majority of the text and its
worked example agree with it, and the test shows it costs page 338's example nothing a reader of
this merge sees today. If indirect matches are followed one day, the section would bind under
page 338's reading and not under this one: `page_338s_optional_section_under_the_majority_reading`
then names the change.
