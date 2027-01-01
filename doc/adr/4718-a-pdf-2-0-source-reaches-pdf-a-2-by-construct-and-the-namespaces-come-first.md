# 4718 — A PDF 2.0 source reaches PDF/A-2 construct by construct, and the namespaces come first

Superseded in part by ADR 11581 (a key nothing restates is kept at a loss).
Session 2561. Status: **accepted**; the survey is ADR 4773, the first decision ADR 4774 and the
second ADR 4775, built in session 2571; the third is not built. Context: ISO 19005-2 sections 5.1 and
6.1.2; ISO 32000-2 §7.2.2's version, §14.7.4, §14.8.6 and Annexes I, L and M; ISO/TS 32005:2023
clauses 5.2 to 5.4; `doc/pdf-a-conversion-limits.md` section 6; ADRs 2692, 3748; record 2547;
the owner's "elegant remedy first, else a stated loss".

## Context

`version_for` refuses every source stating PDF 2.0 or later at a PDF/A-2 target, with the sentence
"this converter translates none of them". On the PDF/UA samples that is the largest refusal at each
PDF/A-2 level: 51 of 97 at 2b. Section 6 of `doc/pdf-a-conversion-limits.md` says why: section 6.1.2
admits only a `%PDF-1.n` header, and section 5.1 asks the file to meet ISO 32000-1, so every
construct PDF 2.0 added is either restated in ISO 32000-1's terms or is a loss.

## What the inputs hold

A census (a Python walk, run once for this decision, from the trailer typed by the Arlington
model's `Link` column, counting keys and names whose `SinceVersion` is 2.0) over the 138 PDF 2.0
samples found:

| construct | files |
|---|---|
| `StructTreeRoot /Namespaces`, the namespace dictionaries (`/Type`, `/NS`) | 136 |
| `/NS` on structure elements | 135 |
| a catalog `/Version` (2.0 in 10, 1.6 in 11) | 21 |
| a namespace's `/RoleMapNS` | 5 |
| a structure type ISO 32000-1 does not define and `/RoleMap` does not map (`Math`, `Q`) | 2 each |

No other key or name PDF 2.0 introduced appears in any of them, and two of the 138 hold none at
all. So the order the brief asks for, by refusal count, is: the header and `/Version` first, the
namespace machinery second, the 2.0-only structure types third; nothing else is asked of this
corpus.

## Decision, per construct

1. **The header and the catalog's `/Version`.** Where nothing else in the file is PDF 2.0's, the
   file is an ISO 32000-1 file with a 2.0 header, and writing `%PDF-1.7` (and dropping a `/Version`
   past 1.7) is ADR 3748's restatement: section 5.1 says the version number is not used in judging
   conformance, and Annex I.2's "should never be changed to an older version" is a *should* that a
   part-2 output has no other header to honour. The source header is kept in `xmpMM:History` and
   the report as ADR 2692 keeps one.
2. **The namespace machinery.** ISO 32000-1 defines no `/Namespaces` and no `/NS`, and does not
   forbid a key it does not define, so the keys themselves need not go; what changes is the
   reading of `/S`, which a 1.7 reader takes in the default namespace (§14.8.6.1). Where every
   element is in the PDF 1.7 namespace, or in the PDF 2.0 namespace with a type TS 32005 clause 5.3
   calls common to both, the 1.7 reading names the same element, and the lowering is a
   restatement. An element whose type is solely the 2.0 namespace's (Annex M's list) is restated
   only through a mapping the document itself states (its namespace's `/RoleMapNS` to a 1.7 type,
   written into `/RoleMap`), never through one this program picks.
3. **A type no mapping in the file reaches** (`Math`, `Q` here). At 2b and 2u the structure's types
   are not a requirement, and the element is named in the report with the meaning a 1.7 reader
   loses; at 2a, section 6.7.3.4's mapping to a standard type cannot be met from the file, and the
   target is refused by name.
4. **Anything else PDF 2.0 introduced** stays refused, naming the construct rather than the
   version, until a round reads it against ISO 32000-1.

## The prerequisite, and why nothing is built in this session

Steps 1 and 2 rest on one statement the converter cannot yet make: *nothing else in this file is
PDF 2.0's*. The census made it in Python; the converter needs it from the Arlington tables
`pdf-spec` already compiles, as a typed walk from the trailer that reports every key or name
past ISO 32000-1 — a survey of its own, in `pdf-archive`, that `version_for` asks instead of the
header. Building the restatement without it would write `%PDF-1.7` over whatever the survey would
have found. The order left is: the survey, then step 1 with its fixture, then step 2, then 3.
