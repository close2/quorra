# 10273 — Content a reader left unread stops the survey short

Status: accepted. Session 3339. Finding 3279-L02. Extends ADR 10002. Code: `Survey::stopped_short` in `crates/pdf-archive/src/survey.rs`.

## The problem, for any PDF

The survey walks what a document's pages show. Several rewrites rest on what is *not* in it: no grey outside a CMYK group, no overprint in mode 1,
no name a page leaves undefined. They ask `stopped_short`, which knew the walk's own bounds alone. A content reader has bounds as well, on the
bytes of one stream or token and on the elements of one array. Past one of those the lists were taken for whole.

## The mitigations

1. **Every caller asks both questions.** The next caller forgets.
2. **One question answers for both.** A caller that rests on an absence is right without knowing the bounds apart.
3. **Reading on without the bound.** The bounds are what a hostile stream meets.
4. **The rewrite made anyway, and the doubt named.** It would state of the file what nobody has read.

## Decision

**The second.** `stopped_short` is true where any bound left something out. `content_unread` stays for the font lists, which ask of unread content alone
(ADR 10002). A rewrite that then declines leaves its row to the profile's next step, a picture of the page where the profile has one; no profile needs a
new answer. The checker's own use, transparent pages without a blending space, now says of such a page that it is not settled (ADR 2994).
