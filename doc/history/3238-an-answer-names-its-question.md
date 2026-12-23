# 3238 — An answer names its question, and a question goes with its file

2026-12-23, `pdf-viewer-lane7`, branch `round-3238` on `land-Q`. ADRs 9837 to 9841; no question to the owner. Review 3237's
C01, C02, C04, C05, C06 and C07, from an uncompiled draft. Every new test failed with its own fix taken out.

- **C01** (ADR 9837): the core numbers every question and `Command::InAnswerTo` says which one an answer is to. A question goes
  with its file, in every window. `viewer-core`'s `whose_answer`, and a window's test in GTK, Qt, the C library, `quorra` and the
  confined GTK window: a file whose open action asks for its scripts and for `b.pdf` in its place, answered yes twice. The
  draft let a bare yes be spent on the file that went; a no to the new file and a yes meant for the old one then ran the new
  one's scripts. Now no bare answer is carried out under a name whose earlier file went unanswered, and the C library says
  which with `quorra_event_question` and `quorra_answering`. A fetched import carries its request's number.
- **C02** (ADR 9838): each file wanted is its own request (`two_requests`). Five relations: an open action's import asked twice,
  one sequence's first import lost, fetched data displacing a waiting import, a second import asking for the first's page,
  and a document behind declining one file of several.
- **C04, C06** (ADR 9839; `structure_cuts`): content below a cell off the page is found, and a table that was not counted
  costs no other its numbers. A cell holding a paragraph costs some four parts in a hundred more, counted over ADR 9761's table.
- **C05** (ADR 9841): two unit tests in `content::marked` count what an `EMC` looks at, in place of the draft's test by the clock. A
  relation the draft had not found: the cut walked every step between shows for a space to take back.
- **C07** (ADR 9840; `untagged_widgets`): a line has the space its element's name has. Its fixture is one line, and the test
  says so.
- **Existing tests that changed** changed in shape and in no expectation: a new field on an event, a number beside a request.
  The two counts of the C interface's entry points rose by two.
- **Left.** 3238-S1: a document that opens by a go-to in another's place performs its open action's scripts and none of the
  rest of that action (`open_action` is called from `Command::Open` alone), so its import or its next link is not asked for.

**Gates.** `final.sh` over the crates changed and every reverse dependency (34 packages), on `land-Q` and not on `main`'s tip: fmt 0,
clippy 0, bins 0, Windows lint 0, nextest 0 (11858 of 11858), rustdoc 0, conformance without `records` 100 (576 of 577),
programs 0, `turn_path` 0, `launch_path` 0, fuzz 0, `corpus` 0, `drawn_while_read` 0. Its stamp was the same at start and end;
this paragraph alone came after. The audit difference is failed 0, expected 0. Conformance's one red is `teaching`'s stamps, owed by
earlier rounds' files too; the one stage owed by this round alone, `how-a-page-lands-on-the-screen.md` 7, was re-read whole
and stamped. `turn_path` counts the same commands as round 3225's run, the last on this code before it, and `launch_path`'s
open and first-frame counts are within 0.11 % of that run's. No band moved. Then `records` alone: exit 0.
