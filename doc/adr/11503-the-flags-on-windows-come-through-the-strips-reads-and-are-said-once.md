# 11503 — The flags on Windows come through the strip's reads, and what is new is said once

Status: accepted, 2026-12-31. Carries out [11472](11472-the-windows-window-gets-the-flags-through-the-strips-own-calls.md) with the flags of [11463](11463-each-changed-place-has-a-flag-in-the-strip.md).
Code: `crates/viewer-ffi/src/window/signatures.rs`, `crates/viewer-host/src/signature_strip/edge.rs`, `hosts/windows/Quorra.App/SignatureStrip.cs`.

## The question

The strip crosses the C interface as lines and words (ADR 11471). A flag has another outline than a plate, and a screen reader is to be told
of a new one once, politely (ADR 11102, point 9). Neither had a way across.

## Decision

- **The outline is one closed line**: round the flag with square corners, and up and down a pole at its left. A caller draws it as it draws a plate's and needs
  no word for what it is.
- **What is new is a text of the read**, `QUORRA_SIGNATURE_STRIP_NEWS`: in the first read after it came, empty in every other. A caller that says what it
  reads says it once, though it reads the strip again at each scroll and at another theme. What comes before the caller has read is kept with what was there.
- **WinUI says it behind what is being read**, not in place of it (`AutomationNotificationProcessing.All`), wherever the keyboard is.
- **A repaint in the C window owes the strip too.** An answer from the comparison comes with no command, and only a repaint is asked for then.

## Not chosen

*A record of its own for the sentence*: it would be another number in the interface for something that never comes without the strip.
