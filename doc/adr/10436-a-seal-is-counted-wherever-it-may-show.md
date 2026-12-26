# 10436 — A seal is counted wherever it may show

Status: accepted. Session 3378. Findings 3375-C01 and C02. Clauses: ISO 32000-2 §12.5.3 Table 167, §12.7.5.5. Corrects point 2 of ADR 10379.

## Context

One signature has one annotation (§12.7.5.5), and a widget that shows nothing was not counted. A widget with `NoView` was among those,
and so was one that left out `/Subtype` or `/Rect`. The first is printed, or appears under the pointer; the second is drawn.

## Decision

A widget is unseen, and may stand beside a seal, in three cases: it is `Hidden`; it is `NoView` with neither `Print` nor
`ToggleNoView`; or its rectangle covers nothing. A dictionary is asked as a widget as soon as it states one of `/Type /Annot`,
`/Subtype`, `/Rect`, `/AP` or `/MK`, because readers draw one that leaves out what Table 166 requires.

§12.7.5.5 has a processor treat a signature whose widget is `NoView` as not visible. That is about what to tell a person of one
signature, and it does not take the seal off the page on paper.

Test: `what_a_change_was::one_signature_shown_by_two_widgets_is_not_one_signature_applied`.
