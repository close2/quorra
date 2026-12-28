# Review 3386 — Answers that can be lent, read by somebody who did not write them

2026-12-26. A read-only audit of one commit, `7f6355f73` (round 3381, ADRs 10458 to 10460), the first round of the way to a window that reads
every file in the sandbox. Worked in `pdf-viewer-audit3386`. Nothing was built and no test was run: every finding rests on the code read, and
each names the test a fix round writes first. No test named here has been seen red.

Findings: [findings.json](3386-answers-that-can-be-lent-audit/findings.json). **0 high, 4 medium, 5 low.**

| id | severity | what | can it happen today | group |
|---|---|---|---|---|
| 3386-C01 | medium | A print confirmed at "not yet" is refused, and so is every later try | no | G2 |
| 3386-C02 | medium | Space and the arrows are thrown away during a read; the host cannot tell why | no | G1 |
| 3386-C03 | medium | A waiting key whose control is not known is written down as "operated nothing" | no | G1 |
| 3386-C04 | medium | The default of `ask` lets a piped host forget it; the other way round the compiler holds it | `Heard` inherits it, and asks nothing with it | G1 |
| 3386-C05 | low | The level `print` is refused for a count it does not use | no | G2 |
| 3386-C06 | low | A timer's lateness and earliness are not what the comment says | no | G3 |
| 3386-C07 | low | ADR 10458's reason about the C interface is not so | words | G3 |
| 3386-C08 | low | Seven comments still say only a viewer can make a token | words | G3 |
| 3386-C09 | low | "Not yet" for the fields alone is not tested | test | G1 |

**The patch may be gated as it stands.** For a document in this process it asks the same questions, in the same order, and acts the same. C01 to
C03 cannot be met until a window holds a viewer behind a pipe. They are faults of the shape rounds 4 to 6 build on, so they come before
those rounds. Two mends are cheap now: C04, a few lines, and the words of ADRs 10458 and 10459 (C01, C03, C07), because an ADR is not rewritten
once it has landed.

## The questions of the brief

**1. `ask` and `NotYet`.** The compiler can hold it: `ask` required, `query` the default over it (C04). What a person sees, by sequence:

| sequence | what happens | right? |
|---|---|---|
| key, not yet, answer, key | the first is said and dropped, the second acts once | nothing is done twice; the first is lost (C02) |
| key while something waits | it waits, then what waits is carried out on the window's thread, then it is decided | its control is forgotten (C03); the wait blocks (C02) |
| markup by key or menu | said and dropped | true, and harmless |
| timer due during "not yet" | nothing is armed; one already armed sends its one tick | no tick is lost or doubled; the words are off (C06) |
| print confirmed during "not yet" | refused, the grant ended | never ends (C01), and at `print` it need not wait (C05) |

The sentence "the document is still being read" is near enough: the worker may also be drawing or running a script.

**2. The thirteen functions.** Compared with the base one by one. `decide`, `pressed`, `mark_up`, `counted`, `hold`, `wake`, `commands`,
`magnification`, `placement_receipt`, `detachable`, `attachment_preview`, `referenced_lists` and `revocation_locations` ask what they asked, in that order.
`key_waits` asks `Focus` once less when a key operates a control. None asks more often, and none asks anything new before page one.

**3. Lent and owned.** No pointer outlives what it points at. `quorra_page_text` and `quorra_trusted_list_reference` copy out while the `Cow` is alive;
the count reads a length. No copy was added in this process: `into_owned` in `referenced_lists` copies as `to_vec` did, and
`viewer-ffi`'s `page_text` moves a borrow. No `to_owned` or `clone` on one of the new `Cow`s was found in the changed files that keeps it by mistake.

**4. `Answer::Frame` stays lent.** The decision is right and its first reason carries it. The second is wrong for C and too strong for Qt (C07). What
it asks of rounds 4 and 5 is small: a frame that crossed is already an `Arc<PagePixels>` (`viewer_confined::Payload`), so the pipe's thread can keep
one for "the page last sent" and the window's thread hold another, with no copy and no lock. And the plan's seat gets its pixels from
`RenderReady`, which arrives on the window's thread anyway. No cheaper way is needed.

**5. `RenderToken::of_the_host`.** It cannot equal a viewer's. A viewer counts from zero by one and would need 2^63 requests; the top bit of a host's
count is dropped, as documented. No token crosses the wire, so a worker started again changes nothing. One thing to keep: two hosts' counts are equal
where the numbers are, and `Oversized::answered_whole` compares the token without the document. **The count has to be one a window, not one a
document or a worker**, or two tabs share a token.

**6. Several questions, one wait (3377-N02).** Yes, both sides can stand still: the worker blocks writing a long answer and reads nothing, and this
side blocks writing the next question. No write has a time limit, so only a cancel ends it. "Questions are small" does not hold it: the
needle of `Find`, the points of `Measure` and the name of `AttachmentPreview` are as long as a person or a file makes them. Two bounds would:

- *One frame that carries the whole list of questions.* The worker reads a frame whole before it answers, so the two cannot meet. It costs one
  message kind. This is what I recommend.
- *The bound `kept_edits` already has*, 64 messages and 32 KiB together. It leans on the socket's buffer, which nothing here sets and which
  differs between systems; macOS and Windows would have to be checked.

"The one last sent" stays right for one `Frame` a batch, with the next batch written after the answers are read. A second `Frame` written before the
first is answered names an older answer; the worker then sends every page whole, which is slow and never wrong. After a refusal in the
middle every remaining answer still has to be read, as `handle_all` does.

**7. The boundary document, the record, the tests.** `doc/ui-boundary.md` is true for each window. In the record, "thirteen" and "five" are right, and "no window can
meet it today" is right; the sentence on C is not (C07). Passing with the change taken out: the undo key's test, the two tests of a host's
own counts and of an owned answer, as the draft says, and the case of C09.

## The draft's doubts

| doubt | verdict |
|---|---|
| 1. `Frame` left a borrow | right; frames that cross are shared already, so round 5 needs no lock |
| 2. the default of `ask` | a finding, C04; mend it now |
| 3. a key at "not yet" is lost | a finding, C02; it will be common, since Space and the arrows are the paging keys |
| 4. four functions say "there is none" | confirmed; open as 3381-N02, not filed again |
| 5. `query_all` | works with a bound; one frame for all is safer |

## Seen beside the subject, not filed

A script timer set while another is being counted is charged for the time since the last tick: `Timers::set` starts it at its whole period, and the next
`elapse` takes the whole tick off it. With a timer of 10 s running, one of 1 s set after 5 s is due at once. This is older than the commit. It was
followed through `Ticker::wake`, `tick` and `run_timers` by reading only.

## What was read

- **Whole**: the commit; `in_order.rs` 1 to 620; `script_timers.rs`; `printing/losses.rs` but its tests; `answering.rs` but `marked`; `keys.rs` 700 to 990;
  `form.rs` 820 to 1010; `last_sent.rs`; Qt's `stand_in.rs`; the new tests; the draft's notes and the plan.
- **In part**: `Confined`'s exchanges (`lib.rs` 1095 to 1430), `HeldLists`, `Heard`'s answers, the courier's exchange, `Viewer::query`, the callers of `decide`,
  `hold`, `wake` and `key_waits` in the four hosts and the C interface, `oversize.rs` 295 to 350.
- **Not read**: `wheel.rs` and `panel.rs` beyond the changed lines and their callers; `print-windows` beyond its two lines; `drawing.rs` and `loading.rs` beyond what is
  cited; the C programs, the C# host and `quorra.h`; the draft's logs. The teaching stages the draft names were not read again.

## Fix groups

- **G1, no answer yet**: C02, C03, C04, C09. `viewer-host` `answering.rs`, `keys.rs`, `form.rs`, `in_order.rs`, `menu.rs`, the new test, one line of GTK's `heard.rs`, and for
  C02 the match on `Decided` in each host.
- **G2, a print before its count**: C01, C05. `printing/losses.rs`, the new test's print case, and for C01 the callers of `hold`.
- **G3, words**: C06, C07, C08.

G1 and G2 share the new test file and ADR 10459: one round, or G1 first.
