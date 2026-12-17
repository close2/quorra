# 8367 — Revocation fetches are deduplicated, and sixteen at most a request

Session 3020. Status: **accepted**, built in `crates/viewer-host/src/revocation_fetch.rs` (`MOST_REVOCATION_FETCHES`,
`RevocationLocations`), its two windows (`native_window/requests.rs`, `quorra/dispatch.rs`) and `viewer-ffi`'s
`Session::revocation_locations`. Answers review 2468's S04. Test: `viewer-host`
`revocation_fetch::tests::every_location_is_fetched_once_and_at_most_sixteen_at_a_time`.

## Context

`revocation_locations` flattened every wanted certificate's locations, so two signatures under one authority fetched
its list twice, and the count had no bound: locations come from the document's certificates and from indirect lists
whose signer nothing validated (ADR 4247), and each is a thread allowed 64 MiB and a minute (ADR 4202). Principle 3
asks for explicit budgets against what a document can make the program spend.

## Decision

Each location is fetched once, in the order the certificates name them. One request fetches at most 16: four
certificates of a path asking at four locations each, past what an end-entity certificate, an intermediate or two and
their lists' signers name; at 64 MiB each it is 1 GiB at the very most. The count past the bound is said — in the
question at the `ask` level, and beside the fetch at `warn` and `send` — never dropped unsaid. `viewer-ffi` hands a C
host the same bounded list.

## Consequences

- A status the first sixteen answer is no longer asked, so a second request reaches the locations after them; a
  location that never answers keeps its place at the front.
- The bound is a count of locations, not of servers: sixteen locations on one host are sixteen fetches.
