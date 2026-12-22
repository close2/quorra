# 9567 — A confined window's file changes when the worker says it opened, and an answer is read whole before anything is sent

Session 3180. Status: **accepted**, built in `crates/viewer-host/src/open_file.rs` (`OpenFile`),
`crates/viewer-gtk/src/confined.rs` and `confined/`, and `crates/viewer-ui/src/bin/quorra-confined/`. Answers review
3174's H01, H02, H03 and review 3170's C16. Amends ADR 5190 (whose `replacing` this retires) and ADR 8415 (whose
handed-over bytes are one of the four things held here).

## Context

In a confined window the document is in another process, so what the window knows of it is the file it handed over: its
path, its bytes where it came out of another document, the bytes the worker was given, and its password. These were
five fields, each set where somebody had needed it. A link's file changed the path when it had been *read*, the bytes a
save is checked against never, and the password's retry sent the tab's own file. So a password typed for a linked file
opened the wrong one, every save after a link was refused, a linked file that did not open left its name on the tab,
and one that failed to open ended the tab whose document was still open.

## Decision

**The four are one value and change together, when the worker says `Event::Opened` and never before.** A file that is
supplied is an *offer*. The command that carries it takes the offer; the events that answer that command decide it:
opened, it is the tab's file; asking for a password, it is kept for the retry, which sends that file under the typed
password; anything else, it is spent and the tab is on the file it was on. A decline of the prompt is answered with
`Command::Supply` and no bytes, which is what ends the hold in the viewer (ADR 1345).

**`Event::OpenFailed` ends the reading only where no document is open in the worker.** Otherwise it is a sentence.

**An answer is read whole before anything it causes is sent.** An event names the window's document and not a file, so
which file it is about is known by order alone. An event early in an answer could supply another file, and the events
after it were then read as that file's. Both windows hold what events cause until the last one is read, and a command
that carries a file goes out in a batch of its own.

## Rejected

- *The file's name on every event*: the viewer keeps paths out of itself (`doc/ui-boundary.md`, rule 2), and a worker is
  not believed about which file it has.
- *Setting the missing field at each site*: four of the findings are one site each that somebody missed.

## Consequences

- A restart of the worker opens the file the window shows, under the password that opened it, in both windows.
- An embedded document that a link replaced no longer lends its bytes to the file that replaced it.
