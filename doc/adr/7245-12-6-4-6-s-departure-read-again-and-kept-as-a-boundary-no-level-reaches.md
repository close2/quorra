# 7245 — §12.6.4.6's departure read again, and kept as a boundary no level reaches

Session 2880, a clause round. Status: **accepted**. Row: §12.6.4.6 (`departed`). Context: ADR 1358,
which decided the departure, and the twelve ADRs `cargo run -q -p conformance --bin departures` lists
as citing it or the clause since (1367, 1368, 1622, 2171, 2439, 2564, 3217, 3991, 5190, 5302, 6069,
6078); the owner's A562, A668 and A1157.

## The reading

§12.6.4.6 in `doc/md/`: "A launch action launches an application or opens or prints a document."
Table 207's `/F` is "[t]he application that shall be launched or the document that shall be opened
or printed". The only erratum on the clause, Issue #677, corrects "bye" in Table 208 (ADR 1367).
Nothing in the standard tells an application from another document, so which a non-PDF file is
taken to be stays the host's documented choice (ADR 2171).

## Decision

1. **The departure holds, on principle 3, and now on two owner answers.** A668 (2) kept it ("agree,
   keep departure"). A1157, given after it, keeps a program's launch and URI schemes outside `http`,
   `https` and `mailto` "hard-refused as non-negotiable sandbox security boundaries", on Q1157's
   argument (ADR 3991) that a level would make negotiable what principle 3 says is not. That answers
   the one tension ADR 2439 named: the four levels `CLAUDE.md` gives a document's restrictions do
   not reach it, because it is not a restriction the document asserts over its reader. None of the
   later ADRs builds a way to start a program; 2171, 3217, 5190 and 5302 move only the hand-over of
   a *document*, and 6078 is PDF/A's removal of the action.
2. **The row's note states that reason first**, naming ADRs 1358 and 7245, A668 (2) and A1157, and
   loses the sentences that recorded its earlier re-readings.
3. **Reopened by the owner's word alone**: an answer that lets a level start a program, or a
   confinement for a started program that principle 3 accepts.

## Consequences

- No code changes. §12.6.4.6 stays `departed`.
