# 2877 — The confined window takes the media-files word, and offers the restriction levels at run time

Lane 6 (audit), in `pdf-viewer-lane6`, branch `round-2877` from `main` at `b3ffaae06`. Audit queue Q024: review
2316's R03 and R04, each checked open on this base before it was fixed.

**R03 (ADR 7221).** `quorra-confined`'s `CARRIED` listed six words and not `viewer_host::MEDIA_FILES`, so the
`--media-files=M` its usage line names was refused at launch. It is carried now; the level stays on this side, where
every clip's hand-off reads it (ADR 3201), as the link, submission and launch levels do. The command line is read by
`arguments::read`, a function of the words, and `Host::launched_with` is the one place the window takes its levels.
Tests: `a_launch_takes_each_media_level_and_obeys_it` (each of the four taken; `refuse` declines a clip unasked,
`ask` puts it on the card; `warn` and `open` start this machine's player, which a test does not) and
`every_carried_act_word_is_taken_and_the_rest_refused`, whose population is `CARRIED` itself.

**R04 (ADR 7221).** The R card offered four machine acts and no restriction. It now draws `Restrictions::rows`' two
scopes whole (13 operations, four levels each, and the document scope's way back), then the machine heading and the
five acts this window performs (`OFFERED`: submission, launched document, media file, link, file beside). The window
holds the departures beside its policy (`Host::departures`). A restriction chosen is `Restrictions::chose`'s
`Command::Restrict`, dispatched to the worker (held in order behind a busy exchange). The window's levels are what a
worker started again is told, and the departures go when a document opens, as the core's `Open` forgets them.
Embedded documents (refused at every level) and scripts (pinned, A193) are left off. Tests in `permissions::tests`:
`the_card_offers_every_operation_in_both_scopes`, `a_window_level_chosen_on_the_card_reaches_the_worker` (copy: ask
sends the window policy with `Extract` at `Ask`), `a_document_level_departs_and_goes_with_the_document`, and the act
walk rewritten to start below the scopes and to take the submission's four.

**Queue.** 2316-R03 FIXED r2877 (ADR 7221), 2316-R04 FIXED r2877 (ADR 7221), tests above. 2316-R06 stays open, so Q024
is not closed. No ledger row changed: both findings are host controls, not a clause. No owner audit file edited.
One teaching stage was owed a re-read, the text-copy walk's stage 5 (`events.rs`): re-read whole, it stands (the
confined window still has no copy gesture), stamped.

**Gates.** `final.sh` over `viewer-ui` (no workspace crate depends on it; no public type
changed, so no fuzz stage) and `conformance`, one run, stamps equal: fmt 0, clippy 0, bins 0, windows 0, nextest 0
(188 run, 188 passed), audit-diff 0 (failed 0, expected 0), doc 0, conformance 100 (this paragraph's placeholder
alone, `every_record_since_the_rule_states_its_gates`). Conformance reran on this record: 0 (540 of 540).

**Left.** (1) 2316-R06 (A193(4)'s `launchURL` and `submitForm`). (2) The document scope's departures carried across a
worker's resume rather than dropped with the re-open.
