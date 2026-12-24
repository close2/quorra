# 9987 — A document an action opens performs its own open action

Status: accepted. Session 3275. Review 3238's S1. Clauses: ISO 32000-2 §7.7.2 Table 29, §12.6.4.3, §12.6.4.4, §12.6.4.6, §12.3.5.1.
Code: `crates/viewer-core/src/interact.rs` (`open_action`), `viewer/opening.rs`, `viewer/outcomes.rs`, `open.rs` (`Reached`).

## Context

Table 29 gives `/OpenAction` as "an action that shall be performed when the document is opened", and does not say by whom. A document
opened in another's place performed its open action's scripts and nothing else of it.

## Decision

**It is performed whoever opened the document, before the first page's events**, with two limits.

- **Where the action that opened it named a place, the open action moves nowhere from there.** Tables 203 and 204 give `/D` as the
  destination to jump to. The person followed a link to that place. A launch action, and a collection's initial document, name no place, and
  the open action's own destination holds.
- **It goes on to no further document.** Two files whose open actions name each other would replace one another without end. The standard
  is silent on this, so it is a choice, and it is said by name on the document's page.

## What shows it

`tests/remote_go_to.rs`: `a_document_a_go_to_opens_performs_its_open_action_where_the_go_to_left_it`,
`a_document_a_launch_opens_is_shown_where_its_open_action_says`, `a_document_reached_by_an_action_goes_on_to_no_further_document`;
`tests/embedded_go_to.rs`: `the_document_the_walk_ends_in_performs_its_open_action`.
