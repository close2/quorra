# 10734 — A press waits for its page, and the window does not

Status: accepted. Session 3452. Builds on ADRs 2344, 10181, 10192, 10262, 10348, 10349, 10372 and 10459. Supersedes the one
sentence of ADR 10192's decision by which the window takes the reads in here and now, and what ADR 10262 says of
a click or a key being asked about at once.

Code: `crates/viewer-host/src/in_order.rs` (`Press`, `keep`, `learn`, `give_up`, `KEPT_FOR`), `native_window.rs`
(`keep_a_press`, `decide_the_press`, `give_up_the_presses`, `next_command`), `annotating/in_a_window.rs`;
`crates/viewer-ui/src/bin/quorra/typing/in_order.rs`, which is the same for `quorra`.

## Context

A key on a check box, a click on a control and a letter typed into a field are each made into a command out of what
the viewer answers, and while a page's read is out with something behind it the viewer answers as it stood before.
ADR 10192 therefore had the window finish the reads first, standing still for as long as they took. A page that
takes ten seconds held the window for ten seconds, with no picture, no scroll and no way to turn back; a page that
never ends held it for ever (3360-N01). And a key the viewer had not answered about (`Decided::NotYet`) was dropped
with a sentence, although the answer was on its way (3386-C02).

## Decision

**The press is kept, not the window.** A press that cannot be decided yet is kept as what was done — the key, the
point — in its turn among the commands that wait, beside what it was meant for. It is decided when its turn comes,
where that is still there.

**It is given up after a second, and said.** No clause states a time. A second is longer than nearly every page
takes, and short enough that a person still knows which press the sentence is about. The sentence names the page
that is still being read. The presses after the one given up go with it, because they were made by somebody who took
it for done.

**Never both.** A press leaves the queue in one of two places: its turn, or `give_up`. What `give_up` took is
nowhere any more, so a page that arrives a moment later finds nothing to do.

**What a second press is meant for is learnt after the first.** Tab, then Space: which control the Space is for is
known only once the Tab is done, so it is taken down then (`learn`) and not from the answer before it.

**A letter behind a kept press.** The press may have been the Tab or the click that gives a field the keyboard, and
the letter then text. `quorra` receives its keys with their text, so it keeps the letter too, and the word is in the
field once the page is there. The three windows whose toolkit holds the text cannot give a letter back to a control,
so there it is said and not used. It is never taken for a command: `s` saves.

**A click on a control the toolkit drew** has already come to its command (the box's new value), which waits as
other edits do; it carries the time it was made and is given up like a press, and the control is written again.

**A print job drops what is kept.** It may stand for minutes, and a press is not done so long after it was made.

**A close asks about a kept press** that may come to an edit, as about an edit that waits: asked for nothing is
better than lost.

## Consequences

- A panel's own click in `quorra` on a layer's switch turns what the waiting click leaves, as nothing is redrawn yet.
- A C caller is answered `QUORRA_ACT_NOTHING` for a key that is kept. Where it then comes to an act that only the
  caller can carry out, the window says that the key has to be pressed again.
- `NativeWindow::decide_the_press` has no default: a window that keeps a press and cannot decide it does not compile.
- The confined windows are unchanged. Their worker answers beside its reads (ADR 10620).

## Not chosen

- *Waiting in the window for a short time first.* It holds the window for that time at every press beside a slow page.
- *Keeping a press for as long as the page takes.* A check box that turns itself half a minute after the click, when
  the person has gone on to something else, is worse than one that says it was not turned.
