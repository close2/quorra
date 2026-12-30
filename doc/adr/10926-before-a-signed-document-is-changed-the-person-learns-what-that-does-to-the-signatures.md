# 10926 — Before a signed document is changed, the person learns what that does to the signatures

Status: accepted, point 1 built by ADR 11339 (`doc/questions/A2948`), in the smaller plan. Session 3460. Clauses: ISO 32000-2 §12.8.1 NOTE 1, §12.8.2.2,
§7.5.6.

## Context

**Elsewhere.** Acrobat explains on a help page why a signed document cannot be edited: get the unsigned original, or clear your own signature
[A-limits]. LibreOffice: *Saving will remove all existing signatures* [L-code]. Preview, by reports in Adobe's forum, saves without them and says
nothing.

**How it goes wrong.** An answer that stands on a web page and not in the window. Or a signature gone after a comment.

**Better in a specialised tool.** None found.

**Ours.** Everything is written as an update, so no signature is ever broken by us. That is right by construction, and is not said; and what the
*other* reader will say afterwards is not said either.

## Decision

1. **The first change in a signed document**, before it is done, in the line: *Signed by Signer One. Their signature stays whole; others will see
   that you changed something after it.* The work goes on.
2. **Where a certifying signature forbids it**: *Signer One allows only filling in. If you go on, their certification breaks.* *Fill in only* ·
   *Go on* · *Work on a copy without signatures*. It goes by the reader's four levels, `ask` as delivered.
3. ***Work on a copy without signatures***: a new file, whose signatures are taken out as fields and boxes, called *contract-unsigned.pdf*. The
   signed one is not touched.
4. **What would rewrite the file** (making it smaller, encrypting, taking pages out) always makes such a copy, and says *The signatures cannot
   come along*.
5. **One's own last signature can be taken back** as long as nothing came after it: *Take my signature back* cuts nothing out, and writes an
   update that clears the field.
6. ***Undo* back to the signed state** makes the line green again: the update is not written.

**Systems.** None. **Beneath.** 10900's summary, the levels (`crates/viewer-host/src/policy.rs`), Table 257 read before the change in place of
after. **Size:** 1 round; belongs with 3459's first editing round.

**Scope.** In scope. **Left to the owner.** Nothing.

**In charge.** This ADR for the line before the first change and its buttons. ADR 10843 is the same line seen from the editor; its point 2 holds for
the words by kind of change. Counted once, here.

## Not chosen

*Making signed documents read-only*: a comment on a contract is daily work. *Asking at every change*: once a document.
