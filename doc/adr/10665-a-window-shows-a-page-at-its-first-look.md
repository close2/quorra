# 10665 — A window shows a page at its first look and then the page

Status: accepted. Round 3427. The owner's `doc/questions/A2842`. Builds on ADRs 10181 and 10664.

Code: `crates/viewer-core/src/viewer/anticipation.rs` (`takes_a_first_look`, `shows_a_first_look`), `crates/viewer-core/src/event.rs`
(`RenderRequest::first_look`), `crates/viewer-host/src/loading.rs` (`viewer`), `crates/viewer-host/src/native_window.rs`,
`crates/viewer-ui/src/bin/quorra/dispatch.rs`, `crates/viewer-device/src/stale.rs`.

## Context

ADR 10664 makes a page with coarse pictures. A window has to show it, read the page itself after it, and mistake neither for the other.

## Decision

**A page at its first look is a page behind its read.** The viewer already shows a page as it was read while its next read is on a thread of
the host's, for an edit made meanwhile (ADR 10181). A first look is one more reason to stand there. The read of the page itself is handed out by
the one mechanism, and no command reads such a page in place.

**A host says that it takes first looks.** It is off in a new viewer, because a host that never hands the next read out would keep the
coarse page. `viewer_host::loading::viewer` makes the viewer of a window that does, and `quorra`, the GTK and Qt windows and the C interface's
window are made by it. A launch leaves page one at its first look with no command to follow, so a window hands the page's own read out as it
takes the launch in, and `quorra` as its loop first rests.

**Only a page nobody has seen gets one**, and only from the read a window hands out. `anticipate`, a page read ahead and a page read in place
are read whole. A page whose sharp picture has been on the screen is never made coarse.

**The request says which of the two it is.** Both are asked for under one ink, and a host took one ink to mean one picture. Without
`first_look` on the request a window kept the coarse frame as its stand-in for the page, and a lane kept its price and its refusal. The three stores
keep nothing of a first look.

**What the page has to say is said once, of the page itself.** The coarse read's sentences are dropped.

## The cases walked

| case | what happens |
|---|---|
| turned away while the page is read | the read is taken in and the page kept, whole; a coarse page is never kept |
| a zoom | scales what stands there and reads nothing in place; the page arrives at the new size |
| an edit | the page is behind for two reasons; the next read answers both |
| a print, a save, an export | read the page themselves, whole |
| a search, a selection, a screen reader | the text and the structure are the same in both; nothing waits |
| the change itself | the picture's own pixels; every other mark is the same command |
| both backends | draw a list and know nothing of this |

## Left

The confined window of GTK, the confined worker's protocol and the bare session of the C interface show the page once, whole. The worker reads the
page and answers in one message, so a first look there is a second answer to one request, which is a change of that protocol.
