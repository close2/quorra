# 11052 — A folder is worked through by the system's own timer

Status: proposed, with `doc/questions/Q2948`: outside the smaller plan `A2948` took, so it waits for the look after stage 2. Session 3462.
Keys in square brackets are rows of `doc/products/tools-sources.md`.

## Context

**Elsewhere.** Stirling looks into its folders once a minute, takes files that have not changed for five seconds, moves failures into an error folder,
and **deletes the input after success** [st-scan]; its newer window has Ready, Processing and Failed, with *Retry* and *Restore originals* [st-folders].
PDF Tools' service has a watched folder set up in a program of its own [pdftools-conv]; pdfaPilot has hot folders in its server edition [pilot-toc];
Acrobat puts small programs on the desktop onto which one drops files, with a folder for success and one for errors [a-droplet].

**How it goes wrong.** A file is taken while it is still being copied. A later file of the same name replaces an earlier result [st-scan]. The program
that watches is not running after a restart, and nobody notices.

**Better in a specialised tool.** OCRmyPDF's folder program, which looks at files already there when told to, refuses a result inside its input, and
keeps code out of the data folder [ocr-watch].

**Ours.** Nothing.

## Decision

**We do not watch.** ADR 10969 says so, and what the others do shows why: a program that must run always is a service, with its start, its log and its
rights, and each system has one that works.

1. ADR 11051's `--skip-done` makes a command that can be run every minute and does nothing when there is nothing to do.
2. `--settled 10s` leaves out files changed within that time, so that a half-copied one waits for the next turn.
3. `--failed-to DIR` moves a refused file and its report there. The only move there is, and only when asked for. Nothing is deleted.
4. **Window**: *Copy as a command* (ADR 11050) has beside it *Every hour, on this folder…*, which writes the system's own timer entry **into a text the
   person reads**, with a sentence where it goes. It installs nothing.

**Systems.** A systemd user timer on Linux, a launch agent on macOS, the Task Scheduler on Windows. Three texts, one command.

**Beneath.** `crates/quorra-transform` only.

**Scope.** None of `CLAUDE.md` needs to change. For `archive` the question of ADR 11051 decides.

**Size.** 1 round after 11051.

**Left to the owner.** Nothing.

## Not chosen

- *A service of ours*, as Stirling and PDF Tools have: offices that want one have a server product and its administrator.
- *Being told by the system when a file arrives*: network folders do not tell, and a minute is soon enough.
