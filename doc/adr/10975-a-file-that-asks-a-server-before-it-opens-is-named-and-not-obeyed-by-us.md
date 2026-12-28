# 10975 — A file that asks a server before it opens is named, and not opened by us

Status: proposed, with `doc/questions/Q2948` for the owner's word on the plan. Session 3461. Clauses: ISO 32000-2 §7.6, §7.6.7. Keys in square brackets are rows of `doc/products/selling-features-sources.md`.

## Context

**In the products.** Rights services: the file carries the address of a server, which is asked at every opening, says what is allowed, writes down who
opened it and can withdraw it [A-server]. Edge and Foxit open files of Microsoft's service after signing in [E-pdf, F-manual]; Nitro and Power PDF
have it in company editions [N-price, T-home]. It goes wrong when the server is gone.

**In ours.** None; such a file states a handler that we do not know.

## Decision

**No.** It needs an account, a maker's closed library and a line to a server at every opening, and it gives somebody else the say over a file on the
reader's machine, against the principle that a restriction is the reader's to set. What we owe a person is a clear sentence.

1. A file under a handler we do not have is shown as such: **This file is locked by Microsoft's service and opens only in a program signed in to it**,
   with the names of those known to do so.
2. Where the file is an unencrypted wrapper as §7.6.7 has it, its own page is shown, marked as what it is.

**Beneath the window.** The name of the handler in §7.6's dictionary; today's refusal gets a sentence for each known name.

**Scope.** None of `CLAUDE.md` needs to change.

**Size.** Half a round.

**Left to the owner.** Whether a company as customer would change this; it is the one feature here that some companies cannot do without.

## Not chosen

- Microsoft's own library in the host on Windows: closed code in the one process with a network.
