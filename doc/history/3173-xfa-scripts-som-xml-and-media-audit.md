# 3173 — XFA's scripts, SOM, XML and media audited

2026-12-21, worked in the worktree `pdf-viewer-audit3173`, at `a7599dc94`. A read-only audit of
what review 3169 left unread: SOM, FormCalc, events, the XML reader, the line break classes, the
barcodes and the picture readers, against XFA 3.3 and UAX #14.

Review: `doc/reviews/3173-xfa-scripts-som-xml-and-media-audit.md`. Its findings are in
`doc/reviews/3173-xfa-scripts-som-xml-and-media-audit/findings.json` (`3173-S01` to `S19`: 3 high,
7 medium, 9 low). The three high ones are one shape, a budget that counts elements and not the
bytes copied for them: nested `exData`, inherited prototype text, and rich text's tab stops and
font families. The last is reached from a plain annotation's `/RV`. The medium one a form's author
would meet first is a script's SOM index, taken from the wrong level in the standard's own
Example 3.41.

The line breaking tables agree with Unicode 18.0.0's data files, checked with a Python port of the
rules and not with the program. XML entities, activation order, Code 39 and the BMP, GIF and TIFF
bounds held.

Five fix groups, separated by file. No ledger row moved and no question was filed.

**Gates.** None ran: the brief makes this round read-only with no `cargo` command of any kind,
and it changed no code. No gate ran (0 of 0).
