# 9319 — Optimise and redact leave `/DSS` and say so, as split and merge do

Status: accepted. Session 3140. Answers review 2387's Y22. Beside ADR 3969 and ADR 3970. Clauses: ISO 32000-2
§12.8.4.2, §12.8.4.3.

## Context

Every whole-file verb writes signed fields without their `/V` and the catalog without `/Perms`, because each
signature was computed over the source's bytes (ADR 3969). Split and merge also leave out `/DSS`, which is on
their lists of what is not carried (ADR 3970). Optimise, and redact through the same unsigning, kept `/DSS` and
said nothing.

## Decision

§12.8.4.2 gives the store one purpose. It holds the certificates, CRLs and OCSP responses that let a signature be
verified "at a later time". A file that states none of the source's signatures has no use for that data. So
`optimize::without_the_security_store` removes `/DSS` from the edited catalog that the unsigning writes, and both
optimise and redact call it. `report_unsigning` names the removal with a §12.8.4.3 warning, as it names
`/Perms`.

**Rejected:** keeping `/DSS`. The store's certificates would cross into a file that has no signature for them,
and nothing in the output would say that they validate nothing in it.

Tests: `pdf-transform` `whole_file_rewrites`. `signed()` now states `/DSS`, so `assert_unsigned` checks that
split, optimise (with and without linearising) and the page verbs leave it out and name it.
