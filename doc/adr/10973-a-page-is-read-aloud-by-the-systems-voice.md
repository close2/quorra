# 10973 — A page is read aloud by the system's voice

Status: proposed, with `doc/questions/Q2948`: outside the smaller plan `A2948` took, so it waits for the look after stage 2. Session 3461. Clauses: ISO 32000-2 §14.8.2, §14.9. Keys in square brackets are rows of `doc/products/selling-features-sources.md`.

## Context

**In the products.** View > Read aloud: this page or to the end, pause, voice, speed [A-reading, W-aloud, E-pdf, K-book]. PDF-XChange reads the
selection [X-aloud]. SumatraPDF underlines each word and has a small bar for playing [S-aloud]. Power PDF follows the tags, says a table's headings
before each cell, and can write a sound file [T-aloud, T-home]. It goes wrong on running heads, columns and divided words.

**In ours.** A screen reader gets a full tree (`crates/viewer-accessibility/src/tree.rs:363`), and what is decoration is known
(`crates/viewer-accessibility/src/tree.rs:1708`). No voice.

## Decision

Yes, and it is cheaper for us than for anyone who has no such tree.

1. **View > Read aloud** starts at the selection, or at the top of what is visible. A small bar: pause, sentence back, sentence on, speed.
2. The sentence is tinted, the word underlined, the page turns by itself, unless the person scrolls away; then a press on **Back to the voice**
   returns.
3. The order is the tags', otherwise ours. Heads and page numbers are left out, divided words joined, pictures said by their description.
4. The voice follows the language stated in the text.
5. On a page that is a picture it offers to read the text first (ADR 10952).

**By system.** Speech Dispatcher on Linux, the system's speech on Windows and macOS. Where a system also has voices that work over the network, only
voices that work on the machine are listed until somebody asks for more.

**Beneath the window.** The host speaks, and only text crosses from the renderer. A trait in `viewer-host` with one voice for each system.

**Scope.** None of `CLAUDE.md` needs to change.

**Size.** Three rounds.

## Not chosen

- Shipping voices.
- Writing a sound file in the first version.
