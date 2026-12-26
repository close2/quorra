# 10315 — A value entered again as it stands is no change

Status: accepted, 2026-12-26. Context: ISO 32000-2 Table 232; ADR 10052. Tests: `crates/pdf-model/tests/script_corpus.rs`,
`crates/pdf-script/tests/script_corpus.rs`.

## The question

Both held script walks were red since commit `1147239d5`. They enter every scripted field's own value again, commit it, and hold what the document
displays then. Four documents display something else, and the engine is handed two runs fewer: 21164 against a floor of 21166.

In all four a field's own value is longer than the field's `MaxLen`:

| Document | `MaxLen` | the file's value | displayed before | displayed now |
|---|---|---|---|---|
| `PDFBOX-4399-2.pdf`, `PDFBOX-4496-0.pdf` | 9 | `100'000.00` | `100'000.0` | `100'000.00` |
| `poppler-95371-1.pdf` | 0 | `123-456-7890` | nothing | `(123) 456-7890` |
| `poppler-95391-0.pdf` | 0 | `1234567890` | nothing | `1,234,567,890.00` |

## Decision

What is displayed now is right. Table 232 bounds what a field takes, and ADR 10052 reads that as a bound on what is *entered*. Entering a value as it
stands enters nothing, so nothing is cut from it. Before, opening a field and leaving it destroyed a digit or the whole number.

The four held lines take the new values. The two runs that are gone are one in each of the first two documents, where the value no longer
changes. The floor goes from 21166 to 21164. No other document's count moved, and no throw or refusal did.
