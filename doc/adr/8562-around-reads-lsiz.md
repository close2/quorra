# 8562 — `around` reads Lsiz and refuses a SIZ whose length disagrees with its count

Session 3044. Status: **accepted**. Finding 2475-R12. Context: ISO/IEC 15444-1 A.5.1, Table A-9, `crates/pdf-jpx-write/src/around.rs`.

## What was wrong

`around` read Csiz and then one Ssiz per component, never Lsiz: a SIZ shorter than its count had its Ssiz read from the next segment, and Csiz past 16 384 was accepted.

## Decision

Lsiz must be A.5.1's equation A.1, 38 + 3 · Csiz (the definition quoted beside the code), else `NotACodestream`, as that error's documentation already promised; Csiz outside 1 to 16 384 is `Components`, as `codestream` refuses it.

## Tests

`around::tests`: `header(0, 4, 4, &[7, 7, 7])` with Lsiz 41 is `NotACodestream`; 16 385 components are `Components(16385)`.
