# 10658 — The second press of a double click is the first one's

Status: accepted. Session 3425. Finding 3405-N02. Extends ADR 10370.

Code: `crates/viewer-host/src/card_keys.rs` (`Presses`), `crates/viewer-gtk/src/host/pressed_at.rs`, `crates/viewer-qt/cpp/window.cpp`
(`PressedAt`, `PressesOnTheWindow`).

## Context

ADR 10370 lets a dialogue take only what was pressed at it after it was drawn. A person who clicks a button twice answers the first question
with the first press. The next question goes up under the pointer and is drawn within the time of a double click, so the second press was one
made at it, and answered what nobody had read. A document decides what its second question is and where its buttons stand.

## Decision

**Presses that follow each other within the toolkit's own double-click time are one run, and a run belongs to the window it began in.** A
dialogue takes no press of a run that began in another dialogue, or in the window under it. A run that began before the dialogue was drawn is
not its own either. The page takes every press as before: nothing is asked there.

The time is the person's setting (`gtk-double-click-time`, `QApplication::doubleClickInterval`), so whoever needs a slow double click has the
guard for as long. It is no delay after a dialogue goes up, which ADR 10370 turned down: a first press at a new dialogue counts at once.

The cards of `quorra` and `quorra-confined` are answered by keys alone, and a key's repeat was the press it repeats already.

## What it costs

- Who clicks through several questions faster than their own double click has to click again.
- Qt has the rule in C++, beside the filter that hears its presses, and not from `Presses`. The window's checks hold it.
- A press that goes to another program and comes back within the time is not known to either toolkit's filter.
