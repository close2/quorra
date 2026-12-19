# 8728 — An `AF` section's array resource is a reported repair

Session 3066. Status: **accepted, built**. Rows: §14.6.2, §14.13.5 and §14.13.10, `implemented`,
unchanged; the latter two's notes rewritten. Context: ADR 8685's "Not changed here", ADR 1461
(the array read), ADR 3581 (an agreed erratum is the standard), ADR 3629 (the unresolved class).

## The question

ADR 8685 left open whether §14.6.2's "property list" covers §14.13.10's EXAMPLE 2 form, a
`/Properties` entry that is the array of file specifications itself. Such a section had its files
read and was also told `model/property-list-unresolved`, whose sentence said the section "was read
as stating no properties" — untrue of the files.

## The reading

§14.6.2: "The property list is a dictionary". The printed §14.13.5 said the named resource "shall
specify an array of file specification dictionaries"; Issue #374 (closed, ISO approved, `doc/errata/`)
rewrites it to "shall specify this dictionary", the one "with an MCAF entry defining an array of
file specification dictionaries", adds Table 409a and NOTE 4: "As defined in Table 34 and section
14.6.2, "Property Lists", a marked-content property list is always a dictionary." EXAMPLE 2 was not
amended, and an example is informative; the corrected normative text governs. So the array is no
property list, and reading its files is a repair of a file written to the retired sentence.

## The decision

The report stays — the class's subject is a named list the resources do not hold as a dictionary,
which is exactly this — and its sentence now says what was done: "an AF section whose named
resource is the array of file specifications itself was associated with those files". The files
are kept: refusing them would lose an association every reader of the printed text intended.
`associated_file_examples`' EXAMPLE 2 test asserts both the files and the report.

## Not done

A class of its own: the validator's survey and the archive converter already route
`property-list-unresolved`, and the subject is the same; a new class would owe the corpus gate's
`whose_defect`, the content-class coverage table and the converters' refusals for no new reading.
