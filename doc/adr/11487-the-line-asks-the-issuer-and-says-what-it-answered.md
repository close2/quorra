# 11487 — The line on a signature asks the issuer, and says what it answered

Status: accepted, 2026-12-31. Builds ADR 10912 points 2, 5 and 7, and point 3 in part.
Code: `viewer_host::issuers`, `message_line/issuers.rs`, `revocation_fetch::asked_to_fetch_revocation`.

## Context

A good signature whose file holds no answer from the issuer ends at *was not asked*, in amber. What asks was a key and a row of a menu, the question
spoke of revocation locations, what came back was a sentence on the terminal, and the line went on saying that nobody was asked: a line on the signatures was
said once for a document.

## Decision

1. **The line offers *Ask Now*** wherever the issuer's word is what is missing, before *Why?*. It is the command *Fetch the Revocation Status*, so every window has it.
2. **The question says who learns what**: that somebody checks these certificates now, and not the document. Each address stands whole beneath, since a server is
   named to a person before it is asked (ADR 1728). It names the addresses and not the issuer: what the validation wants crosses the confined windows' wire as
   addresses, and an issuer's name in it would be a claim of the certificate that nothing has checked yet.
3. **The answer is a line**: *was not withdrawn*, with *Keep It in the Document*; *could not be reached*, with *Try Again*; *answered, but not whether*; *not
   every issuer*. It is said once for a press, when the last request has ended. That a certificate **was** withdrawn is the signature's own line, in red.
4. **The line on the signature is said anew** after an answer and after the lists of trust were read, where its words became others. It comes back even where it was
   hidden, for it answers what the person did.
5. **Where nothing is asked, that is said too**: the certificate names no place, or the person's own setting lets nothing be sent, with the way to that setting.

## What is left of ADR 10912

*Always ask* for one issuer, and a setting for this question of its own (it is under *Sending and fetching*). An answer kept while it is in force, with its day
(point 6). The list before the single question (point 8). A question of its own for each issuer: one press asks all, in one question that names them.

## Not chosen

*Raising the line only where it still stands*: whoever hid it and pressed the key would be told nothing about the signature.
