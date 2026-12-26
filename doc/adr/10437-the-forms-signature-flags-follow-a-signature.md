# 10437 — The form's signature flags follow a signature

Status: accepted. Session 3378. Finding 3375-C08. Clause: ISO 32000-2 §12.7.3 Table 225. Amends ADR 3938.

## Context

A form whose `/SigFlags` changed and nothing else was "a signature applied". An update could clear the bit that warns other programs
not to rewrite the file, with nobody having signed.

## Decision

`/SigFlags` may gain Table 225's two bits, `SignaturesExist` and `AppendOnly`, in an update set that holds a signature or a time-stamp
in a field. It loses none, and gains none that the table does not define. Anything else is a change.

Test: `what_a_save_says_besides::the_forms_flags_move_with_a_signature_and_lose_none`.
