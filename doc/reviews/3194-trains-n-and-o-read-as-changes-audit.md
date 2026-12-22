# Review 3194 — six rounds read together, as changes, before they land

2026-12-22. A read-only audit of `b6a9ddc40..3680f3633`: rounds 3181 and 3184 (the end of train N), 3182, 3180, 3190 and
3191 (train O so far). It was worked in the worktree `pdf-viewer-audit3194`. Nothing was built or run. Each finding is
evidence from reading the code, and each names the failing test a fix round writes first.

Findings: [`3194-trains-n-and-o-read-as-changes-audit/findings.json`](3194-trains-n-and-o-read-as-changes-audit/findings.json),
`3194-O01` to `O10`: **10 findings: 0 high, 5 medium, 5 low.**

## The question

Each round was gated on its own branch. What no gate had read is the rounds together, and each fix as a change: what it
broke, which sibling it left, what is said when a new bound cuts, and whether its record is true of the merged code.

## Where the findings gather

- **The XFA redaction was not reread when the merge learned something new** (O01, O02). Round 3181 gave the template
  views, and round 3190 gave an exclusion group a data group to bind. Each is right in the merge. The redaction compares
  names and bindings as if neither had happened, and can empty the wrong field's value, or a kept field's.
- **Bounds that stop one route short** (O04, O05, O06). A comparison remembers pairs of references, and a file can avoid
  ever giving a pair. A new list in a report is a product of three counts. A length charge is made for nested streams
  and not for the page's own.
- **A check that looks only at numbered objects** (O03). A membership dictionary written directly hides content, and has
  no number to be asked under.
- **The windows' open file** (O08, O09): the one prompt that is about neither the window's file nor an offered one, and
  the one purpose whose question does not say where the file will open.

## The findings

| id | severity | what |
|---|---|---|
| O01 | medium | Where the configuration lists views, a redaction reads one field name in two forms. The redacted value can stay in the `form` packet while the report says it is gone, and a kept field outside the view is not asked about. |
| O02 | medium | Redacting a long-format exclusion group empties the data of a kept field that shows one of its buttons, and says nothing; the reverse turns a kept group off. |
| O03 | medium | An appended page still shows content its file hides where the membership dictionary is written directly. |
| O04 | medium | `same_value` is still exponential for two files that take turns at which array is an object. |
| O05 | medium | The redaction's list of class map descriptions is a product of three counts of the file, with no bound. |
| O06 | low | A page's own content is not charged for its length, so the survey's stated limit of 640 MB does not hold. |
| O07 | low | A page background's reference to an attribute takes it from the body field that page 202's step 3 would match. |
| O08 | low | The password of a collection's first document replaces the container's, so a restarted worker asks again. |
| O09 | low | The question about a thread's file says it replaces the document where it opens beside it, and is asked where it will be declined. |
| O10 | low | ADR 9593 builds on ADR 9306, which does not exist. |

## What holds

- **Two rounds in one file.** `xfa-form`'s `template.rs`, `merge.rs`, `layout.rs` and `config.rs`, and `pdf-model`'s
  `xfa.rs`, `redaction.rs` and `generated.rs` carry both rounds' changes: views are taken out before prototypes are
  resolved, and the bind pictures and the views reach the same merge options. `tests/archive.rs` keeps both rounds'
  modules and cases.
- **The converter's last writer.** Kids before appended pages, entries gained before entries lost, and a relocation kept
  as what it adds. Round 3191's changes to the derived pages and to the metadata do not write those entries.
- **The confined windows' edits.** Offers, prompts, held events, the save owed, the replay after a restart and the
  release of a script's runner were followed in both windows, and only O08 and O09 were found.
- **The cuts.** The survey's bounds, the merge's steps and text, inheritance's bytes and the pictures' budget each say
  what was cut where a person reads it.
- **Walks of direct values.** ADR 9598's rule and ADR 9621's are different, and each fits the walks it is used in.
- **The records.** The names in backquotes that ADRs 9560 to 9625 give their tests exist, but for O10's number.

## What was read, and what was not

Read whole: the source changes of all six commits, outside tests, and the functions each finding rests on. Also ADRs
9567 to 9573, 9575 to 9580, 9583 to 9590, 9592 to 9598 and 9613 to 9625, the ledger's changed notes,
and the changed lines of the teaching pages, of `doc/state-of-play.md` and of `doc/todo/78`.

**The tests were not read whole.** Those beside a finding were, with the names of all that rounds 3190 and 3191 added. So the
question whether each new test would fail on the old code is answered only for the ones named in the findings. The
history records' gate paragraphs were not checked.

Not filed again: what the queue already holds, and the subjects of rounds 3188, 3192, 3179 and 3193.

## Fix groups

1. **G1-xfa** (O01, O02, O07): `pdf-model`'s `xfa/redaction.rs`; `xfa-form`'s `merge.rs` and `merge/data.rs`.
2. **G2-converter-and-survey** (O03, O06, O10): `pdf-archive-convert`'s `derived.rs`; `pdf-archive`'s `survey.rs` and
   `survey/{pages,xobjects}.rs`; ADR 9593.
3. **G3-transform** (O04, O05): `pdf-transform`'s `merge.rs` and `redact/traces.rs`.
4. **G4-windows** (O08, O09): `viewer-core`'s `viewer/outcomes.rs`; `viewer-host`'s `open_file.rs` and `policy.rs`.

No two groups share a file, so they can run beside each other.
