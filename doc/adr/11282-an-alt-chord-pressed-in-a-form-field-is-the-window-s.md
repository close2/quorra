# 11282 — An Alt chord pressed in a form field is the window's

Status: accepted, 2026-12-29. Code: `crates/viewer-qt/cpp/window.cpp`. Follows ADR 11166.

## The question

Alt+Q opens *Find a Command*. In the Qt window it typed a *q* where a form field had the keyboard, because a Qt line edit takes a letter with Alt for text. Whose are those keys?

## Decision

**A letter pressed with Alt and nothing else is the window's, wherever the keyboard is**, as the chords of Ctrl are already: a field's editor and the editor of a note do not see it. AltGr is another modifier.
Windows and X report it as itself or together with Ctrl, and what it types, *@* or *ł*, is typed.

A chord that means nothing to the window does nothing. That is what the page does with it.

## Not chosen

*Only the chords in the window's table*: the letter of a chord a person had mistyped would then stand in their form.
