# 9280 — `/V 1` pairs with revision 2 or 3 by the permissions `/P` clears

Status: accepted. Session 3135. Answers review 2388's Y21. Amends ADR 3985. Clauses: ISO 32000-2
§7.6.4.2 (Tables 21 and 22).

## Context

Table 21's `/R` row gives revision 2 "if the document is encrypted with a V value less than 2 …
and does not have any of the access permissions set to 0 … that are designated 'Security handlers
of revision 3 or greater'", and revision 3 "if the document is encrypted with a V value of 2 or 3,
or has any 'Security handlers of revision 3 or greater' access permissions set to 0".
`version_and_revision` read `/V 1` beside either revision as the table's pair without reading `/P`.

## Decision

`version_and_revision` takes `/P`. `/V 1` beside `/R 2` is the table's pair where no revision 3
permission is cleared, and beside `/R 3` where one is; the other is read under the stated repair
(`ENCRYPTION_VERSION_REVISION`), as every pair the table does not give is. The permissions are
Table 22's bits 9, 11 and 12. Bit 3 is not counted: the table gives it a revision 2 meaning as well,
so a revision 2 handler can state it cleared. Bits 13 to 32 are reserved bits that "must be 1", not
permissions.

## Consequences

The key and the cipher are unchanged; a file whose pair moves gains the repair in its report.
