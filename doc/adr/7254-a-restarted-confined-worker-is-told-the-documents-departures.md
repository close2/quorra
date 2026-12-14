# 7254 — A restarted confined worker is told the document's departures

Session 2881. Status: **accepted**, built in `crates/viewer-ui/src/bin/quorra-confined.rs`
(`Host::carried_departures`), `quorra-confined/worker.rs` (`Host::died`) and `quorra-confined/events.rs`
(`Event::Opened`). Context: ADR 7221, whose last paragraph left this unbuilt; ADR 1145; `CLAUDE.md` principle 3, *A
document's restrictions are the reader's to set*.

A worker that crashes is started again for the same document (`Host::reopen`), and that document's `Opened` set the
card's document scope back to none, as for a document newly opened. But a restart reopens the reader's document; it
does not open another, and levels the reader chose for it should not vanish because the worker died. So `died`, on
the restart arm, keeps the departures, and the `Opened` that follows takes them back and sends them to the new worker
as `Command::Restrict(RestrictionScope::Document(..))`. They are sent at `Opened` rather than after the reopen's
`Command::Open` because an encrypted document opens only once its password is answered again, and a restriction sent
before that names no document. Any later `Opened` opens at the window's levels, as before.
