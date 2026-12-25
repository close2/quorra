# 10101 — The face the operator names goes in where the font states no descriptor too

Status: accepted, 2026-12-25. Context: ISO 32000-2 §9.6.2.1 (Table 109), §9.8.1 and §9.9.1 (Table 124); ISO 19005-2 sections
6.2.11.4.1 and 6.2.11.5; the owner's `doc/questions/A2746`; ADRs 1209, 10018 and 10019.
Code: `crates/pdf-archive-convert/src/fonts/described/from_operator.rs`, `fonts/machine_bar.rs`.
Tests: `tests/archive_machine_face_renamed.rs`; the unit tests of `machine_bar.rs`.

## The question

ADR 10018, the profiles and the report tell a person: another face goes in with `--font`. For a font without a `/FontDescriptor`
the converter refused that face, because the descriptor it wrote described the face this program ships.

## Decision

**The operator's face goes in with a descriptor measured off that face**, as ADR 10019 does for the machine's. Table 124 decides
the dictionary's kind from the program: `TrueType` over `glyf` outlines, `Type1` over Compact Font Format ones.

What is proved is another thing than for the machine's face. The window drew another face, so the outlines are not compared: they are
the operator's statement. Every shown code has to select the glyph §9.6.5 selects in that face, and every code has to advance as the
window advanced it. A face that lacks a shown code is refused by name, and none is put in its place.

**"Barred by its licence" is said of a licence only.** The report's reason for leaving the window's face out asked one function that
answers no for three causes. The licence is now asked by itself. A face without `glyf` or `CFF ` outlines, a variable font's `CFF2`
the usual one, is said to have no outlines Table 124 carries. The sentence about a font collection is gone: a collection's face is
read out as one program before anything draws from it (ADR 3066).

A font written again from the outlines it was drawn by asks the licence alone: what is embedded there is no copy of the face's tables,
so the table its outlines came from bars nothing.
