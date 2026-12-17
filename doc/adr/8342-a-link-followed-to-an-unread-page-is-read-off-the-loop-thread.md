# 8342 — A link followed to an unread page is read off the loop thread

Session 3017. Status: **accepted**, built in `crates/viewer-host/src/loading.rs` (`may_turn`,
`turns_whatever_it_meets`) and the two `turn`s that read them (`viewer-host` `native_window.rs`, `viewer-ui`
`quorra/dispatch.rs`). Answers review 2394's U04. Test: `viewer-host` `loading::tests::a_link_to_an_unread_page_hands_its_read_out`.

## Context

Only `GoTo` and `Tick` left the event-loop thread (ADRs 2344, 2360). A link click (`Command::Activate`), an outline
or thread row, a find hit or a step back through the history reached §12.3.2's destination inside `Viewer::handle`,
whose settle read the new page in place: the window answered nothing for the length of the read (ADR 2360 measured
1.28-1.34 s on the drive's heavy pages).

## Decision

`may_turn` names every command that can follow a destination to a page: `GoTo`, `Tick`, `Activate`, `Find`,
`History`. Each is handled with its read left to the window (`handle_unread`) and waits behind a read that is out,
as a turn does. Only `GoTo` is a turn whatever it meets (`turns_whatever_it_meets`); the others, like a tick, are a
turn only where they `turned` the page and are otherwise ended at once with `read_the_rest`, so a link to a web page
or a field's toggle reads nothing off the thread and behaves as `handle` did.

## Consequences

A scroll, zoom or resize that uncovers an unread page beside an interpreted one is still read in place:
`Viewer::read_out` hands out only the page the view stands at, which a scroll does not change. That half needs
`viewer-core` to hand out a page the view uncovers and is left with U04 open for it. A command that comes while a
link's read is out now waits behind it, in order, as one behind a key's turn does.
