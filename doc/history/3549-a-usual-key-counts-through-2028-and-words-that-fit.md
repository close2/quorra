# 3549 — A signature with the usual key: what the standard lets count through 2028, and words that fit

2027-01-01, `pdf-viewer-lane7`, `round-3549`, from 30c59ff3d. `doc/questions/Q3016` is open; its option 1 is built as recommended, in [ADR 11615](../adr/11615-a-usual-key-counts-until-its-certificate-ends-and-a-method-that-ran-out-is-told-from-a-broken-one.md).

- **An RSA key of 1 900 to 2 999 bits counts while its certificate does**, where that was issued by the end of 2026 and ends by the end of 2028 (ETSI TS 119 312 V2.1.1 clause 8.4, under Table 6). One place decides it, `Assessment::withholding`. Every other certificate, a key
  without one, and Table 7's DSA keys stand as they stood. The assessment beside the signature is the same.
- **A method that only ran out has words of its own**: *Nothing proves that it was signed before its method ran out.* The tables tell it from one nobody should use: a row whose end date is past against no row at all. MD5, SHA-1 and short keys keep their words, also where the key ran out besides.
- **A made file for it**, `certificate-until-2028.pdf`, with its root. `generate.py` now leaves a file that is there alone, so that one more does not make the others anew.
- **The drive's `errand-without-its-past-mouse` was wrong in three windows, and not for a menu.** The clean copy's dialogue has two more ticks since the eighth train, so its button stands lower and the press at the old place ticked *Smaller pictures*; Enter then
  did what the button should have, and none was left for the place. The button is asked where it is, by the drive's own `asked`, as is the one of *Take Out What Is Marked*. `quorra` publishes no button, so its place is measured anew.
  `errand-yesterday-mouse` in `quorra` was wrong by the same cause, one more row over *Open*, and is mended with it. The steps that press the same two menus, *with-a-password*, still find their rows.
- **The Windows check states none of these sentences**: its two signed files opened with a root are asked about withdrawal first, and the others are opened without one. Nothing was changed there.

The signature walk's stages 3 and 5 and the whole walk were read again against the files and stamped; stage 5 says the two new things.

**Gates.** `cargo fmt --check`, clippy with `-D warnings` over `pdf-signature`, `viewer-core` and `viewer-host`, rustdoc with `-D warnings` over the same, and the Windows lint: exit 0. `pdf-signature` and `viewer-host` whole: 2297 run, 2297 passed;
`viewer-core`'s tests on signatures: 68 run, 68 passed. After these only comments changed in Rust, and fmt, clippy, `pdf-signature`'s rustdoc and its 165 tests on verdicts ran again: exit 0. Conformance without its records: 610 run, 610 passed; its records alone after this
paragraph. The drive on software Vulkan, with the eighth train's release programs: the errands on the two dialogues and on the remembered files in three windows, 30 works, 0 wrong, from a shortened copy of the script; then `errands` whole in `quorra`, 43 works, 0 wrong,
6 not offered. `errands` whole was not run again in `quorra-gtk` and `quorra-qt`, and nothing was run on Windows.
