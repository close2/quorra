# 3546 — Two tests that ended with the year, and a step of the drive

2027-01-01, `pdf-viewer-lane7`, `round-3546`, from 89f37504d. The question: two window tests that passed on 31 December fail since midnight; is it the program or the tests?

- **The tests' file.** ETSI TS 119 312 V2.1.1 clause 8.4, Table 6, phases out an RSA modulus of 1 900 to 2 999 bits with 31 December 2026, and by [ADR 4011](../adr/4011-a-suite-ts-119-312-no-longer-admits-withholds-the-word-by-default.md)
  a signature whose method had ended by its best signature time is not confirmed. `kept_revocation` was signed with 2 048 bits and has no time stamp. The line said so, and no longer from when the issuer's answer is, which it says only where who signed is settled.
  The file made again with 3 072 bits is round 3543's commit, taken over.
- **That file ends earlier than its list.** With the clock nine years on, both tests fail again: Tables 2 and 4 phase out its padding after 2034. Its `README.md` now has each day, and that of `fetched_revocation_loopback` the day its certificates end, 28 November 2036.
- **The drive had the same fault**: step `34-trust-anchors` signs its file anew with 2 048 bits and was wrong in three windows in the eighth train's drive. Its keys now have 3 072 bits.
- **No other test of these five crates hangs on the day** for the next eight years: those on signatures, revocation, trust and remembered files were run today, and with the clock of the test's process 1, 9, 15 and 30 years on, set by a small library loaded before it.
  Nine years on the two above fail, and from fifteen on the three that use `fetched_revocation_loopback` besides.

**What a person reads since today** over 2 048-bit RSA whose signer is vouched for and not withdrawn, from `the_answer_over_each_changed_file` with its clock on 2 January 2027: without a time stamp *Unchanged since it was signed. The signature is made with a method that is not
held to be safe any more.*, or *Who signed cannot be confirmed.* behind what was changed; with a time stamp of 2026 what it read before. Whether that is what the standards ask is in the round's report, for a question to the owner. Nothing of the program was changed.

Not done: the Windows check was not run on Windows.

**Gates.** `cargo fmt --check` and clippy with `-D warnings` over `viewer-ffi` and `viewer-ui`: exit 0. The tests on signatures, revocation, trust and remembered files of `pdf-signature`, `viewer-core`, `viewer-host`, `viewer-ffi` and `viewer-ui`:
1702 run, 1702 passed, today and with the clock a year on; the C program's test on a fetched policy was run a year on only, alone, and passed. The drive's `reader_words` in `quorra` on software Vulkan: 4 works, 0 wrong; `quorra-gtk` and `quorra-qt`
were not driven again. Conformance without its records: 610 run, 610 passed; its records alone after this paragraph. No walk, no clock and no Windows lint was run: no Rust but one sentence in each of two tests changed.
