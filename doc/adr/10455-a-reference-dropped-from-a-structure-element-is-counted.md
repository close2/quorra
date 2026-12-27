# 10455 — A `/Ref` dropped from a structure element is counted

Status: accepted. Session 3380. Review 3251's L07. Clause: ISO 32000-2 §14.7.2, Table 355. Code: `pdf-transform` (`structure/write.rs`,
`structure/report.rs`).

A split, a merge or an extraction writes a structure element's `/Ref` without the elements that the output does not hold. A null is no
element, so the reference goes. The report says how many went, as it does for `/Headers`. An entry that is no array is not counted: it
states no list to have lost one from.
