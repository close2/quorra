# 11272 — The line above the page crosses the C interface, and WinUI shows it in its InfoBar's look

Status: accepted, 2026-12-29. Session 3490. Brings ADRs [11213](11213-one-line-above-the-page-says-what-there-is-to-say.md) and 11214 to a caller of `quorra_window`.
Code: `viewer_ffi::window::message_line`, `abi::message_calls`, `hosts/windows/Quorra.App/MessageLine.cs`, `Notices.cs`. Tests: `message_line_tests`, `tools/check-winui-window.ps1`.

## Context

What the line says, in which order, for how long and where it stands without moving the page is decided in `viewer_host::message_line`. A window behind the C interface had none of it: its
sentences went to the status line.

## Decision

1. **A caller has a line by saying how tall it is** (`quorra_window_message_measured`), before its first resize. One that never says it is as it was: a row of nought and every sentence in a
   record. So no caller loses a sentence by not knowing of the line.
2. **The line is asked for after every call** (`quorra_window_messages`: whether it is another one, how many, the row), as the tools are, and is no new kind of owed record. A caller that asks too often is told that nothing moved.
3. **A line has a number, and what is done names it.** A press that arrives when another line has come forward does nothing to that one.
4. **The library says the row, the caller makes its page's area shorter by it** and tells the new size as any other. The row is asked for before a picture is shown, so page one stands under it from the beginning. A size that differs from the
   last by more than the row is another room, as when a panel opens beside the page: it moves the page, so an empty row goes with it.
5. **The list of *Notices* is a handle of its own**, read as it stood; the time is a number, since how a time of day is written is the system's.
6. **In WinUI the line is a row of our own in the colours of `InfoBar`**, from its own theme resources, so that dark and high contrast follow. `InfoBar` itself has one place for a button beside its words, and a line
   may have two and lead to others. The height told is what the text size makes of one line of words, or more where the words were broken.
7. **It is read out by a notification of UI Automation**, once for each line, and the keyboard stays where it was. F6 goes to it after the page.

## Not chosen

*`InfoBar` with a panel of buttons as its content.* The content stands beneath the words, which makes every line two rows high.

*The library measuring the line.* It would need the caller's font.

## What it costs

Nineteen functions with those of ADRs [11274](11274-an-empty-list-says-why-across-the-c-interface.md) and [11275](11275-the-windows-window-keeps-its-settings-in-the-same-file.md).
