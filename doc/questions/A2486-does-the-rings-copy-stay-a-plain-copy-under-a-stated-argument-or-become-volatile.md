Status: complete
Given: 2026-12-16, in conversation — transcribed by the round
Owes: replace copy_nonoverlapping in inherited_descriptors::shared_mapping::Reader::copy_out with relaxed AtomicU64 word loads (plus AtomicU8 tail), write an ADR beside ADR 3515, and measure ring throughput before and after

> Q2486: your recommendation

Reading: Change — replace `std::ptr::copy_nonoverlapping` in `Reader::copy_out` with relaxed `AtomicU64` word loads (and an `AtomicU8` tail) to eliminate abstract-machine data-race UB on the trust boundary where the host reads memory writable by an untrusted worker process, with a new ADR beside `ADR 3515` and a before/after ring throughput measurement.
