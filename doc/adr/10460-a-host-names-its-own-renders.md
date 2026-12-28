# 10460 — A host names its own renders

Status: accepted. Session 3381. On ADRs 0607, 0640 and 1275.

Code: `RenderToken::of_the_host` (`crates/viewer-core/src/viewer.rs`), `crates/viewer-core/tests/a_host_s_own_token.rs`.

## Context

A host behind a pipe gets a page's marks and draws them itself. Every route that draws, stands in for or cancels a page takes a `RenderRequest`, and a request
has a `RenderToken` that only a `Viewer` could make. The confined windows therefore have drawing code of their own beside the shared one.

## Decision

`RenderToken::of_the_host(count)` makes one. Its top bit is set, and a viewer's never is: a viewer counts up from zero, one for each page it asks for. So the
two cannot be equal, and a host's token that reaches a viewer by mistake is dropped as an answer to an old question is.

The alternative was a public constructor over the whole number. The first request of a host and the first of a viewer would then both be number 0, and a
mistake in wiring would put one page's pixels on another.

The type stays opaque: no number can be read back out of it, and the C interface still never shows it.
