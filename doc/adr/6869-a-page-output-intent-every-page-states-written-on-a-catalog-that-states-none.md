# 6869 — A page output intent every page states, written on a catalog that states none

Superseded in part by ADR 11581 (what is not restated is kept at a loss).
Session 2833. Status: **accepted**. Context: ADRs 4718, 4774, 4814 (the pattern: a producer's
statement restated where a PDF 1.7 reader reads it), 6853 (which read the eight sources and left
this). Clauses: ISO 32000-2 §14.11.5 and Table 31's `/OutputIntents` "(PDF 2.0)"; ISO 19005-2
sections 5.1, 6.1.2 and 6.2.3 (paraphrased, ADR 0187). Code: `crates/pdf-archive-convert/src/lowering.rs`
(`LiftedIntents`, `catalog_as_lowered`), `src/rewrite/catalogue.rs` (`state_the_pages_intents`,
`take_off_the_pages_intents`), `Rewrite::OutputIntentsFromPages`. Tests: two in
`crates/pdf-archive-convert/tests/archive.rs`.

## Context

ISO 19005-2 knows the catalog's `/OutputIntents` only; ISO 32000-1 has no page entry. A PDF 2.0
source whose page states one was refused at part 2 by `file-structure/file-header`. §14.11.5 says
which intent a page is read under:

> If a PDF processor chooses to respect output intents, then when processing a page that has an
> associated (page-level) output intent, that page-level output intent shall be used.

## Decision

1. **Where every page states the same array and the catalog states none, the catalog states it, and
   the pages' key is taken off.** Every page is read under the same intents either way, so the
   producer's statement is moved, not invented. Arrays are compared as written, entry by entry.
2. **Otherwise the key stays refused, and the report says why:** the catalog states its own (it
   would then govern the page), a page states none (it would gain one), the pages differ, or a page
   is no object of its own.
3. **The intent the conversion prepares reads the lifted array as the catalog's own** (the profile it
   names is the one a new entry must name, section 6.2.3), and a lifted PDF/A entry naming that
   profile already is the PDF/A entry: no second one is appended.

## Consequences

Seven of the eight sources reach the lift (one catalog-less fixture states an empty array, lifted
as stated); `PDF 2.0 with page level output intent` keeps its refusal, its catalog stating an
intent of its own. Whether each is then written depends on its other rows.
