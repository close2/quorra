# 11507 — An earlier version has a violet frame round its page

Status: accepted, 2026-12-31. Carries out [10906](10906-what-each-person-signed-opens-with-one-click-and-lies-beside-the-present-page.md), point 2.
Code: `crates/viewer-host/src/signature_strip.rs`.

## The question

A tab that shows what somebody signed looks like the document itself. Its name and the line above the page say what it is, and a person who reads on sees neither.

## Decision

- **A line of four logical pixels runs round each page in sight, just inside its edge**, so that it is seen where the page fills the window, too.
- **Its colour is no result's.** Green, amber, red, blue and grey each say how something stands; violet says only which version this is, and keeps more than six to one to paper.
- **It is part of what the strip draws over the page**, so every window has it by the way it draws a leader, the Windows one through the C interface as it is.
- **It stays with the signature layer turned off**: it says what one looks at and not what was found. In a presentation nothing lies over the page.
- **The same for an earlier state of a file** (ADR 11332).

## Not chosen

*Tinted paper.* It would change every colour of the page that somebody signed.
