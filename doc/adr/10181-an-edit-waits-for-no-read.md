# 10181 — An edit waits for no read, and a page changed while it is read is shown as it was read

Status: accepted. Sessions 3321 and 3324. Review 3320's C01, C02, C03 and C06, review 3312's C04, and review 3323's
C05 and C06. Amends ADRs 2344, 10054, 10139 and 10155. What a key and a click wait for is ADR 10192.

Code: `crates/viewer-core/src/open.rs` (`OnScreen::behind`), `open/interpretation.rs`,
`viewer/anticipation.rs`, `viewer/layout.rs`, `crates/viewer-host/src/loading.rs` (`waits`, `holds_an_edit`,
`holds_an_edit_up`), `native_window.rs`, `native_window/closing.rs`,
`crates/viewer-ui/src/bin/quorra/dispatch.rs`, `app.rs`, `typing/keys.rs`, `typing/choices.rs`.

## Context

A page is read on a thread of its own while the window goes on (ADRs 2344, 10139), so the document can change
while the page is read. Three answers were on the table for the page that then comes in.

- *Drop it and read it again.* Somebody who types steadily changes the document in every read, and the page
  is never seen.
- *Hold the change back until the read is in.* `quorra` keeps no text of its own: it makes each key into an
  edit out of the value the viewer answers with. An edit held back leaves that value as it was, and the next
  key is made out of it: of all the keys pressed during the read the last is kept. The viewer raises no
  `Event::Dirty` for an edit it was not given, so a close asks nothing. And whatever is held back holds up
  every scroll after it.
- *Show it as it was read, and read it once more.*

## Decision

**A page whose document changed while it was read goes up as it was read, and is read once more.** It is
`behind`: it carries the ink it was read under, its frames are asked for under that ink, and the next read
handed out is of it, after any page that has no reading at all. Until that read is in, the document changing
again takes nothing from it. What it shows is a state the document had, whole, and the one a person would
have seen had the read ended before the change. The same holds for a page whose marks depend on the
magnification, where the view was zoomed meanwhile: it is drawn at the size it now has, with the marks it was
read with, at every step of the zoom.

**Not where the zoom would make that a page the document never had.** Two things a page was read with can be
wrong at another size and not merely older: a layer the magnification switches (§8.11.4.5), and a mark §12.5.3's
`NoZoom` keeps at one size on the screen. A tiling's spacing (§8.7.3.1) is only adjusted by the magnification, and
stays. Where a layer was switched since the read was handed out, or a page with a `NoZoom` mark that cannot be
placed again from its own content half has another magnification, what was read is let go, the last picture of
the page stands (ADR 10155), and the page is read again.

**So nothing has to wait for a read to be of use.** An edit is carried out at once, a zoom and a pointer
move too, and no read is made for nothing.

**An edit passes a turn that waits.** A second turn still waits for the first one's read, and what follows it
waits behind it. Work on the document that says itself what it is about (an edit, an undo, a commit, the answer
to a script's question, a save, and what a window sends just before one) does the same before a page is turned
as after it, so it goes ahead where everything that waits only moves the view, looks for something or answers a
frame. Behind anything that may change the document itself, a link followed or a click, it keeps its place.

**Where an edit does wait, two things keep it whole.** `quorra` has what waits carried out before it makes a key
or a choice into an edit, taking the reads in where it stands. And a window asks before a close where an edit is
among what waits, as it asks where the document is dirty.

**What is not said of a page that is behind.** It is not kept when it leaves the screen, no page is read ahead
beside it, its text is not what a search reads, `Query::Readback` has no entry for it, and a window that retains
small pictures by the ink takes no word of the ink from it. **No question about its text reads it.** A first
read leaves §14.7's structure for the first question that needs it (ADR 3285), and that is a second read of the
page, made where the window is answered. For a page behind it would stand the window still for the length of a slow
read, at every landing while assistive technology listens, and answer for another state than the one shown. So the
page answers as one not read yet, and the accessibility tree is published again, with its text, when the page is
read as it stands.

## The sequences walked

Each for `quorra`, for the two toolkits' windows and for the C interface's, whose rule for what waits is the one
function; the toolkits' entries and the C interface's callers hand over a field's whole text.

- *Five keys during a read*, the first, the third or any: five edits, each made out of the one before. The page
  in front, if it is read already, is read again in place at each, as without any read out. The page that comes
  in is behind and goes out again; it stands as it is once a read passes without a key.
- *A key, an undo, a key*: three acts in the order given, whatever is out or waits.
- *A page turn between two keys*: with no read out the turn takes the focus and the second key is the page's. With
  one out the turn waits, the field is still in front of the person, and the second key goes into it at once; the
  turn then commits the field as any turn does.
- *A script's answer between two keys*: carried out in its place, since all three pass alike.
- *A click, a link or a switched layer between two keys, all behind a turn*: `quorra` takes the reads in at the
  click, and the window stands still for as long as they last (ADR 10192). The other windows queue whole texts.
- *A close with a read out*: the edits were carried out and the document is dirty, or one waits and the queue says
  so. Either way the window asks. A yes closes, and the read lands in no document.
- *An edit of the page being read itself*: it cannot be typed into before it is seen; an edit that names its field
  is made, and shows with the second read.
- *A zoom, a scroll, a pointer move*: none waits unless a turn does.

## What it costs

- **Two pages on the screen can be of two states** for the length of a read: the one read is a change older than
  the ones beside it. Nothing says so on the screen.
- A page that is slow to read is read again for as long as somebody types beside it, one read at a time. It was
  so before, for nothing.
- The first step of a zoom over a page it marks still shows the last picture until one read is in (ADR 10155).
- A page that is behind and tagged has no text to select, copy or hear until it is read as it stands.
- `quorra` standing still where a key or a click is made out of what waits (ADR 10192).

## What was not chosen

**`quorra` keeping the value it sent until the viewer has it.** It would mend the keys and leave the close, the
undo and the scroll, and a field may take less than it was sent (ADR 0197), which only the viewer knows.

## What shows it

`crates/viewer-host/tests/moving_beside_a_read.rs`: `keys_typed_while_pages_are_read_are_all_in_the_field`,
`a_page_is_shown_though_the_ink_changes_during_every_read`,
`a_change_of_ink_while_a_page_is_read_shows_it_as_read_and_reads_it_again`,
`a_long_zoom_over_a_page_it_marks_shows_new_pictures`,
`a_pointer_moved_beside_a_read_does_not_hold_a_scroll`,
`an_edit_behind_a_link_waits_and_is_known_to`, `an_answer_to_a_script_waits_for_no_read`,
`a_page_that_leaves_as_an_older_ink_had_it_is_not_kept`,
`an_assistive_technology_asks_nothing_of_a_page_that_is_behind`,
`a_page_read_with_a_layer_a_zoom_has_switched_since_is_not_shown` and
`a_page_behind_with_a_no_zoom_mark_is_not_shown_at_another_size`.
`crates/viewer-ui/src/bin/quorra/window/headless/typed_during_a_read.rs` holds `quorra`'s keys and its close, and
`crates/viewer-ffi/src/window/closing_tests.rs`'s `an_edit_that_waits_for_a_read_is_asked_about` the native
windows' close.
