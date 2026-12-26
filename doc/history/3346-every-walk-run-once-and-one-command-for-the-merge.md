# 3346 — Every walk run once, and one command for the merge

2026-12-26, `pdf-viewer-lane3`, `round-3346` at `ab59fcc6c`. ADRs 10310 to 10316.

- **Subject.** Walks were red on `main` for days with nobody told. Each walk that no merge of the last week ran was run once.
- **Red, and right to have moved.** In each the reader follows its clause and the test had not followed.
  - `selection_census`, since `37bd836e1`: four documents hold text §8.11 hides. ADR 10314.
  - `accessibility_census`, since `83bec5871`: `issue15716.pdf` has no page under Table 15's `Size`. ADR 10314.
  - `dates`, since `da62480cb` and `68a097fd0`: the census missed objects at another generation and all above a gap. It reads 133 more strings
    now, and its floor rose from 1514 to 1642. ADR 10313.
  - both held `script_corpus` walks, since `1147239d5`: a value longer than its field's `MaxLen` is no longer cut when it is entered again. ADR 10315.
  - `hostile_documents_are_canonicalised_within_their_budgets`, since `552df04f5`: an attribute is an entry (ADR 9126), and the test's documents
    held more of them than the budget.
  - `accessibility_census` again, once its first failure was out of the way: a page's links and notes are told since `1147239d5` (ADR 10055), and
    nine more form fields are reached since `481d7b7c4` (ADR 9759). Two of its floors are lower: lines since
    `481d7b7c4` (ADR 9764), and pages of text in drawing order since `5599aae60` (ADR 7149). ADR 10314.
  - five of the converter's tests over the font packs, since `c117c651a`: a face of this machine goes in ahead of a pack (ADR 10018), and the tests
    asked for the pack on a machine that has the face.
- **Red by the way it was run.** The transform gate's floor is a clock, and is the day's now (ADR 10316). Three of the converter's ignored tests need a
  face of the machine, and others take the machine's faces from their process: they run in two commands. `save_round_trip` needs poppler's
  introspection data, which every clerk named by hand; `tools/places.sh` names it now.
- **One command.** `tools/batch.sh gates --train` runs the walks a tree owes, by what changed since each was last green. ADR 10310.
- **The walks of hours.** A merge runs the held form of the two script walks; the whole of them is due once a week. ADR 10311.
- **No walk without a list.** 24 ignored tests stood in none, and both `pdf_ua_claim` walks were missing from the merge's command. A test fails
  now for each. ADR 10312.
- **Left.** `turn_path` is red on one figure the round did not cause and did not move: finding page 4000 executes 15.62 thousand instructions
  against a band of 15.93 to 16.37 (Q2821). The other device walks and the two whole script walks are owed. On a machine without fonts, a font of
  whose declared codes the shipped face draws none is refused before the Latin-Greek-Cyrillic pack is asked, though the pack may draw them all:
  `embed_simple` loads the font first. `archive_corpus` still asks a source document for its objects at generation 0 only.

**Gates.** fmt, clippy with every target and with the script engine, bins, the Windows lint, nextest (9469 of 9469, the device tests among them), the
engine run and rustdoc 0. conformance 100: 606 of 607, the teaching stamps alone, none of them stale by this round's files. The walks are every one
the tree owed, 0 at their last run, but for `turn_path` (101, above) and those left. Clippy, conformance and the changed walks ran again after the last edits.
