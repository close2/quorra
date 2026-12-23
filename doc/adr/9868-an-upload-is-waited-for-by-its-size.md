# 9868 — An upload is waited for by its size and its progress, and a stop ends it

Status: accepted. Session 3244. Extends ADR 9681. Queue line 3205-S02.

## Context

One limit of a minute covered a whole IPP exchange, the upload with it. A printer with a small memory takes a long job no
faster than it prints it, and a slow network takes a large one no faster than it can. Such a job was cut off after a
minute, said to have failed, and could not be printed on this route at all.

## Decision

- Every step but the upload has the minute to itself: finding the printer, connecting, the head, and each half of the
  answer. There is no limit on the whole.
- The upload may stand still for five minutes, which is time for a person to fill a tray or clear a jam.
- The upload as a whole has those five minutes and a second more for every 32 KiB. That is two megabytes a minute,
  slower than a printer prints a page of that size, and ends one that takes a byte now and then. The three numbers are
  choices: no standard states any.
- A stop pressed during the upload ends it within a twentieth of a second, also where the printer has stopped reading.
  The request is then incomplete, which RFC 9112 section 8 says of a chunked message without its last chunk, so there is
  no job to cancel, and the last word is that nothing was sent. A stop after the whole request has gone is ADR 9681's.

`ureq` hands a write to the system and is back when the last byte is taken, or when the whole upload's limit has passed.
So the connection is this program's own, `print_submission::wire`, under `ureq`'s HTTP and TLS and beside its proxy: it
writes what the printer takes now, waits a moment where that is nothing, and looks for the stop and at both limits. The
system's own time limit on a write is not used, because after one has passed Windows does not say how much was taken.

## Consequences

`ureq` calls the traits this connection implements unversioned, so a minor release may change them. The compiler says so.

A stop pressed while the printer is being looked for or connected to is still read only when that step is over, a minute
at the most.

The limits are tested by a clock and a socket of the tests' own, so no test of them depends on the machine's load.
