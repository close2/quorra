# 9143 — An `ipps` printer is reached over the host's one TLS, after the URL check

Session 3118. Status: **accepted, built** (`viewer-host`'s `print_submission.rs`: `Printer::at`
admitting `ipps`, `SubmissionError::Unchecked`, `send`'s TLS; `submit.rs`: `machine_roots`,
`tls_config`, which `submit`'s own agent now builds through). `doc/todo/76` row 9's second remaining
item. Context: ADRs 1291, 1327, 3911, 6277; `doc/questions/A130`; RFC 7472; `CLAUDE.md` principle
3's TLS exception.

## The question

ADR 3911 refused `ipps://` by name. A TLS submission comes under principle 3's one named exception
(`ring`, under `rustls`, in the unconfined host), and the owner's condition on that exception is that
the host is checked before it enters the TLS stack (A130, ADR 1327). What has to hold before a print
may go over TLS?

## The decision

1. **The address is checked as a submit-form action's URL is checked.** `Printer::at` runs
   `submit::check_url` on an `ipps` address before anything of it is built, and a failure is
   `SubmissionError::Unchecked`, naming the check. `ipp` and `http` addresses are unchanged: they
   reach no TLS stack.
2. **One TLS stack, configured in one place.** `submit::tls_config` is the configuration a
   submission's agent already used (`rustls` over `ring`, the roots given and no others), and
   `submit::machine_roots` reads this machine's trust store when a connection is about to be made,
   never at launch. The print's agent keeps its own rules: no redirect followed, the answer bounded
   (ADR 6277), one exchange in at most a minute.
3. **RFC 7472 section 4's mapping.** `ipps://host/path` is reached at `https://host:631/path` (631
   being the scheme's default port), and the request's `printer-uri` stays the `ipps` address.
4. **The address is still the host's.** A printer is named by a person's dialogue or this machine's
   print system and never by a document, so A1755's reserved-address question does not arise, as for
   the `ipp` route.

## What it costs

The trust store is read once for each IPP exchange over TLS (three in a job). That is the price
`submit` pays for each submission, and the job is an act a person asked for, off every launch path.

## Tests

On a loopback TLS endpoint under a test-only authority (`tests/fixtures/ipps`): a job reaches the
printer inside the TLS connection and its `job-id` comes back; a certificate this machine does not
trust ends the handshake with nothing sent; an `ipps` address with user information, a character no
host name holds or an empty label is refused by the check's name.
