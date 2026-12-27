# 3417 — What a document says is written within the bounds instead of stopping it

2026-12-27, `pdf-viewer-lane5`, on `3afdaa469`. ADRs 10626 to 10631.

- **A character counted on to** past the end of a `bfrange` is written under a loss of its own, by one function for every way text goes into an archive (ADR 10626, A2839).
- **The envelope** holds three more kinds of file (ADR 10627, A2783). A bound of this program is said to be one and gets none.
- **Names, strings and numbers** past PDF/A-2's bounds are written within them, in objects and in content (ADR 10628, 3239-M09). No shipped profile takes `name-cut` or `string-cut`.
- **Nesting** past 28 levels is painted from form XObjects, and nothing is lost (ADR 10629, 3239-M10).
- **One ink defined two ways** keeps both under two names, compared in one pass (ADR 10630, 3239-M08, 3219-C12). `All` and `None` are given one definition: §8.6.6.4 has every processor ignore it.
- **A character identifier past 65 535** goes with the font drawn again (ADR 10631). **Not built**, and said there: the `CMap` without the ranges nobody shows, and a `DeviceN` space of more than 32 inks painted in its alternate colours.
- **Found on the way.** A rewrite that names something in the history has to be in the list that has the packet written; only the tests that read the packet out of the file saw it.

**Documents whose outcome moves**, against round 3345's run of the same walk: refused before, converted now by `as-shown` and by every profile whose grants reach the rule. None goes the other way.

- ADR 10628, numbers: 020747, 027613, 150277, 219789, 507676, `auth-event-ef-open`, `issue3928`, `poppler-67295-0`, veraPDF 6-1-13-t01-fail-a and -c; in content, 040669 and 492484. `no-data-loss` still refuses `issue3928`, `poppler-67295-0`, 040669 and 492484, now for `number-clamped`, which a person may grant.
- ADR 10628, names and strings: `issue6151`, 6-1-13-t03-fail-a and -d, 6-1-13-t04-fail-a and -b. `bug854315` and `issue17069` stay refused, for a signature's value.
- ADR 10628, names in no UTF-8: `issue2128r`, `issue3521`, `issue5010`, 6-1-8-t01-fail-a and -b, part 4's 6-1-7-t01-fail-a to -e.
- ADR 10630: `bug1721218_reduced`, `issue6127`, 6-2-4-4-t03-fail-a to -d. ADR 10631: 6-1-13-t08-fail-b, 6-1-13-t10-fail-a.

**For the merge.** Fourteen files conflict with train AA at `40aea24ea` (round 3409): `redrawn/written.rs`, `to_unicode.rs` and its `beside_encoding.rs`, `said.rs` and `unknown.rs`, the ledger, the seven profiles and `stamps.tsv`.

- A row 3409 gives `unknown-character` takes `counted-character` beside it, in `CONDITIONAL`, in `UnknownByRow::at` and in the profiles.
- `map_beside` keeps 3409's answer for a map not read whole, its `said` (once `bases_left_out`) and its `chain::Stated`, and takes this round's `Counting`; every map is written through `gathered`.
- `NamedSpace::told` is an `Option<Arc<[Told]>>` there; nothing here reads it. `judgement.named` holds the source's numbers over a file written whole (3434-C01, a later round's); `limits.rs`, `nesting.rs` and `inks.rs` read the objects themselves.

**Gates.** On the final source, but for two test files mended after the run and run again by themselves. Thirty-eight crates' tests: 15398 run, 5 failed. One was this round's, `pdf-syntax`'s `a_list_is_not_tried_against_entries_of_any_length`, which held the refusal to its former kind; it passes now (41 of 41). One was `records`, waiting for this paragraph; it still fails for seven older records. Three are the base's: `repair_census` (`document/encryption.rs:296`), `xfa_form_boundary` and the stale teaching stages.
fmt, the workers' build, `engine` and fuzz 0. clippy, the Windows lint and doc 101, the base's, in `redact.rs`, `viewer-confined`, `pdf-signature`, `viewer-ui` and `viewer-gtk`; the converter is clean under both lints.
Fifteen corpus walks: 14 exit 0. `archive_corpus` 101, because its census took a `/Widths` integer past 32 bits, written as the real of its value, for a width rewritten; it compares the numbers now, and that test alone exits 0.
Counted rows: `turn_path` 101 on `find_page` 15.72 and `named_space` 34459.48; `launch_path` 101 on the first frame of 2 documents, 10267.4 and 32235.2 thousand instructions. The base measured 34459.6, 10265.7 and 32229.9. No band moved, no clock row run. Not run: the walks `tools/batch.sh gates --list` names for the lock file alone.
