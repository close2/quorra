# 10595 — An entry of no table is let through where it holds nothing

Status: accepted. Session 3410. Findings 3411-C01 and C05. Clauses: ISO 32000-2 §7.3.7, §12.8.2.2.2 Table 257, Annex E.1, Annex I.3. Amends ADR 10379.

## Context

A signing program wrote `/ImgSrc ()` and `/W ()` into the field it signed (`pdf.js-8927-0.pdf`). No table gives a field or a widget either.
ADR 10379 lets a signed field state the entries of a list and no other, so the whole update was refused.

The standard says two things of such an entry. Annex I.3: "adding entries not described in the PDF specification to dictionary object s
does not affect the PDF processor's behaviour". And Annex E.1 says what one is for: "to enable PDF processors to change behaviour
based on such data". So it shows nothing in a reader that does not know it, and may show or do anything in the one it was written for.

## Decision

1. **An entry of nobody's table with data in it is a change**, on a signed field as anywhere. Table 257 closes its lists, and what the entry
   says to the program that knows it is something this comparison cannot read. That stays as ADR 10379 has it.
2. **One that holds nothing, an empty string, is let through** beside a signature. There is no data for any program to act on. (A null is no
   entry at all, by §7.3.7.)
3. **It permits nothing.** It is asked only of the field whose signature is new. An entry that held something and was emptied is a change, and
   so is an object it names.
4. **An entry that a widget's or a field's table defines is none of these**, whatever it holds. One list has every name of Tables 166, 191,
   226, 228, 230, 232, 234 and 235 (`OF_A_TABLE`), and it is asked alike of a field that is added and of one that waited. Some of them say
   something while they are empty: `/T ()` makes a widget a field, and `/Lang ()` says that the language is unknown. The list has
   `/PMD` too, which is not the standard's: Adobe's Supplement to it (ExtensionLevel 3) gives it to the widget of a barcode field. `/W` is
   not in it. It is Table 168's, of a border style, where a signed field may state it already.

## Not chosen

*Letting every private entry through by Annex I.3.* A program that shows `/ImgSrc (paid.png)` would show it in a document this one calls
unchanged but for a signature. The refusal costs the honest producer a sentence, and the other choice costs the reader the truth.

*Asking for a second-class name.* Annex E.2 has a developer's key begin with a registered prefix. That says who owns the name and not
what the entry does.

*Refusing the empty ones as well.* The report would tell a person of a change that no program can show them.

## Consequences

`pdf.js-8927-0.pdf` #0 is permitted again at levels 2 and 3.

Tests: `revision::tests::what_a_signature_brings::an_entry_of_no_table_is_let_through_where_it_is_empty`,
`an_entry_of_a_table_is_never_nobodys`, `a_widget_does_not_become_a_field_as_it_is_signed`.
