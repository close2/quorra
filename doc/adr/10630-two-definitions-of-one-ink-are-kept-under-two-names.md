# 10630 — Two definitions of one ink are kept under two names

Status: accepted. Session 3417. Findings 3239-M08 and 3219-C12. Clauses: ISO 19005-2 and ISO 19005-4 section 6.2.4.4; ISO 32000-2 §8.6.6.4, §8.6.6.5
(Tables 70 and 72), Table 400. Amends ADRs 1188 and 9555.

## Context

PDF/A admits one alternate space and one tint transform for an ink's name. A file assembled from two others often has two. A screen paints each
colour space through its own, so the two show two colours, and choosing one repaints the marks of the other.

| mitigation | what is lost |
|---|---|
| each definition after the first under an ink's name of its own (`ink-renamed`) | on a screen, or a printer without the ink, nothing. A press that has the ink prints the renamed one in its alternate colours or on a plate more, and a window that simulates the press's plates shows the same |
| one of the definitions for all (`supply`, `winner = "first"` or `"most-used"`) | the colour of every mark painted through the others |
| the page as a picture | the page's content |
| stop | the archive |

## Decision

1. The first is built, and every profile takes it but `refuse-any-loss`. `winner` stays, for the operator who knows which definition is the ink's.
2. The new name is the old one with a number, `Spot (2)`, never a name the file gives an ink. It is written at every place that says it: the
   `Separation` array, the `DeviceN` names, `Colorants` and `MixingHints` where that space's own entry is the renamed definition, and the
   `DeviceColorant` of a separation's page. A resource that happens to be called as the ink is keeps its name.
3. `All` and `None` have no second name and need none: §8.6.6.4 has every processor ignore the alternate space and the tint transform of
   both, so their definitions are made one and nothing is lost, under every profile.
4. A `DeviceN` space without an entry for an ink defined twice is given the first definition, the one that keeps the name. It was refused.
5. The definitions are compared once: each use against one use of each definition before it, at most 256 of them. What was compared is
   remembered by the pair of objects, so uses that name the same objects ask nothing again, and one file asks at most 131 072 comparisons. Four hundred uses of two
   definitions asked some 160 000 comparisons and ask at most 800 now, and as many again to write them. Past either the refusal says that the bound is this
   program's.

## Consequences

The halftone of an ink (§10.6.5.6 names colourants as keys) is not followed: it is a press's, and the press's plate has another name now. The loss
says that.

Tests: `tests/archive/inks_of_two_definitions.rs`; `inks::tests::four_hundred_uses_of_two_definitions_ask_at_most_twice_as_many_comparisons`.
