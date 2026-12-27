# 10555 — A question keeps its own words and its answers in sight

Status: accepted. Session 3402. Finding 3400-C04. Builds on ADRs 8271, 10413 and 10443.

Code: `crates/viewer-host/src/restriction.rs` (`asked`), `question_queue.rs` (`LONGEST_ASKED`), `crates/viewer-gtk/src/host/questions.rs`,
`crates/viewer-ui/src/chrome.rs` (`shorten`).

## Context

A question says what the document wants, then what this reader set and what the two answers do. The first part held a worker's words as they
came: line breaks, characters that turn the direction of text, and any length, which pushes the second part and the buttons off the screen.

## Decision

- **The reasons of a restriction's question are escaped and cut at one sentence's bound** (4096 bytes), in the shared function, so in all
  four windows. No act is read out of them, so a cut hides nothing that is being allowed.
- **What an act would open is never cut in silence** (ADR 8271). A confined window answers a question longer than 16 KiB no, and says so.
- **The document's words give way to the program's.** Both GTK windows scroll them past a height and break a long address inside a word. The
  card of `quorra` and `quorra-confined` leaves out middle lines and says how many: the two ends say whose address it is and which file.

## What it costs

- A card in a small window does not show the whole of a long address. The count of lines left out is there to be doubted.
- A script's alert keeps its line breaks and its direction characters: its title says a script asks, and nothing of this program's stands
  under it but the buttons.
- `quorra-qt` has the bound and not the scrolling: a long address makes its dialogue tall.
