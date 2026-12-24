# 10054 — A close over unsaved work asks once

Status: accepted. Session 3289. Review 3174's H13.
Code: `crates/viewer-host/src/unsaved.rs` (`question`), `native_window/closing.rs`, `crates/viewer-ui/src/bin/quorra/app.rs`.

## Context

A document with changes in no file closed without a word in every window that holds its own viewer: by Control and W, by the tab's button, by
the window's own close, and through the C interface.

## Decision

- **One question for the whole close**, over every open tab. It names up to eight documents and counts the rest. A tab behind the front one
  carries no mark on the screen, so its name is the only sign of it.
- **Two answers, as every question here has.** Go ahead closes and writes nothing. The other leaves everything open, where Control and S
  writes the file. So a person can always close. "Save and close" is not offered: a save can itself ask for a name, be refused or
  fail, and a close waiting behind it would be a second thing to answer.
- **It is asked in one place that a host supplies**, `NativeWindow::may_close`, answered by the host's own dialogue. `quorra`, which is no
  `NativeWindow`, takes the same words and its own card. A C host gets the question as something owed, and asks through
  `quorra_window_closing` before it lets the window go. The Windows application does so from its `Closing` event.
- **A close asked for again while the question stands is told so.** It does not close: a second press of Control and W by a person who has not
  seen the question must not lose the work.
- A full-screen presentation ends first, because Table 29's full screen shows no other window.

The confined windows keep ADR 9568's sentence after the fact. Their unsaved work lives in the worker, and what they may promise about it is
that ADR's open question.

## What shows it

`viewer-ffi/src/window/closing_tests.rs`, `viewer-qt/src/host/tests/closing.rs`, `viewer-gtk`'s
`the_close_button_asks_about_unsaved_work`, `viewer-ui`'s `window/headless/closing.rs`. The Windows application's half is compiled and was
not run: no Windows desktop is reachable from here.
