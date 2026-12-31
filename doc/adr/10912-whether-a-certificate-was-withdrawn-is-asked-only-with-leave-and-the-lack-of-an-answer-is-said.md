# 10912 — Whether a certificate was withdrawn is asked only with leave, and the lack of an answer is said

Status: accepted (`doc/questions/A2948`), in the smaller plan. Session 3460. Clauses: RFC 5280 section 6.3, RFC 6960; ISO 32000-2
§12.8.4. Points 2, 5 and 7 are built by ADR 11487, point 3 in part.

## Context

**Elsewhere.** Asked over the network by itself: Acrobat (first the document, then its cache, then the network) [A-revkey], Foxit by default
[F-prefs], Nitro [N-mac]. LibreOffice did not notice the withdrawal although the list was in the file (seen, file 10).

**How it goes wrong.** The issuer learns which certificate was looked at, when, and from which address: that somebody at this firm is reading this
person's contract now. No page found asks beforehand or says it. And with *whenever possible* silence counts as good.

**Better in a specialised tool.** The EU service keeps *no data found*, *data too old* and *try later* apart [D-doc].

**Ours.** Nothing is sent. *Fetch the revocation status* (Shift+R) names each address and asks (`crates/viewer-host/src/revocation_fetch.rs:118`),
at most 16. Without an answer the word is withheld, unless `--accept-unknown-revocation`. **The best behaviour found, and hidden behind a key.**

## Decision

1. **What the document holds is used first**, as today.
2. Otherwise the line stays green-less: *Unchanged since signing, by Anna Berg. Whether the certificate was withdrawn was not asked.* and ***Ask
   now***.
3. The question, once per issuer: *Ask Example CA whether this certificate is still good? It learns that you are checking it now. It does not get
   the document.* *Ask* · *Always ask Example CA* · *Not now*.
4. **Settings**: *Ask me* (delivered), *Always*, *Never*; a company can fix it (10911).
5. **Answers**: *Not withdrawn, as of today 14:05.* · *Withdrawn on 2 March 2027, before the signing.* · *Withdrawn on 2 June 2027, after a proven
   signing: the signature stands.* · *The issuer could not be reached.* with *Try again*.
6. **Offline is said as offline**, and the last answer with its day, as long as it is in force.
7. ***Keep the answer in the document*** adds it by an update, for the next reader (10914).
8. A list (CRL) tells the issuer less than a single question (OCSP); where both are offered the list goes first, up to 5 MB.

**Systems.** None. **Beneath.** What exists; a cache with the answers' own end of validity. **Size:** 1 round.

**Scope.** In scope. **Left to the owner.** Whether *not asked* is amber. Proposed: yes; RFC 5280 calls it undetermined.

## Not chosen

*Asking silently.* *Counting silence as good.* *A relay of ours*: we would then learn it.
