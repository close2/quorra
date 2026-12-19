# 8711 — An outline destination outside the page tree is not part of the outline's run

Session 3064. Status: **accepted**. Finding 2363-W04. Context: ISO 32000-2 Annex F §F.3.10; §12.3.2.2.

`outline_claim` claimed everything the outline items reach that nothing had claimed. A page in the tree is a page walk's already,
but a `/Dest` naming a page object outside the tree ("page is an indirect reference to a page object", §12.3.2.2, which the tree
need not hold) brought that page and its whole closure — contents, fonts, images — into the run §F.3.10 gives the outline hierarchy,
and under `/PageMode /UseOutlines` into part 6. The `/O` hint table described that run faithfully; the run was not the outline.

**Decision.** The outline's walk stops at any dictionary whose `/Type` is `/Page`. Such a page then falls to part 9's closing run,
§F.3.10's "other objects that are part of the document but are not required for displaying pages". Not reported: the destination is
the producer's, and where it is written is a layout question with an answer.

**Test.** `linearize::tests::an_outline_destination_outside_the_tree_is_not_the_outline_s`: the outline run is the outline dictionary
and its item alone (seen to fail without the stop: the orphan page and its contents joined it).
