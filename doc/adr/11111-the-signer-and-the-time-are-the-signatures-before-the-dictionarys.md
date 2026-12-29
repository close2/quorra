# 11111 — The signer and the time are the signature's before they are the dictionary's

Status: accepted. Session 3465. Finding F2 of session 3460. Clauses: ISO 32000-2 §12.8.1 (Table 255), §12.8.3.3.1.

## Context

The name shown was `/Name`, or *an unnamed signer*. `/Name` is what whoever made the file typed, so an employee with a certificate of a trusted
company could sign as its director, and every signer who left it out was unnamed although the certificate names them. Table 255 says of
`/Name` that it should be used only where the name cannot be extracted from the signature, and of `/M` the same of the time.

## Decision

1. `Signature::signer_name` is the certificate's subject: its common name; else its pseudonym, or given name and surname; else its
   organisation. The order is a choice, since no clause ranks them. `/Name` is used only where the certificate yields none of these.
2. The time is the signed `signing-time` attribute, and `/M` only where there is none.
3. The sentence says which of the two it is. **It does not say that the name is true**: whether anybody vouches for the certificate is the third
   question, answered where it was.
4. Where `/Name` says something else than the certificate, both are said. The signature is not refused for it.
5. For a time stamp neither entry is read, as Table 255 has it.
6. The report, the store's sentences, the list of signed revisions and their tabs ask the one function.

## Not chosen

*Refusing where the two differ*: the clause makes `/Name` a remark and no claim to be checked. *The organisation beside every name*, and the rest of
ADR 10908: that is the plan's.

Tests: `the_signer_is_named_by_the_certificate_and_not_by_the_file` in `viewer-core/tests/signature_binding.rs`;
`a_subject_is_called_by_its_common_name_or_what_stands_in_its_place` in `pdf-signature/src/signature/signer.rs`.
