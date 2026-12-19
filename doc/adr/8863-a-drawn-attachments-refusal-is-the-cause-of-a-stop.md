# 8863 — A drawn attachment's own refusal is the cause of a stop

Status: accepted. Session 3083. Extends ADR 6653's construction (a refusal carries the error that caused it) to
ADR 2536's drawn attachments. Built in `crates/pdf-archive-convert/src/decision/cause.rs`
(`Cause::EmbeddedFileNotDrawn`) and `src/prepare/appended_pages.rs` (`NoPage::NotDrawn`). Clauses: ISO 19005-2 section
6.8 and ISO 19005-4 section 6.9 (paraphrased).

## Context

A PDF attachment a `preserve` row draws is converted to the outer target by `derived::convert`, one level deep, and an
image is decoded by `drawn::image`. When either fails, the failure is a sentence: for a PDF, every inner refusal with
its own sentence (ADR 3517); for an image, the decoder's error. Under `discard` that sentence named the removed file.
Under `stop` it was dropped, and the refusal said only that some file could not be laid out — the inner PDF's
signature, its undescribed schema property or its tagged structure, each a different next step, was swallowed.

## Decision

Under `stop` a file the drawing refused refuses the row with `Because::NotBuiltYetFrom`: the sentence says a PDF or an
image this reader tried to draw was not drawn, and the cause is the drawing's own refusal, carried whole as
`Cause::EmbeddedFileNotDrawn`. The cause is a sentence and not a typed error because the inner conversion's refusals
are already a report of many refusals, composed by ADR 3517; restating them as one error type would claim a structure
they do not have.

## Consequences

The report prints `stopped on` and the inner refusal under the row. Across the corpora, `issue18030` at part 4 (an
inner `/Trapped` name), the 3D portfolio (an inner extension schema at 2b, an action at 4), `48.rcpt.pdf` (a signature)
and two tagged documents now say why. The variant is new in a `#[non_exhaustive]` public enum.
