# 9924 — A finding the numbering would answer is judged as it was in the source

Status: accepted, 2026-12-24; built in `crates/pdf-archive-convert/src/numbered.rs`. Supersedes ADR
9853 point 3.
Context: ADRs 9716, 9853; findings 3254-C04 and 3260-C03; ISO 32000-2 §7.3.10, §7.5.6, §12.5.3.

## The question

ADR 9853 gives a number to each dictionary a repair has to edit, by an update of the source, and used
the result only where every requirement the source failed failed in it at least as often. The update
itself lowers those counts. It writes a file identifier, ends the file well, writes a damaged object's
reading soundly, and joins one font written on two pages into one object. Each such file lost its
numbering whole, and an annotation or a font was refused again for where it is written.

## The ways

- **Count joined values as the places they came from**, and except the file's own rows by name. The
  list of rows an update can answer is the reader's list of repairs, and one left out is silent.
- **Ask only that the row still fails.** A row met by the numbering would still discard it.
- **Keep the source's judgement of a row the numbering met**, chosen.

## Decision

1. The numbered document is always used. **A requirement the source failed and the numbered document
   meets keeps the source's judgement**, with its places: every object of the source keeps its number,
   so they name what they named. It is decided, answered and reported as it was.
2. A requirement that fails in both is judged as numbered, by the numbers a repair needs. Its count
   may be lower: two pages' one font is one object, repaired once.
3. **An annotation's `/F` written as a real of integral value is written as the integer it spells in
   the same pass.** The reader takes `2.0` for 2 (ADR 9716). The check fails the file for the spelling
   and asks nothing more, so the flags row would write Print over an annotation its producer hid. With
   the integer written, the rows about the flags are asked of the flags.
4. The converter reads every other integer entry as the reader does, `Object::as_integral`. It keeps
   `as_integer` where the question is whether an entry has to be written again.

## Cost

A finding may be reported and its repair be the numbering's own, so its count of edits is none. No
finding goes unsaid, which is what ADR 9853 point 3 was for.
