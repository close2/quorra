# 3543 — *Make Smaller…*, the window, first of two

2027-01-01, `pdf-viewer-lane4`, `round-3543`, on 586e97b13. The design is ADR 11056, points 1 to 3, 5, 6 and 8.

- **One reader for all windows.** `quorra-transform optimize` says what a window draws one thing a line ([ADR 11585](../adr/11585-what-a-smaller-file-came-to-is-told-in-lines.md)), and `viewer_host::smaller` runs it confined, keeps
  the files that come back and says at any moment what the dialogue shows ([ADR 11586](../adr/11586-a-smaller-copy-is-made-before-it-is-chosen.md)). The window is never held, and the file that was made for a size is the one that is saved.
- **Three windows draw it**, GTK, Qt and `quorra`'s own ([ADR 11587](../adr/11587-the-dialogue-is-rows-that-stay-where-they-are.md)). Rows are changed where they stand, since a dialogue built anew lost its place and the words a person had marked. Looked at: as it opens, the narrowest window, large text, a page heavy with
  lines. By the keyboard alone a headless test makes and saves a smaller file.
- **The C interface has twelve calls for it** ([ADR 11588](../adr/11588-make-smaller-through-the-c-interface.md)), which the Windows window of the next round draws. Until then the Windows program says that it cannot do this yet.
- **Times**, release, on a busy machine: the standard's own file, 19.2 MB, shows its shares after 1 s, without a loss after 10 s, the good setting after 24 s. A map of 8.4 MB and 1.7 million drawing instructions takes 51 s to be drawn as a picture, at 126 kB.
- **Two tests of every lane turned red at midnight.** ETSI TS 119 312 Table 6 phases out an RSA modulus below 3 000 bits with 2026, and the program says so of a signature, as it should. The fixture whose answer is to be in force for
  years had keys of 2 048 bits; it is made again with 3 072, and the Windows check names its new day.

Left for the second round: the window of Windows, its step in the check, the drive's step, and the page to compare, which waits for the view of ADR 11054. Only the comparison under that view is in the tree.

**Gates.** Clippy over the workspace with `-D warnings`, rustdoc of the seven crates that changed, the Windows lint and `tools/dotnet-check.sh`: exit 0. `cargo nextest` over those seven crates: 3642 run, 3635 passed. The other seven were five tables and
counts that had to learn of the new act and its calls, and the two of the fixture; they were mended, and `viewer-ffi` and `viewer-host` were run again whole, 1649 run, 1648 passed, the last of them one of the fixture's, whose new answer came into force half an hour later. It and its like in
`viewer-ui` passed then. `launch_path`: exit 0, 49 figures inside their bands, every instruction count within 0.2 % of round 3540's. Conformance without its records: 610 run, 610 passed. Nine stages of the teaching walks were read whole, and two given a sentence. No walk, no drive and no Windows run.
