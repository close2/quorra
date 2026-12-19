# 3065 — A sequence is bounded before decoding, a step counts its bytes, and a GTK window hears a client at once

2026-12-19, `pdf-viewer-lane6`, branch `round-3065` on `main` `a3c7f0831`. ADRs 8717 to 8721 (8722 to
8724 unused); no question. Lane 6, audit queue Q051 from the front (P01, P02), then Q050's left-overs.

- **2484-P01** (ADR 8717): `vui::bounded` refuses, by name and before the decoder reads the set,
  `max_num_ref_frames` past 16 (H.264 7.4.2.1.1, A.3.1 item h) and a sequence frame past
  `MAX_PICTURE_PIXELS` (7-13, 7-18). The stated level's `MaxDpbMbs` is not applied, as a choice: past
  8 160 macroblocks nothing is admitted, so sixteen is the bound at every level. `Profile::Media`'s
  256 MiB now rests on that enforced bound; `pdf_sandbox::lockdown`'s comment says so (comment only, on
  a private constant: no reverse dependency's build can change).
- **2484-P02** (ADR 8718): crate header and manifest say sound and H.264, the confinement as
  `Profile::Media` installs it, and the seven modules that read document bytes. P04, P05 no longer held.
- **2480-F03** (ADR 8719): `BYTES_PER_STEP` (4 KiB) charged on every value at `Evaluator::operand`;
  `Expr::Func` shares `Rc` bodies. A 1 MiB copy loop under 10 000 steps: 991 turns before, ≤ 39 after;
  a 200 KB function declared every turn: over 100 s before, 0.11 s after.
- **Off-viewport clicks** (ADR 8720): traced, carried out — `placed_at` tests each page's whole raster;
  pinned by `headless`'s `an_assistive_technologys_click_below_the_viewport_follows_the_link`.
- **First tree** (ADR 8721): the GTK windows' `wake` also sends on an `async-channel` a
  `spawn_local` future awaits on the main loop, so they drain at once; nothing is made before the bridge.
  Measured over AT-SPI (`IsEnabled` set on a window already up, until AccessKit's window has children;
  5 runs, debug): `quorra-gtk` median 546 → 159 ms, `--confined` 406 → 203 ms; `quorra-qt`, unchanged
  (a second `unsafe` token), 526 ms.
- **Planted**: each new test fails with its change removed (the bound, the header, the charge and the
  sharing). **Ledger**: §§12.5.1, 13.4 (`partial`), 14.7.5.3 and K unchanged, none `unreviewed`.
- **Left of Q051**: none. **Left of Q050's list**: Qt's prompt wake (ADR 8721). Owner audit files: none.

**Gates.** `final.sh` on the final source over pdf-media-worker, pdf-sandbox, pdf-formcalc, viewer-core,
viewer-accessibility, viewer-gtk, viewer-qt, viewer-ui, viewer-host, viewer-confined, viewer-device,
viewer-ffi, render-raster and quorra-draw, stamps equal: fmt 0, clippy 0, bins 0, Windows lint 0, nextest 0
(3072 of 3072; audit-diff failed 0, expected 0), pdf-script-worker under `engine` 0 (68 of 68), rustdoc 0,
fuzz 0, conformance 100 (this paragraph's placeholder, and ADR 8721 naming a path outside the tree, both
corrected). Conformance alone was rerun on the corrected record and ADR: exit 0 (563 of 563).
