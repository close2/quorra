# 9497 — The multimedia version this processor fully supports is 1.1

Status: accepted. Session 3162. Answers review 2339's U05. Clauses: ISO 32000-2 §13.2.3.1 (Table 279
`/P`), §13.4.

## Context

Table 279's `/P`: "If this entry is present and non-empty, the version of multimedia constructs
fully supported by the interactive PDF processor shall be within the specified range in order for
this object to be viable." The criterion was always unmet, on the premise that the §13.2.5 row was
partial. Every §13.2 row is implemented; the premise was false and the verdict had no reason left.

## Decision

The version is the last before the first clause 13 construct this program does not fully support.
§13.4's movies arrive with PDF 1.2 and are partial on the magnitude of Table 307's `/Rate`, so it is
1.1 (`pdf_model::media::MULTIMEDIA_FULLY_SUPPORTED`). `/P` is judged as a range: met where its
minimum is at most 1.1 and any maximum at least 1.1. A value that is not one or two version names is
§13.2.2's unrecognised value, non-viable in MH and read past in BE. The reason names §13.4.

## Consequences

A rendition stating `/P [/1.5]` stays non-viable, now for a reason that holds. Completing §13.4's
`/Rate` raises the version only to 1.3, because §13.5 (PDF 1.4) and §13.6 (PDF 1.6) stand on
`CLAUDE.md`'s clause 13 exclusion; the constant's comment says so.
