# 10965 — Pictures become a document, and other formats do not

Status: proposed, with `doc/questions/Q2948`: outside the smaller plan `A2948` took, so it waits for the look after stage 2. Session 3461. Clauses: ISO 32000-2 §8.9.5, §7.7.3. Keys in square brackets are rows of `doc/products/selling-features-sources.md`.

## Context

**In the products.** Create takes nearly any file: Office formats through Office itself, pictures, web pages, a scanner [A-plans, W-home, X-editor].
It goes wrong where the other program is missing.

**In special tools.** KDE's Skanpage scans many pages and saves them as one PDF [K-skanpage].

**In ours.** Nothing. Pages can be put together from documents (`crates/pdf-transform/src/merge.rs:258`).

## Decision

Pictures yes, all else no.

1. Dropping pictures on the window, or choosing them in **Combine…** (ADR 10967), makes one page for each, of the picture's own size and with its
   bytes untouched. Recognition is offered afterwards.
2. A Word file, a table or a web page is made into a PDF by the program that can show it. When somebody opens one here, the message says that in one
   sentence.
3. A scanner is driven by the system's own program; we open what it saves.

**Beneath the window.** A JPEG goes in as it is under `DCTDecode`; a page is its picture and nothing else.

**Scope.** A page that a picture fills was made by no PDF producer. `doc/scope-ratifications.md` would need an amendment: a page holding one picture
file, whole, with nothing composed around it.

**Size.** Two rounds with ADR 10967.

**Left to the owner.** The amendment above.

**In charge.** This ADR for pictures that become pages, also where one is dropped into the grid (ADR 10823).

## Not chosen

- Office formats through LibreOffice, web pages through a browser engine: large programs reading untrusted files.
- A scanner's dialogue of our own on three systems.
