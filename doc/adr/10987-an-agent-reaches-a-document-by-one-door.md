# 10987 — An agent reaches a document by one door, whoever runs it

Status: proposed, with `doc/questions/Q2948` for the owner's word on the plan. Session 3461; rewritten 2026-12-28 at the owner's word that agents shall be able to connect. Keys in square brackets are rows of `doc/products/selling-features-sources.md`.

## Context

**In the products.** A pane beside the page: a summary on opening, questions, answers with small numbers that go to the passage, translation,
proposals [A-ai, W-ai, N-ai, C-gemini]. The text goes to the maker's servers; Nitro uploads the document [N-ai]; Acrobat has it on by default, with a
limit by month [A-aioff, A-ailimits]. PDF-XChange wants the person's own key and can ask before sending much [X-ai]. It goes wrong when an answer is
made up, and when the bar comes between a person and copying a line; that is why some leave [R-slow, R-why].

**In special tools.** SumatraPDF starts an assistant the person already has, only when asked [S-ai], and lets one ask it for documents in named
folders, for reading only if told so [S-mcp].

**In ours.** No network service exists, and none was wanted: `doc/todo/63` begins with the owner's *ignore the rest-api*. What stands instead is
`quorra-retrieve`, which answers with pages and sections as JSON from a confined worker and changes nothing (`tools/pdf-retrieve/src/main.rs:1`). The
windows change a document by one set of commands into one log (`crates/viewer-core/src/command.rs:1329`, `crates/viewer-core/src/open.rs:424`).

## Decision

**One set of questions and commands for every agent.** Three may stand behind it, and none has a right the others lack: an agent the person runs outside,
one our window starts, and our own loop (ADR 11101).

1. **On the command line**: `quorra-retrieve` gets a mode that speaks the model context protocol over standard input and output, **reading only**, in
   folders the person named when starting it. No port is opened.
2. **At an open document**: **Let an agent at this document…**, off when delivered, at one of the four levels. The dialogue names the program, says that it
   may send the text wherever it likes and that we cannot see where, and gives leave for this document until its window closes. While it holds, the bar shows
   it and what was read last, with a press to end it. A small program the agent starts joins it to the window.
3. **Reading first**: text, sections, places, fields, comments, finds, a page as a picture. Every answer names the state of the document it was read
   from and the page of each passage, so that what an agent says can lead to its place. An answer without a place is shown as having none.
4. **Then suggesting** (ADR 11100). An agent never changes a document by itself.
5. **The limits are in our program**, not in the agent's good will: a document's own text can hold orders for an agent. The door gives text as data, its
   commands are a closed list, and none of them names a path, an address or another document.
6. **What stays the person's**, for no agent at any level: saving over the file, redaction, signing, sending, opening another file, passwords, and the levels of
   a document's restrictions. The restrictions hold for an agent as they hold for the person.
7. The commands have a version, and what an agent asked and got is a list one can read.

**Beneath the window.** The words of `Query` and `Command` in `viewer-core`, chosen one by one rather than passed through whole, answered by the
confined worker.

**Scope.** None of `CLAUDE.md` needs to change: the levels are those of its section on restrictions, though here they guard the reader and not a
document.

**Size.** Point 1 two rounds, points 2 and 3 three.

**Left to the owner.** Nothing beyond the plan's own go.

## Not chosen

- A web service on this machine: every page in a browser and every program could knock at it, and it would need a key of its own.
- One door for outside agents and a wider one for our own panel: the narrower would rot, and the wider would be the way in for orders in a document.
- A summary by itself on opening.
