# 7221 — The confined window takes the media-files word and offers the restriction levels

Session 2877. Status: **accepted**, built in `crates/viewer-ui/src/bin/quorra-confined/arguments.rs` (`CARRIED`, `read`),
`crates/viewer-ui/src/bin/quorra-confined.rs` (`Host::launched_with`, `Host::departures`),
`crates/viewer-ui/src/bin/quorra-confined/permissions.rs` (`OFFERED`, `standing`, `permissions_rows`,
`permissions_choose`) and `quorra-confined/events.rs` (`Event::Opened`). Context: review 2316 findings R03 and R04;
ADRs 1145, 1190, 2040, 2076, 2171, 3042, 3201, 6693; `CLAUDE.md` principle 3, *A document's restrictions are the
reader's to set*.

## The media-files word

`quorra-confined`'s usage line names `--media-files=M` and the window holds the level (`Arguments::media_files`, read
by every clip's hand-off), but `CARRIED` listed six words without it, so the word was refused at launch as one the
window carries no setting for. It is carried now. Like the link, submission and launch levels it stays on this side:
the worker sends `Event::Media` and the broker decides it at its own level (ADR 3201), so nothing new crosses the
wire. The command line is read by `arguments::read`, a function of the words, so a test reads a launch as a launch
does; `Host::launched_with` is the one place a window takes its levels from it.

## The restriction levels at run time

ADR 1190's rule is that a host owes the control for an operation exactly when it can perform it, and this window
fills, commits, saves, selects and copies (ADR 3042). Its R card offered only the machine's acts. It now offers what
every other window offers, through the same place: `viewer_host::Restrictions`, built from the window's
`RestrictionPolicy`, the open document's `RestrictionOverride` and the act levels the window holds. The card draws
`Restrictions::rows`' two scopes whole (every operation, four levels each, and the document scope's way back), then
the machine heading and the acts this window performs (`OFFERED`): submission, launched document, media file, link,
file beside. §O.2.1's embedded document (refused at every level here) and scripts (pinned `off`, A193) are left off
rather than offered as levels the window would not obey.

A restriction chosen on the card is `Restrictions::chose`'s `Command::Restrict`, dispatched to the worker as any
command is (held behind a busy exchange, in order), because the worker computes the verdicts. The window's levels are
the ones a worker started again is told before its document. The document's departures go back to none when a
document opens, as the core's `Open` forgets them; a worker started again after a crash therefore opens the document
at the window's levels, and the card says so by its ticks. Carrying the departures across a resume is not built.
