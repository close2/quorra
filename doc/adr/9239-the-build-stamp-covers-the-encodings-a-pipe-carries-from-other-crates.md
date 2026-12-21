# 9239 — The build stamp covers the encodings a pipe carries from other crates

Session 3130. Status: **accepted, built** (`confined-transport/build_stamp.rs`: `stamp`, a file
root, `pdf-font/src/provider.rs` among the transport's roots; `pdf-script-worker/build.rs` and
`viewer-confined/build.rs` naming `pdf-script/src/wire.rs`; `confined-transport/tests/
build_stamp.rs`). Context: review 2466-B07; ADR 4123, ADR 5829, ADR 0458.

## The question

A confined protocol's greeting carries a hash of the sources on both ends of its pipe, so a worker
built from another tree is refused before any frame. The hash read the crate's own `src` and the
transport's. Two encodings that the pipes carry whole live elsewhere: `pdf_script::wire`, which the
script worker and the viewer's script calls encode and decode with, and `pdf_font::provider`'s
face request, which the transport's framing carries on every pipe. An edit to either changed the
wire and left the stamp where it was.

## The decision

- **The boundary is the encoder, as ADR 4123 drew it.** A type a protocol carries reaches the wire
  only through an edit to its encoder, so what the stamp must read is every file that holds an
  encoder or a decoder of a carried message — wherever it lives — and not the crates whose types
  those encoders name.
- **`pdf-font/src/provider.rs` is a transport root.** The framing under every protocol carries its
  face request, so every stamp reads it.
- **A file can be a root.** `emit_with`'s entries ending in `.rs` name one file of another crate,
  and `pdf-script/src/wire.rs` is named by the two crates whose pipes carry it. A named file that
  is not there fails the build rather than stamping nothing.
- **Held by a test.** `stamp` returns the hash beside the roots it read, and the test builds a
  scratch crates' directory: the provider moves every stamp, the wire moves its carriers' alone,
  and the rest of either crate moves neither.

## What it costs

Every confined stamp changes once, and an edit to the provider or the wire rebuilds the workers
beside the host, which was already the price of an edit to the transport.
