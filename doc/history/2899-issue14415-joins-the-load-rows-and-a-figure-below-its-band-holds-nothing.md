# 2899 — `issue14415` joins the load rows, and a `turn_path` figure below its band holds nothing

2026-12-14, `pdf-viewer-lane3`, branch `round-2899` on `main` `6b011042a`. ADR 7397. ADRs 7398 to 7404 are unused; Q2400 is unused.

- **The owner's A2358** (yes to both parts of Q2358) is ADR 7397, with an amendment line at the top of ADR 7061, which is otherwise
  unchanged. `issue14415.pdf` p1's **turn and seventh** join ADR 7061's rows under the same counts rule; its step does not, because
  no reading of it missed. A figure **below** its band holds nothing at any load, with no counts.
- **Where the rule lives.** The list of rows is prose (habit 197, `doc/HANDOVER.md`, `doc/todo/02`, `doc/verify.md`); the machine files
  hold bands and no list, and **no band moved**. The code is `turn_path`'s `Band::side` and `Tally::figure`: a figure under its floor
  prints `BELOW (holds nothing, ADR 7397)` and is not a failure, and the row's `commands` witness still fails the run.
  `tools/state.sh turn` keeps the `BELOW` lines. Test: `only_a_figure_above_its_band_is_a_failure`.
- **The two held rounds** (`round-2834-2841-held`: `0b5cd5024` and `7679b8109`) were cherry-picked onto `main` with no conflict,
  authorship unchanged, as their own commits below this round's work, to be measured. Because rows stay held below, this
  round's work merged alone and the pair stays on `round-2834-2841-held`.
- **The held rows, read as ADR 7061 and A2358 now say** (the gate's child, `main` `6b011042a`'s release binary beside the branch's, each
  under `perf stat -e instructions:u` and the walk lock, the order flipped each pair; user instructions, thousand millions, least /
  median / greatest). `commands` and `step_bytes` equal in every child. The gate's walk read loads of 29 to 182; `issue14415` and
  `issue12841_reduced` were not judged at them, so neither joined a verdict.
  - Type 3 tiling `seventh` and `step` (listed rows): 2 children an arm, `main` 1091.245 / 1093.223, branch 1093.037 / 1094.067;
    each branch child within 0.2 % of `main`'s mean, `step_bytes` 1 221 643. **Released.**
  - ISO p101 `seventh` (not a listed figure, so it holds whatever the counts say): `main` 11.148 / 12.611 / 13.980 and branch
    11.768 / 13.144 / 13.764 over 6 pairs (ratios 1.056 / 1.042); over 12 more, 10.119 / 13.005 / 13.896 and 10.738 / 12.342 /
    13.517 (1.061 / 0.949). The median swings across 1.0 either way; the least is above 3 % in both. **Held**, by the letter.
  - `issue19802` turn and seventh (not listed) and step (listed): `main` 8.969 / 10.364 / 11.473 and branch 9.645 / 10.332 / 11.430
    over 6 pairs (1.075 / 0.997); over 12 more, 9.778 / 11.098 / 12.198 and 10.283 / 11.477 / 12.418 (1.052 / 1.034). **Held.**
  - The branch's sources differ from `main`'s in the pipeline slots of `raster-gpu`, so a held count is read by symbol before the
    merge; this round did not (callgrind of the turn child is the next step).
- **Bands not retaken**: the machine never read under ten (29 to 182). `launch_path` peak `PDF20_AN001-BPC` 6.047 MiB in 0.0 .. 6.500.
- **Left**: the symbol-level read of ISO p101 and `issue19802`; a quiet retake of `issue12841_reduced`'s bands.

**Gates.** `final.sh` on the source (stamps equal at its start and end): fmt 0, clippy `-D warnings --all-targets` 0, worker bins 0,
Windows lint 0, nextest 0 (1556 passed, 16 skipped), audit-diff 0 (0 failed, 0 expected), launch_path 0, fuzz 0, programs 0. doc 101 in
`final.sh` (a private target directory on another path broke viewer-qt's moc include path) and 0 rerun in the sibling directory.
turn_path **101**: six figures outside at loads of 29 to 95 (ISO p101 seventh, `issue19802` turn, seventh and step, Type 3 seventh and
step), read above. conf 100 on this record's missing paragraph, rerun alone on the record as 0.
