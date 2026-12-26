# 4227 — The next page is read while the reader looks at this one

Session 2448. Status: **implemented** in `viewer-core` and the `quorra` window. **Amended by ADR 10246** (the owner's
`doc/questions/A2806`): a command that leaves the page wanted lets its read run, and a scroll begins the next one. Context:
`doc/questions/A1203` (the owner's Option 1 of Q1203, its first half built by ADR 3999); ADR 3999's
last section, which priced this; CLAUDE.md principle 2 ("latency usually matters more than
throughput", "Nothing eager"); ADRs 1855, 2344 (a page read on a thread of the host's); ADR 4228
(what is kept, and the memo); ADR 4229 (the gate).

## Priced first

A turn onto page N+1 is the key, the page's interpretation, the device's encode of it and the
transfer of what it uploads. A read ahead can remove the interpretation and nothing else. The turn
walk's rows, main's tree (`turn_path`, the minimum of three children, the second of two runs in one
clock hold, at a load of about 16 because four lanes were building), in milliseconds:

| row | turn | of it, interp | encode | transfer |
|---|---|---|---|---|
| EC3 p101, text | 27.2 | 4.7 | 18.5 | 1.0 |
| `personwithdog.pdf` | 67.5 | 4.9 | 0.0 | 0.7 |
| `issue12841_reduced.pdf` | 93.0 | 82.4 | 0.0 | 7.5 |
| `22060_A1_01_Plans.pdf` | 127.9 | 86.2 | 13.6 | 18.3 |
| `issue13931.pdf` | 77.1 | 64.9 | 1.1 | 9.0 |
| `images.pdf`, photographs | 109.7 | 88.3 | 4.5 | 12.1 |
| `issue14415.pdf` | 33.4 | 9.2 | 13.4 | 4.4 |
| `issue19802.pdf` | 17.4 | 2.0 | 12.6 | 1.0 |
| Type 3 inside Type 3 | 2347.7 | 6.3 | 2303.4 | 1.6 |
| `bug1743245.pdf` | 42.2 | 9.9 | 28.0 | 1.3 |
| `bug1721218_reduced.pdf` | 633.3 | 177.6 | 5.4 | 4.2 |
| `shared-resources.pdf` p2, within | 1.7 | 0.2 | 0.0 | 0.7 |

So the read ahead saves between a fifth of a millisecond — the row inside one document whose pages
share their images, which ADR 3999's memo already answers — and 178 ms, and it is most of the turn
exactly where the page's own images or content are the cost: 64.9 to 88.3 ms of the image rows'
77 to 128. It saves something on
every row, so it is built.

The launch gate's turn goes through `viewer-core` and is what a person presses; on its three
documents of more than one page, in the same sitting, alternated with main (ADR 4229 has the method):

| document | main `turn_ms` | this tree `turn_ms` | `turn_ahead_ms` | `turn_back_ms` |
|---|---|---|---|---|
| `PDF20_AN001-BPC.pdf` | 11.8 .. 13.7 | 12.1 .. 13.6 | 8.8 .. 10.8 | 5.8 .. 7.2 |
| `Well-Tagged-PDF-WTPDF-1.0.pdf` | 14.2 .. 14.5 | 14.9 .. 16.4 | 12.2 .. 12.3 | 3.9 .. 5.0 |
| `ISO_32000-2_sponsored_EC3.pdf` | 12.5 .. 15.7 | 14.5 .. 14.7 | 9.6 .. 10.3 | 8.7 .. 9.0 |

## Decision

**The core hands the next page out, and the host reads it on a thread of its own**
(`Viewer::read_ahead`, `ReadAhead::read`, `Viewer::read_ahead_done`) — the shape of `read_out`
(ADR 2344), because rule 4 keeps threads out of the core. The owner's conditions, one each:

- **After page N presents.** `read_ahead` answers `None` until every page on the screen is
  interpreted, its frame answered and none outstanding. Page one pays nothing: nothing is handed
  out before its frame.
- **Only when idle.** `quorra` asks where its loop is about to wait with nothing owed — no frame, no
  search, no presentation, no transition — and once per frame presented
  (`App::read_ahead_while_idle`).
- **Cancelled on any command.** `Viewer::handle` cancels the read out before it acts, whatever the
  command; the read stops at the interpreter's next periodic check
  (`pdf_model::progress::Speculation`, installed on the reading thread as `Progress` is, ADR 1811,
  and carried to a divided page's pieces), and `read_ahead_done` drops what it returns. A cancel the
  interpreter has to reach is a flag the document cannot decline here, because the run is ours and
  in-process: ADR 0241's kill is for the confined worker, where the run is the document's.
- **Within the cap, behind the page just left.** ADR 4228.

**One page, the next after the arrangement.** A jump elsewhere pays what it always paid.

## Consequences

- A turn onto a page read ahead interprets nothing (`viewer-core`'s
  `tests/read_ahead.rs::a_turn_onto_the_page_read_ahead_interprets_nothing`, which fails with the
  kept pages planted out). Its encode and transfer remain, so the gain is the interp column above.
- A read a pointer's move cancelled is not started again until the next frame goes up, so a person
  who moves the pointer while the page is read gives up that page's read ahead. That is the owner's
  "cancelled on any incoming command" taken as written.
- **Not built in every host yet**: `viewer-host`'s toolkit windows, the confined worker (whose wire
  would need a message for it) and the C ABI hand nothing out; each takes this API as `quorra` does.
- The forward `turn_ms` above was a question this round had to answer (a turn miss is a regression
  until an A/B clears it); the record has the answer.
