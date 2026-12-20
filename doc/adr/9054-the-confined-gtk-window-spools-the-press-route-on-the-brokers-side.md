# 9054 — The confined GTK window spools the press's route on the broker's side

Session 3107. Status: **accepted, built** (`viewer-confined`'s `protocol/answer.rs`: `encode_press`,
`decode_press`; `lib.rs`: `Reply::PrintPage`'s `press`, `CrossedPress`; `viewer-host`'s
`print_route.rs`: `PressPrint::start_crossed`, `PressPrint::stop_on`; `viewer-gtk`'s
`confined/printing.rs`: `Pressing`). `doc/todo/76` row 9's first remaining item. Context: ADRs 5261,
8958, 8998, 3911; RFC 0009 sections 2.7 and 2.8; `doc/questions/A24` and `A254`; `CLAUDE.md`
principle 3; ISO 32000-2 §14.11.5.

## The question

ADR 8958 gave the two toolkit windows the press's route: a box in the print dialogue, the chosen CUPS
queue asked what it takes, and `PressPrint` drawing, spooling and submitting the job. The confined GTK
window offered no box, because `PressPrint` asked an in-process viewer for each page and its press,
and the confined window's viewer is a worker behind a pipe. ADR 5261 already has that window draw a
printed page's marks on its own side. What must cross for the spool to be built there, and who builds
and sends it?

## The decision

- **The broker spools and submits; the worker only answers what it already answers.** The worker
  sends `Reply::PrintPage` as before, now carrying the page's press: the output intent's
  `/DestOutputProfile` bytes as the stream decodes and Table 401's two presentable strings
  (`pdf_model::output_intent::press_on_page`'s `PrintPress`, without its parsed profile). The GTK side
  — which holds the document's descriptor, the core's grant and the socket — parses the profile,
  draws the marks as `PrintingPage::crossed` does, and hands each page to `PressPrint::start_crossed`;
  the spool and the IPP submission are `viewer_host`'s, unchanged. The worker's system calls do not
  change and it names no path (principle 3, `doc/questions/A24`); `pdf-view-worker` and
  `pdf_sandbox::lockdown` are untouched by this change.
- **The profile is a claim.** Bytes that do not parse as an ICC profile, or one that is not of four
  components — the only press `press_on_page` names — refuse the answer as a protocol error, the rule
  a print target's dimensions already cross under, rather than spool a page converted through a
  profile nobody chose. `CrossedPress` wraps the press so that a reply still compares, by bytes and
  names, since the parsed profile is a function of the bytes.
- **The hold moves with the route.** In this window the job's losses are counted at the first
  `draw-page` (ADR 5261), which never comes once `begin-print` stops GTK for the press's route. So
  choosing the route asks the worker to count the chosen pages first, and `hold_counted` decides at
  the reader's `--print-losses=` as every route does; a refusal ends the job and says why, with no
  GTK operation left to finish.
- **Every refusal is said as the in-process window says it**: a page the worker answers no print page
  for stops the job on `not_to_print`'s sentence, a page that does not draw stops it on its own
  report, Escape stops it with nothing sent, the printer's failure ends it on `PressOutcome`'s
  sentence, and a worker that dies while a page is asked stops it on "the confined viewer it asked
  for the page is gone" (`PressPrint::stop_on`, now public for that). The window holds its inputs
  while the job runs, as during a toolkit job (ADR 4351).
- **One page is asked at a time**, its sheet (`own_size_sheet` of the size that crossed with the
  grant) sent ahead of it in the same batch, and the job is not looked at while a page is out, since
  `PressPrint::wait` would hand on the next page.

## Consequences

- A press profile crosses once per page: hundreds of kilobytes for a large one, on a job the reader
  started. Carrying it once per job would need the worker to say which pages share an intent; the
  page is the unit the core answers, and a print is off every launch path.
- What a type 1 shading's programs met while this side drew is still not asked (ADR 5261's limit).
- The confined winit window (`quorra-confined`) is not given the route: it sends no `Command::Print`,
  has no print card, and asks its worker on the loop's own thread, where a print page's
  interpretation would hold every frame. `PressPrint::start_crossed` is what it would feed once its
  page queries run on a thread of their own (`doc/todo/76` row 9).
- Tested without a printer: the press round-trips the protocol and a bad profile is refused; a
  crossed page with a press spools in the press's colourants and is sent to the loopback endpoint as
  one Print-Job; a missing page and a gone worker send nothing; the confined window, driven without
  GTK's operation, asks the hold, crosses and draws both pages and ends on the failure from an
  address nothing answers, and a refused hold sends nothing and names the loss.
