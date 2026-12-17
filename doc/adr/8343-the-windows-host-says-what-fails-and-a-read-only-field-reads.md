# 8343 — The Windows host reads each record alone, says what fails, and keeps a read-only field readable

Session 3017. Status: **accepted**, built in `hosts/windows/Quorra.App/` (`QuorraWindow.TakeOwed`/`ReadOwed`,
`MainWindow.Settle`/`Guard`, `App`, `Controls.HoldsItsValue`/`Toggled` and each control's handler). Answers review
2396's I02, I03 and I04. No C# builds on this machine: CI's `build (Windows)` job is its only build and test.

## Context

A throw reading or acting on one owed record dropped the rest of its batch, and with them a question's single slot
could wait for ever (I02). `Guard` caught only `QuorraException` and the application had no `UnhandledException`
handler, so a COMException, an overflow or a wrong-architecture DLL ended the process without a word (I03). Read-only
fields were `IsEnabled = false`: dimmed, out of keyboard focus, and so out of a screen reader's reach (I04), which is
2393-H10 on Windows; ADR 8273 read §12.7.4.1 Table 227 bit 1 whole for GTK.

## Decision

Each record is read under its own catch; one the library refuses becomes a `QUORRA_OWED_SAID` record naming it, and
the rest of the batch is read. Each record is acted on under its own `Guard`. `Guard` also catches any other
exception and says it with its type; `App` handles `UnhandledException` the same way, on the status line and the
console, and marks it handled. A read-only control takes no pointer (`IsHitTestVisible = false`, bit 1's second
sentence) and keeps its look and focus; a text box is `IsReadOnly`; an editable combo's box is not editable and its
list is not offered; a toggle's click and a list's or combo's selection are put back with nothing sent; a password
box takes back what is typed. Bit 2 reaches UI Automation through `AutomationProperties.SetIsRequiredForForm`.

## Consequences

A record replaced by a sentence is still not acted on: the slot it would have filled is said rather than silently
lost. Catching every exception in `Guard` keeps the window up after failures WinUI might have ended it for; each is
said, which is what I03 asks.
