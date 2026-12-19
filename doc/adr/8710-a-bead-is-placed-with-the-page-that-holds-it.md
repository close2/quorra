# 8710 — A linearised file's bead is placed with the page that holds it

Session 3064. Status: **accepted**. Finding 2363-W03. Extends ADR 1293's list of the clauses that place an object a literal §F.3.7
walk would place elsewhere. Context: ISO 32000-2 Annex F §F.3.7 item b), §F.3.10; §12.4.3 Table 163.

A page's walk followed a bead's `/N` and `/V` into the beads of other pages, so every page holding a bead of a thread reached every
bead of it; a later page's own bead was filed as shared with the first page, in part 6. §F.3.10 places it: "the thread dictionaries
themselves shall be located with the document catalog dictionary and the bead dictionaries with the individual pages", and §F.3.7's
item b) names which page — "\[t]he B (beads) array and all bead dictionaries, if any, for this page".

**Decision.** `Boundaries` carries each bead's `/P` page, and `Boundaries::stops` — now the one stop rule both walks use — stops a
page's walk at a bead whose `/P` names another plan page. A bead is a dictionary whose `/Type` is `/Bead` or that states the four
entries Table 163 requires of every bead (`/N`, `/V`, `/P`, `/R`). This is ADR 1293's fourth exception to the literal walk.

**Test.** `linearize::tests::a_bead_is_placed_with_the_page_that_holds_it`: two pages, one bead each, chained; the second page's bead
is in its own section and not in the first page's shared objects (seen to fail with the bead clause disabled: `[5, 6]` shared).
