# 11523 — An issuer's answer is kept while it is in force, where files are remembered

Status: accepted, 2026-12-31. Builds ADR 10912 point 6.
Code: `viewer_host::remembered` (`remembered/answers.rs`), `viewer_host::issuers`, `message_line/issuers.rs`,
`pdf_signature::revocation::in_force`, `viewer_core::Facts::issuers_answered`.

## Context

Whoever opens a signed document a second time was told again that nobody asked whether the certificate was withdrawn, and asked again,
though the issuer had said for how long its answer holds. Offline, what was known yesterday was not known.

ISO 32000-2 §12.8.3.3.2 and §12.8.4 say how such an answer is carried *in* a document, and nothing of a reader's own memory. How long it holds is the answer's:
RFC 5280 section 5.1.2.5 has a list state the day of the next one, and RFC 6960 section 4.2.2.1 has a response state when newer
information is to be had, and says of one that states none that newer information is to be had all the time.

## Decision

1. **Kept is the answer itself**, a CRL or an OCSP response as it came, one file for each address that was asked. Nothing is noted down of
   what it said: each use reads it, and checks whose signature it bears, as if it had just come over the network. A file that was cut short or
   put there by somebody else decides nothing.
2. **Only what settled something is kept**: the answer that a certificate was not withdrawn, and the answer that it was.
3. **It is in force from its `thisUpdate` to its `nextUpdate`, and no second longer.** An answer without a `nextUpdate` is not kept. A clock that
   was set back before `thisUpdate` uses nothing. The certificates of those who sign an indirect list state no such time and are not kept, so
   such a list is asked for again.
4. **5 MB for one, ADR 10912's own bound, and 20 MB for all**; those that end first go for a new one.
5. **It is a memory of what a person looked at**, since whoever reads it learns whose signatures were checked here. So it stands under the switch
   that is there: nothing is written or read before the yes to *Remember Files*, nor in a private window. *Do Not Remember Files*,
   *Forget All Files* and *Forget This File* take all of the answers away; which of them were one file's is written nowhere, and asking again costs little.
   The directory and the files are for their owner alone.
6. **It is used before anything is said of the signatures**, after page one, and nobody is asked. The line then says *The issuer's answer is of
   1 December 2026.* behind who signed, and *Details* until when it holds. The day is the one the answer speaks of (`thisUpdate`), not the
   day somebody asked. It says so of an answer that came a moment ago too: a list may be days old when it is fetched.
7. **It says "the issuer's answer" and not "no certificate was withdrawn"**: what the document itself holds of another certificate on the path may be older.
8. **Who asks although everything is answered is asked for at the same places again.** Until now that press said that the certificate names no place.
   Where nobody is reached: *The issuer could not be reached now. The issuer's answer is of 1 December 2026.* A page that a network puts in the way of
   whoever has not signed in is no answer, and that is said.

## What it costs

A document whose certificates' answers are kept has its report worded a second time, once for each answer, in the window's own thread: what an
answer from the network costs already. The files are not looked at on the way to page one.

## Not chosen

*A longer time than the answer's own, marked as old*: nobody could say what it is worth. *A switch of its own*: one more question about what a
person was already asked. *Keeping it for a person who was not asked yet*: what they have not said is not a yes.
