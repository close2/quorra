# 10658 — The second press of a double click is the first one's

Status: accepted. Sessions 3425 and 3443. Findings 3405-N02, 3442-C08 and C09. Extends ADR 10370.

Code: `crates/viewer-host/src/card_keys.rs` (`Presses`), `crates/viewer-gtk/src/host/pressed_at.rs`, `crates/viewer-qt/cpp/window.cpp`
(`PressedAt`, `PressesOnTheWindow`).

## Context

ADR 10370 lets a dialogue take only what was pressed at it after it was drawn. A person who clicks a button twice answers the first question
with the first press. The next question goes up under the pointer and is drawn within the time of a double click, so the second press was one
made at it, and answered what nobody had read. A document decides what its second question is and where its buttons stand.

## Decision

**Presses that follow each other within the toolkit's own double-click time are one run, and a run belongs to the window it began in.** A
dialogue takes no press of a run that began in another dialogue, or in the window under it. A run that began before the dialogue was drawn is
not its own either. The page takes every press as before: nothing is asked there. A list that a box of the dialogue opens is a window of its
own to Qt; a press in it is the dialogue's.

**A press that is not taken does not lengthen the run, and is heard**: the toolkit's bell sounds. Whoever sees nothing happen presses again.
Were each such press counted, a person with a slow double click would put off their own answer for as long as they try.

The time is the person's setting (`gtk-double-click-time`, `QApplication::doubleClickInterval`), so whoever needs a slow double click has the
guard for as long. It is no delay after a dialogue goes up, which ADR 10370 turned down: a first press at a new dialogue counts at once.

The cards of `quorra` and `quorra-confined` are answered by keys alone, and a key's repeat was the press it repeats already.

## What it costs

- Who clicks through several questions faster than their own double click has to click again.
- The third press of a triple click answers the dialogue where it comes later than one double click after the first. Counting it to the run
  is what made a patient person wait without end, and three presses that slow are made one by one.
- Qt has the rule in C++, beside the filter that hears its presses, and not from `Presses`. The window's checks hold it.
- A press that goes to another program and comes back within the time is not known to either toolkit's filter.
