# 9215 — Device CMYK's table is chosen by clause, not by agreement

Session 3127. Status: **accepted, built** (`pdf-colour`'s `colour/device_cmyk.rs`: the
`CMYK_CORNERS` doc comment). Review 2308's D02. Context: ADRs 0042, 6517, 7085;
`doc/questions/A2260`; ISO 32000-2 §10.3, §10.4.2.1, §10.4.2.5, §8.6.4.4; `CLAUDE.md` principle 5.

## The question

`DeviceCMYK` reaches the screen through sixteen sRGB corners: the shipped
`data/icc/GRACoL2006_Coated1v2.icc` press profile evaluated at each `c m y k` bit pattern with
relative colorimetric intent and black point compensation (§8.6.5.9), interpolated between. ADR
0042 kept that table over §10.4.2.5's formula, and the code's comment argued it from oracle
agreement counts — about two pages in nine hundred. Principle 5 makes agreement evidence about a
reading, never a criterion between two readings. What does the clause itself say?

## The decision

**The clauses decide, and they decide for the table.** §10.4.2.1 offers §10.4.2.5's conversions to
"a less-capable PDF processor", calls their results crude approximations, and says a processor that
can use ICC profiles should follow §10.3, whose §10.3.2 remaps a device space into a CIE-based one
and leaves the assumed source characterisation to the processor (its NOTE). The table is that
remapping through a characterised press, which is the press the owner chose (`A2260`, ADR 6517).
The formula is additive and renders process magenta as pure `#FF00FF`, while §8.6.4.4 makes the
components concentrations of subtractive colourants. The oracle counts stay in the comment as
corroboration of the reading, and decide nothing.

## Consequences

- No behaviour changes; only the argument in the comment is restated.
- ADR 0042 is a record and keeps its counts; this ADR is where the argument now stands.
