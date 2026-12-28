# 10987 — No assistant is built in, and one may be let in for a document

Status: proposed, with `doc/questions/Q2948` for the owner's word on the plan. Session 3461. Keys in square brackets are rows of `doc/products/selling-features-sources.md`.

## Context

**In the products.** A pane beside the page: a summary on opening, questions, answers with small numbers that go to the passage, translation,
proposals [A-ai, W-ai, N-ai, C-gemini]. The text goes to the maker's servers; Nitro uploads the document [N-ai]; Acrobat has it on by default, with a
limit by month [A-aioff, A-ailimits]. PDF-XChange wants the person's own key and can ask before sending much [X-ai]. It goes wrong when an answer is
made up, and when the bar comes between a person and copying a line; that is why some leave [R-slow, R-why].

**In special tools.** SumatraPDF starts an assistant the person already has, only when asked [S-ai], and lets one ask it for documents in named
folders, for reading only if told so [S-mcp].

**In ours.** None. A program for questions exists and answers with pages and sections (`tools/pdf-retrieve/src/main.rs:1`).

## Decision

**None built in, and no account, key or pane of ours.** But a door, off by default:

1. `quorra-retrieve` gets a mode in which an assistant on this machine can ask it for text, sections and places, **reading only**, in folders the
   person named when starting it. Nothing in the window starts it.
2. Later, for an open document, **Let an assistant read this document…** at one of the four levels, off when delivered. The dialogue names the
   program, says that this program may send the text wherever it likes and that we cannot see where, and gives leave for this document until its
   window closes. While it holds, the bar shows it and what was read last, with a press to end it.
3. Places come back as links, so that an answer leads to its passage on the page. An answer without a place is shown as having none.
4. The document's own text can hold orders for an assistant. The door gives data and carries out nothing, so an order can change no document.

**Beneath the window.** The model context protocol over standard input and output for the first, answered by a confined worker.

**Scope.** None of `CLAUDE.md` needs to change: the levels are those of its section on restrictions, though here they guard the reader and not a
document.

**Size.** First part two rounds, second three.

**Left to the owner.** Whether the second part is wanted. Whether translation is worth a door of its own. Proposed: no, the selection can be copied.

## Not chosen

- A model of our own on the machine: gigabytes, and answers we would answer for.
- A key in the settings as PDF-XChange has it: we would be the ones who send.
- A summary by itself on opening.
