# 9554 — A stop at a site outlasts a loss granted elsewhere

Status: accepted. Session 3178. Review 3166 finding A06. Clauses: ISO 19005-2
section 6.7.4. Builds on `doc/rfc/0007` section 1, ADR 2066.

## Context

A `discard` grants its loss for the whole document. `only-metadata-loss` accepts `language-identifier` for the
catalog's `/Lang` and stops at an element's; at PDF/A-2a both rows bind, so the first answer wrote over the
second row's entries.

## Decision

**A site the configuration answers `stop` keeps its refusal whatever loss another row accepted.**
`Configuration::stopped(target)` names those sites, `ArchivePlan::stopped` carries them, and the decision taken
at one of them is `Unauthorised` where it takes a loss that site's own remedy costs. A photograph
granted at `fonts/font-programs-embedded` takes none: `as-if-printed` stops where a transfer function would be
dropped and photographs the page with the function applied (ADR 2889), and it still does. Only a site the profile *names* stops this way; one it leaves out still takes
the document-wide grant, as before. `fonts/font-programs-embedded` with a `text-as-image`,
`glyphs-from-to-unicode` or `unreadable-program` key is not among them, because such a row grants part of its
own site.

**`--authorise <loss>` still answers a stopped site**, because it is a person speaking after the file and about
the whole document.

Tests: `what_a_profile_answers::a_stop_leaves_the_photograph_another_row_grants`, and `::a_stop_at_one_site_outlasts_the_loss_another_site_accepts` (the entry was
`Authorised` before); `quorra-transform`'s
`verbs::a_stop_in_a_configuration_stands_until_the_command_line_accepts_its_loss`.
