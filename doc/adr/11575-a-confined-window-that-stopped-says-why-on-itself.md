# 11575 — A confined window that stopped says why on itself

Status: accepted, 2026-12-31. For `quorra-confined`. Builds on ADRs 0545, 0564 and 0846.
Code: `Host::show_why_it_is_empty` in `crates/viewer-ui/src/bin/quorra-confined/worker.rs`, `Host::overlays` in `quorra-confined/frames.rs`.

## The question

Without its worker `quorra-confined` put up an empty grey window. The reason was one line on the terminal and a part of the title, which every desktop cuts short. The same held for
a file that could not be opened. A person who began the program from an icon saw a grey window.

## Decision

Where the window has stopped and shows no page, the sentence of its title stands on the window, on the card `quorra` uses for a document that did not open. It goes under every
other card. A window that stops with a page on it keeps the page, as before.

The faces the words are drawn with are loaded then and not at the start.
