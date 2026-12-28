# 10962 — Forms are not sent out and followed by us

Status: proposed, with `doc/questions/Q2948` for the owner's word on the plan. Session 3461. Clauses: ISO 32000-2 §12.7.6.2. Keys in square brackets are rows of `doc/products/selling-features-sources.md`.

## Context

**In the products.** Distribute asks for a list of addresses, puts the form in the maker's cloud or on a shared folder, and a tracker lists who
answered and can remind them [A-formshare]. It goes wrong when the recipients' program cannot send the form back.

**In ours.** A form's own submit button works, at the level the reader sets (`crates/viewer-host/src/submit.rs:1`,
`crates/viewer-host/src/restriction.rs:81`).

## Decision

**No.** A tracker needs a service that holds addresses and answers. That is a company's product and not a viewer's, it would send documents out, and
principle 3 has the renderer without a network. What people need of it is reached otherwise: the form is sent as any file is, the answers come back
into a folder, and ADR 10961 makes a table of them, with the files that are missing visible to whoever has the list.

**Scope.** None of `CLAUDE.md` needs to change.

**Size.** None.

## Not chosen

- A mail with the form attached, opened in the person's own mail program: harmless, but the file manager and the mail program do it already.
- A server a company runs for itself: possible one day through the C interface (3462), never part of the window.
