# 8510 — `quorra` offers the fresh copy on its question card

Session 3038. Status: **accepted**, built in `crates/viewer-ui/src/bin/quorra/dispatch.rs` (`App::offer_fresh_copy`,
`App::write_fresh_copy`) and `app.rs`. Answers review 2473's W03 for `quorra`. Test: `viewer-ui`
`window::headless::a_refused_update_offers_the_fresh_copy_on_the_card_and_its_yes_writes_it`.

## Context

ADR 4220 gave the reason the winit and confined windows only printed ADR 4219's offer: "no dialogue". `quorra` has a
yes/no question card, which it already uses for the revocation fetch. A reader who started it from a desktop saw a
save that did nothing, and the document's edits could not be saved in that window at all.

## Decision

`Event::FreshCopyOffered` puts `viewer_host::saving::fresh_copy_question`'s words on the card, as the question
`Pending::FreshCopy { document }`. "Go ahead" asks for
the copy under the document's own handler (`CopyProtection::Carried`), the chooser's one-press default in the other
windows. The card names that cipher and says the copy under new passwords is in the GTK, Qt and Windows windows: a
yes/no card has no room for four password entries. `Event::FreshCopy` is written with `viewer_host::saving::fresh_copy`
beside the file of the document the offer named, focused or parked, and `Command::Written` takes the mark off once
it is on disk (ADR 8415). Where another question is already waiting, the offer is said and not put, and the next
save offers it again (ADR 8416).

## Consequences

- `quorra-confined` still prints the offer; it has no card of its own. That is W03's remaining half.
