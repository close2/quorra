# 10966 — There is no printer of ours

Status: proposed, with `doc/questions/Q2948` for the owner's word on the plan. Session 3461. Keys in square brackets are rows of `doc/products/selling-features-sources.md`.

## Context

**In the products.** A printer named after the product appears in every program's print dialogue and asks for a file name. Adobe says itself that its
result has no tags, bookmarks or links and points to its Office add-in [A-printer]. Master PDF Editor has one on Windows only [O-master].

**In ours.** None. Our own printing can write to a file (`crates/viewer-host/src/printing/`).

## Decision

**No.** Windows, macOS and the Linux desktops each have a printer that writes a PDF, so ours would add a driver, an installation with an
administrator's rights, and nothing a person can see. It is the poorest way to a PDF too: the text is there, everything that makes it accessible is
lost. What the makers' printers are used for besides, joining several printouts, is ADR 10967.

**Scope.** None of `CLAUDE.md` needs to change.

**Size.** None.

## Not chosen

- A printer that opens its result in our window at once: comfortable, and not worth a driver.
- Repairing what other printers write, such as putting tags back: ADR 10972 says why not.
