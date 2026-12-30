# 11363 — A button the file gives no look is seen in the own window

Status: accepted, 2026-12-30. Session 3506. Code: `WidgetAppearances::Operated` in `crates/pdf-model/src/view.rs`, `operated_button` in `crates/pdf-model/src/appearance.rs`.

## The fault

A check box whose widget has no appearance and states neither a background nor a border is nothing on the page. Qt and GTK lay their own button over the field, so a person
sees it there. The own-drawn window has no buttons of a toolkit: a person had to know where to press.

## Decision

A host without controls says so (`Command::Delegate(WidgetAppearances::Operated)`), and the page on its screen then shows a square for a check box and a ring for a radio button,
with a tick or a dot where it is on. The box is as large as the smaller side of the widget allows and stands in its middle. Where the file states a background or a border, that
is what is seen while the button is off; where it names a mark in `/CA`, that mark is drawn.

§12.7.5.2.3 has the states of a check box defined by the widget's appearance dictionary and says nothing of a file without one, so the look is a choice: a grey that is seen on
white and on a tint.

**The screen's alone.** A page printed, exported, saved or compared by the oracle says what the file says, and a file without a box prints without one.

The message to the confined worker has a new value, so the protocol's version is another. The C interface does not offer it: a host there that wants the button draws its own.

## What stays

A button without any appearance has no name for being on, so pressing it changes nothing in any window. It is now seen that it is one.

## Not chosen

*Always drawing it.* The render would then show a mark no producer wrote, on paper too.
*Drawing it over the page in the window.* It would be a second place that knows where a widget is, turned pages and scales included.
