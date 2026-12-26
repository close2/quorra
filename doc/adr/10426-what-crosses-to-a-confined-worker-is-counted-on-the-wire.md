# 10426 — What crosses to a confined worker is counted on the wire

Status: accepted. Session 3377. Round 3 of the way to a window that reads every file in the sandbox (`doc/questions/A1128`, `Q2871`). ADR 10427 is
how the worker's work is counted, ADR 10428 the gestures and their bands.

Code: `Traffic` (`crates/confined-transport/src/traffic.rs`), `Host::traffic` (`crates/confined-transport/src/host.rs`), `Confined::traffic`
(`crates/viewer-confined/src/lib.rs`).

## Context

Every window is to read its document through a confined worker, and no gate held what that costs. A change that added a question to
every turn, or sent a page twice, would have gone in unseen. ADR 4301 measured a round trip that changes nothing at 0.14 to 0.40 ms
under load: one for an event is nothing, thirty are a dropped frame. A clock on a shared machine cannot hold that. A count can.

## Decision

**`confined_transport::Host` counts each frame as it writes or reads it**, because it is the one place every confined worker's frames
pass. A round trip is a *wait*: a frame read after one was written. Several commands sent together are one (ADR 4301), and a notice the
worker sends inside a wait adds none. Bytes are whole frames, header and payload.

**It is always on.** It is a few integer additions beside a frame's system calls, with no clock, lock or allocation. A count behind a switch
would describe a program nobody runs, and would cost a branch in the same place.

**It is read, never sent.** The frames are unchanged, so the wire's greeting does not move.

## What it leaves out

A descriptor passed beside a header, and the marks a stream's ring carries (`confined_transport::ring`), are no bytes of a frame. A
document on disk crosses as its descriptor, so an open's bytes do not grow with the file.
