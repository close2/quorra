# 10970 — Preflight is the archive check, shown on the page

Status: proposed, with `doc/questions/Q2948`: outside the smaller plan `A2948` took, so it waits for the look after stage 2. Session 3461. Clauses: ISO 19005-1, ISO 19005-2, ISO 19005-4; ISO 15930. Keys in square brackets are rows of
`doc/products/selling-features-sources.md`.

## Context

**In the products.** Preflight: a tree of profiles, analyse, or analyse and fix; the finds in a tree, each leading to its place; a report as text, XML
or a PDF with the places on layers; small programs on the desktop onto which one drops files [A-preflight]. It is used by printers and archives, and
is hard for all others.

**In special tools.** veraPDF checks archives by published rules and is the common reference [Z-vera].

**In ours.** All of PDF/A's checks, each with its clause (`crates/pdf-archive/src/lib.rs:120`), asked by a program
(`tools/pdf-retrieve/src/main.rs:111`). The window converts (`menu.rs:193`) and shows no check. For printing: page boundaries and separations are
shown (`menu.rs:267`).

## Decision

In part.

1. **Document > Check…** with **For an archive (PDF/A)** and **For everybody (accessibility, ADR 10971)**. The result is a list in the panel, by kind,
   with the number of places; a click shows the place on the page.
2. A line says in plain words what is wrong, and its clause below.
3. **Convert…** beside it, which exists.
4. **Save the report** as text or JSON.
5. For printing, later: a look rather than a profile, pictures under a chosen resolution, fonts not embedded, colours that are not of the press, too
   much ink. No PDF/X verdict.

**Beneath the window.** The checks need a page and a box where they have only an object today. They run in the worker.

**Scope.** None of `CLAUDE.md` needs to change.

**Size.** Check window three; printing's look three more.

**Left to the owner.** Whether PDF/X is ever wanted; ISO 15930 is not held.

**In charge.** This ADR for *Check…* in the window; ADR 11055 for the command, ADR 10971 for accessibility.

## Not chosen

- Fixups one can compose oneself: a press department's tool, and the converter's profiles serve the archive.
- A verdict in green and red without the reason.
