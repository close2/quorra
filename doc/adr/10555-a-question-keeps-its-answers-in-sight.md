# 10555 — A question keeps its own words and its answers in sight

Status: accepted. Sessions 3402 and 3405. Findings 3400-C04, 3404-C01, C02 and C05. Builds on ADRs 8271, 10413 and 10443.

Code: `crates/viewer-host/src/restriction.rs` (`asked`), `question_queue.rs` (`in_sight`), `policy/address.rs`,
`printing/losses.rs` (`by_kind`), `crates/viewer-gtk/src/host/questions.rs`,
`crates/viewer-ui/src/chrome.rs` (`QuestionCard`).

## Context

A question says what the document wants, then what this reader set and what the two answers do. The first part held a worker's words as they
came: line breaks, characters that turn the direction of text, and any length, which pushes the second part and the buttons off the screen.

## Decision

- **The reasons of a restriction's question are escaped and cut at one sentence's bound** (4096 bytes), in the shared function, so in all
  four windows. No act is read out of them, so a cut hides nothing that is being allowed.
- **No question is answered by its length.** Words past 16 KiB are cut, the cut is said in the question with the count of what is left out,
  and the person is asked. A no nobody gave would decide for the reader, and a long file would be one that cannot be printed.
- **What a print loses is asked about by kind**: each kind once, with how often and on which pages, eight kinds at most and the rest
  counted. Where a window can scroll, the full list follows, up to 256 KiB.
- **An address stands under its host.** The first line of what an act would reach is `The host this goes to`, and the host alone; a user
  name in front of an `@` is said on the next line to be one and no host. All windows and the C interface take these words from one
  function. Where RFC 3986 and what browsers do would read two hosts, the line says that the host cannot be told.
- **The document's words give way to the program's.** Both GTK windows scroll them past a height and break a long address inside a word. The
  card of `quorra` and `quorra-confined` leaves out middle lines and says how many. It never leaves out the first line, which has the host.

## What it costs

- A host written with letters outside ASCII, or with an underscore, is one that "cannot be told". Its address is still shown.
- A card in a small window does not show the whole of a long address. The count of lines left out is there to be doubted.
- A script's alert keeps its line breaks and its direction characters: its title says a script asks, and nothing of this program's stands
  under it but the buttons.
- `quorra-qt` has the bound and not the scrolling: a long address makes its dialogue tall, up to 16 KiB of it.
