# 3133 — What a window could not do is said in it

2026-12-21, `pdf-viewer-lane5`, branch `round-3133` off `main` `6c8c7b458`. ADRs 9262 to 9265 (9266 to
9269 unused); no question. Lane 5, the audit queue from the back: § Q081's lows of reviews 2390, 2393,
2394 and 2396, each re-checked and held on `main`.

- **2393-H05**: a refused check box or radio click is `FieldChange::Said`, said by both GTK windows
  (ADR 9263). **H07**: `xdg-open`'s exit comes back through `PortalCalls::told`, as the media portal's
  does; `open_uri_telling` and `hand_over_telling` beside the old two. **H12**: `chooser_answered`
  separates `Dismissed`/`Cancelled` from `Failed` and from a file with no local path, for both
  choosers. **H13**: a busy host answers `Preview::Busy`; `tree::ask_again` asks at
  `pages::wait_before`'s waits and puts the picture in place of the icon.
- **2394-U07** (ADR 9262): `quorra`'s wheel is `WheelTravel` and `ZoomTravel`, a touchpad's pixels
  divided by the scale; the zoom carry and its four tests went. **U06, U10, U11** (ADR 9264):
  `NOT_CENTRED` on Wayland, per document in the title; `pre_present_notify` before the device present;
  the instance thread's panic falls to the processor with a sentence.
- **2396-I05 to I07** (ADR 9265): Enter answers the password and response cards; the refresh is the
  window's monitor's; `Marks` frees each quads handle before taking the next. `ssh win-build` refused
  this account (its host key is not known here), so the C# was compiled and `Quorra.Chrome.Tests` run
  by `tools/dotnet-check.sh` only.
- **Left open**: **2390-Q07** — confirmed: thirteen losses and rewrites still write no history entry.
  Each needs a history function, a recorded-or-withdrawn condition and a `Recording` slot through
  `prepare.rs`'s owed preparations and `NamedLosses`, with `pdf-archive-convert`'s tests and veraPDF
  run on it: a round of its own. **U08, U09** and U10's `quorra-confined` half: that binary is
  changed on lane 3's stacked branches.
- **Tests**: `viewer-gtk` `controls::refusal_said`, `controls::chooser_answers`, `tree::tests`'s
  busy preview; `viewer-host` `policy::handler_tests`; `quorra` `sidebar::tests` (three) and
  `surface::bring_up::tests`. No test for U06 or U10: no compositor was driven and nothing observes
  `pre_present_notify`. Ledger untouched.
- **Teaching**: re-read whole the form walk's stages 2, 4 and 6, the text walk's 3 and 5 and the
  signature walk's 3 and 5; all stand; all stamped.
**Gates.** `final.sh` on `6c8c7b458` plus this tree, eight crates (`viewer-host` and every reverse
dependency), with a `dotnet-check` stage added for the C#: fmt 0, clippy 0, bins 0, Windows lint 0,
nextest 0 (1 645 run, none failed; the manifest's difference is none), doc 0, fuzz 0, dotnet 0,
conformance 100 — its one failure the text walk's stage 3, whose `sidebar.rs` changed after its stamp;
re-read, stamped, and conformance run alone again: 0 (563 passed). A first run had nextest 100 (the
headless wheel test: the wheel returned where no window was up, fixed) and doc 101 (its target put
across a mount from the source, which viewer-qt's relative include does not survive).
`records` run alone after this paragraph.
