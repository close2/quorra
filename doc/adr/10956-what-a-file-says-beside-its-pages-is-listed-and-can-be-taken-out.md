# 10956 — What a file says beside its pages is listed and can be taken out

Status: proposed, with `doc/questions/Q2948`: outside the smaller plan `A2948` took, so it waits for the look after stage 2. Session 3461. Clauses: ISO 32000-2 §14.3, §7.5.6, §12.5, §7.11.4. Keys in square brackets are rows of
`doc/products/selling-features-sources.md`.

## Context

**In the products.** Remove hidden information: a panel lists the kinds found with a tick each, metadata, attached files, comments, hidden layers,
scripts, text nobody can see, deleted content; remove all, or choose [A-sanitize, X-redact, N-meta]. It cannot be undone after the save. It goes wrong
when removing all takes form fields and links the person wanted.

**In ours.** Each kind is read somewhere already; the Document tab shows some (`crates/viewer-host/src/panel.rs:2162`). No operation removes them, and
the writer that makes a new file exists (`crates/pdf-transform/src/optimize.rs`).

## Decision

Yes; everyone who sends a contract needs it once.

1. **Document > What else is in this file…** opens a list to **read**: author and program, dates, earlier states of the file and what was in them,
   comments, attached files, layers that are off, invisible text, scripts, places a picture was cut to with the rest still there.
2. Each line opens the thing itself. A person learns something even without removing.
3. Ticks, then **Save a copy without these…**. Nothing is ticked beforehand but what no reader can see or use.
4. The copy is read back and the list shown again, empty where it should be.
5. On a signed file the list says that the copy will carry no valid signature.

**Beneath the window.** A new verb of `pdf-transform` beside optimize, writing a whole file, because §7.5.6's update would keep what it hides.
Metadata is §14.3, attached files §7.11.4.

**Scope.** None of `CLAUDE.md` needs to change: it removes and composes nothing.

**Size.** Three rounds.

**In charge.** This ADR for seeing and removing what a file says beside its pages. The ticks of the clean copy (ADR 10842, point 3) are a short way to
it.

## Not chosen

- One button that removes everything unseen: what it took is found out too late.
- Removing by itself on every save.
