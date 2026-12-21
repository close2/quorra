# 9383 — A `validate` test's level reads both of XFA's spellings, and an unlisted one is noted

Status: accepted. Answers review 2318's X14.

## Context

XFA 3.3 states `scriptTest`'s middle level twice and spells it two ways: page 385's description of
the attribute lists `disabled`, `warn` and `error`, and page 881's grammar gives
`scriptTest="error | disabled | warning"`. `nullTest` and `formatTest` are spelled `warning` on
both pages. `xfa_form::template` matched only `warning`, and read every other value — `warn`
included — as the default, silently.

## Decision

1. One reader, `template::level`, reads all three tests. `warn` and `warning` both read as the
   warning level for each of them: the two pages disagree, and a template written by either page
   means the same level, so neither spelling is the one the other is measured against.
2. A value neither page lists is read as the test's default (page 880 for `formatTest`, page 881
   for the other two) and noted as `Noted::AttributeUnusable`, which `pdf_model::xfa` records as a
   repair at the template's stream, as it already did for an unusable `occur`.

## Consequences

A template written by page 385 warns where it was refused before. Tests:
`script_test_warn_is_page_385s_warning`, `an_unlisted_test_level_is_noted`; both fail on the
previous reader.
