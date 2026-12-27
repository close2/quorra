# 10618 — A save is numbered by the process that writes its file, and the number is as long as it needs to be

Status: accepted. Session 3416. Review 3419's C02. Builds on ADR 10548. ISO 32000-2 §7.5.6.

Code: `crates/viewer-confined/src/saves_named.rs`; `protocol/wire.rs` (`Writer::save`, `Reader::save`); `protocol.rs`
(`PDFVCF42`); `crates/viewer-core/src/saves.rs` (`SaveNumber::fresh`); `crates/viewer-host/src/open_file.rs`.

## Context

Every process counts its saves from 1. Where a sandboxed worker dies and another takes its place, the second one's first
save has the number of the first one's. The word that a save is on disk names the number and takes the unsaved mark off.
A word still in the queue when the worker died could so be taken for a save whose bytes are in no file.

The number also cost eight bytes in each message that carries it, for a value that is nearly always below 128. That put
the bytes of a save over the band `doc/checks/confined-path.toml` holds them to.

## Decision

**The window's own process numbers each save as it arrives**, by one count that runs for the life of the process.
`Confined` holds, for each of the last sixteen, its number and the worker's, and puts the worker's back in the
`Written` that goes down. So a number names one save, whichever worker made it; a dead worker's names none of the new
one's, and goes down as 0, which no save has. A worker that gives one number twice, or one it made up, has made that many
saves of the window's, and none can stand for another.

**The word for a dead worker's save also leaves the queue with that worker**, as the answers to its questions do. The
list of kept changes tells the new worker of the file by `OnDisk`.

**The number crosses in groups of seven bits**, lowest first, the top bit of a byte saying that another follows. A number
has one spelling: one with an empty last group, one past what 64 bits hold, and one that does not end within ten bytes
are refused by name.

## Refused

- **The worker told where to begin its count.** It is the untrusted side, and could begin where it liked.
- **The band moved.** The bytes were not needed.
