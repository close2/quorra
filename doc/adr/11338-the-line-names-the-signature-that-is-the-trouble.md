# 11338 — The line counts the signatures and names the one that is the trouble

Status: accepted, 2026-12-30. Builds ADR [10901](10901-several-signatures-are-counted-and-the-line-says-which-one-is-the-trouble.md), and amends its words where a check does not carry them. Clauses: ISO 32000-2 §12.8.1, §12.8.2.2, §12.7.5.5. Code:
`crates/viewer-host/src/message_line/signed.rs`; the tests are `crates/viewer-host/tests/signed_files.rs`.

## Decision

1. **One line for all signatures**, about the one with the gravest finding, and of several the first made. How many do not hold, whose they are, and what stands beside them: *Do not rely on this: 2 of 3 signatures do not hold,
   those of Signer Two and Signer Three. What Signer One signed is whole.*
2. **Up to three names**, then a number. A name that stands twice is given once, and then no number of people is given: one name may be two persons.
3. **The signatures are ordered by where what they signed ends**, which is the order they were made in, and not by their place in the form.
4. **Eighteen files hold the sentences.** They were made for ADR 10900's study and now stand beside `pdf-signature`'s tests with a page that says how each was made. The expected sentence is derived from that page and the
   clause.

## Where the words differ from ADR 10901's

- *You see what they signed* is not said where only signatures were added after the first. A later signature brings a box, and whether it lies over words was not looked at. It says *Only signatures and time stamps were added
  after the first.*
- No place or page of a change is counted: the comparison of places (ADR 10905) is not built.
- A comment allowed at Table 257's level 3 is still told in amber. It may lie over the amount, as it does in file 08.

## Not chosen

*A line for each signature*: three lines over a page, and the one that matters is one of them.
