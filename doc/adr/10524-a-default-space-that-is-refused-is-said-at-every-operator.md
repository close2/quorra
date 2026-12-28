# 10524 — A default colour space that is refused is said at every operator that asks for it

Status: accepted. Session 3396. Finding 3394-C03. ISO 32000-2 §8.6.5.6 and §8.6.8. Extends
[ADR 10474](10474-a-refused-ink-space-is-drawn-by-its-inks.md).

Code: `Interpreter::device_space` (`crates/pdf-model/src/content/colour.rs`), `measured_marks`
(`crates/pdf-transform/src/redact/type3.rs`).

## Context

`0.4 g` and `/DeviceGray cs 0.4 sc` select the same space, and §8.6.5.6 has `/DefaultGray` stand in for it in both. Where that default
could not be used the page was told at `cs` and not at `g`, `rg` or `k`, which are what nearly every file writes.

## Decision

**The six operators say what `cs` says, under the family's name**, so a page that does both says it once.

**A redaction measures a glyph whose colour could not be read.** It refused a glyph on any report, since a part left undrawn is a part left
unmeasured. A colour that was not read is drawn in another, in the same place, so that report no longer counts. Without this the
decision above would have had the redaction refuse pages that it redacted before.

## What it costs

An empty list on the stack at each of the six operators. In a file whose default is refused, the default is read again at each of them, as
it was before, and its sentence is put into a set.
