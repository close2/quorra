# 9910 — A `/Predictor` of ten or more is PNG

Status: accepted. Session 3255. Review 3202 finding L08. Clauses: ISO 32000-2 §7.4.4.4, Tables 8 and 10. Amends ADR 3273.

## Context

Table 10 lists the values 1, 2 and 10 to 15, and ADR 3273 refused every other by name, so a stream stating `/Predictor 16`
over sound PNG rows was lost whole. §7.4.4.4 has a sentence for the reader:

> For LZWDecode and FlateDecode , a Predictor value greater than or equal to 10 shall indicate that a PNG predictor is in use

and has the predictor function of each row stated by the row itself. So the value past 9 decides one thing, and 16 decides it
as 15 does.

## Decision

Every value from 10 up is PNG. A value below 1, or from 3 to 9, says nothing the clause defines, and is refused as before.

The producer that writes 16 breaks Table 10. No repair is logged for it: nothing is put in place of what the file states, since
the clause gives the value its meaning.

## Consequences

A stream refused before is read. No stream that was read is read otherwise.
