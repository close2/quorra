# Review 3404 — Questions, lists and "not yet"

2026-12-27. A read-only audit of `d9f7377fb` (round 3402; ADRs 10554 to 10556) and `db148e0e1` (round 3388; ADRs 10458 and 10459 as
corrected), in the worktree `pdf-viewer-audit3404` at `28dfdfb11`. The adversary is a worker that was taken over and answers anything
in valid frames. Nothing was built and no test was run: every finding rests on the code read, and names the test a fix round writes first.

Findings: [findings.json](3404-questions-lists-and-not-yet-audit/findings.json). **0 high, 4 medium, 3 low.**

| id | severity | what | group |
|---|---|---|---|
| 3404-C01 | medium | A print with many losses is answered no without a question | G1 |
| 3404-C02 | medium | A second Enter before the first answer ends the search in silence | G2 |
| 3404-C03 | medium | At `ask`, scripts run on this side before any yes | G3 |
| 3404-C04 | medium | Alerts one after another can hold the whole window | G1 |
| 3404-C05 | low | A shortened question can lose an address's host | G4 |
| 3404-C06 | low | At level `print`, a page not answered yet still ends the job | G5 |
| 3404-C07 | low | Half of the honest-message test compares two constants | G6 |

**The patch may be gated as it stands, but C01 and C02 should be mended before it lands**: both are new with it, and both fail an honest
person with an honest document. C03 and C04 are older than the patch; ADR 10554 claims more than the code does until C03 is mended.

## The findings

**3404-C01.** New with this patch. In the confined GTK window a print that leaves out many marks is answered no without a question, at the default level `ask`. `print_counted` hands its question to `put_the_question`, which answers no where the words pass LONGEST_ASKED, 16 KiB. For a print those words are every loss's own sentence joined, about 55 to 150 bytes each, so some 110 to 285 undrawn marks end the job. The person asked for the print, and is told only that a question was too long. ADR 10555 gives the bound for an address or a path and does not name this case.

*Where:* crates/viewer-gtk/src/confined/asking.rs:128-131; crates/viewer-gtk/src/confined/printing.rs:392-407; crates/viewer-host/src/printing/losses.rs:267-273; crates/viewer-host/src/question_queue.rs:92-98.
*Against it:* Tried to refute: `counted` and `hold_counted` put no limit on the number of losses, and no caller cuts the list. The in-process GTK window has no such bound, and `quorra-confined` answers from its own panel. The sentence lengths are read from the format strings, not measured. A way out exists (`--print-losses=print`), which is why this is not high; the sentence does not name it.
*Test first:* confined/tests/asking.rs: `print_counted` with 400 losses of one sentence each at `PrintLosses::Ask` leaves a question on the screen, and its yes prints.

**3404-C02.** New with this patch. `Steps::begun` is one bool, so two searches begun before the first answers count as one. With Enter pressed twice, the first answer clears the flag and the second search's first step is neither the next of the old one nor the first of a new one. It is dropped: the window asks for no further step and says nothing. Two orders do it: 0 left (found on this page) and then 4; and 99 and then 99. A step still out when the bar is closed uses up the flag of the next search in the same way.

*Where:* crates/viewer-host/src/finding.rs:79-109; crates/viewer-gtk/src/confined.rs:1516-1535.
*Against it:* Tried to refute: the test has the order begins, heard, begins, heard, which works, and not begins, begins. The core answers each `Find::Start` with a `Searched` of its own, and the window queues the second start while the worker is busy, so both answers come. Nothing else asks for the next step.
*Test first:* finding.rs: `begins(); begins(); assert!(heard(0)); assert!(heard(4) && runs())`, and the same with 99 and 99.

**3404-C03.** At `ask`, before the person has said yes and after they have said no, this window runs whatever scripts the worker sends. `WindowRunners::told` takes the maker for `Ask` as for `Run`, and `runner_for` asks only whether there is one. The new hold in `asked.rs` takes out the events of a script and does not reach the runs. So a worker that was taken over starts up to 64 script processes at a level whose meaning is that the person is asked first. At `off` a run is refused, as it should be. The hole is older than the patch; the ADR's title claims it closed.

*Where:* crates/viewer-confined/src/window_runners.rs:74-83, 179-196; crates/viewer-confined/src/asked.rs:203-240.
*Against it:* Tried to refute: `viewer-core`'s `scripting::runs` does ask for the yes, but it runs in the worker. The script process is itself confined, so what is gained is processor time, memory and that process's own attack surface, which is why this is medium.
*Test first:* window_runners.rs: told `Scripting::Ask(maker)`, a `Call::Run` is refused; after an `AnswerScripts` with proceed true it runs; after one with proceed false it is refused.

**3404-C04.** A worker can hold the whole window, at every script level. An alert with buttons passes even at `off`, is modal over the window that all tabs share, and each answer may be met with the next alert. MOST_WAITING bounds those that wait and not those that follow. While they come, Save and Ctrl+W of every tab are out of reach, so unsaved edits in another document can be lost by ending the program. `Opened` followed by `PasswordRequired` does the same with the prompt.

*Where:* crates/viewer-gtk/src/confined/asking.rs:192-250, 316-336; crates/viewer-gtk/src/confined/scripts.rs:143-153; crates/viewer-host/src/question_queue.rs:89.
*Against it:* Tried to refute: no count of dialogues put, no wait between them, and no way in the dialogue to end the document was found. Review 3400's C02 is about two dialogues standing at once and is mended; this is the sequence. Between two dialogues there is a moment in which a key may reach the window, so it is hard to leave rather than impossible. Nothing was run to time it.
*Test first:* confined/tests/asking.rs: at `off`, each answered alert is met with another; after a small fixed number the window puts no more for that worker and says so once.

**3404-C05.** In `quorra` and `quorra-confined` a question longer than the card loses its middle lines. An address may start with userinfo, so `https://www.bank.example:aaa…@evil.example/aaa…` keeps a bank's name at its head and loses the host it goes to. A line does say how many lines went. The question's own doc comment says the URI is shown whole and unabbreviated, which is no longer so.

*Where:* crates/viewer-ui/src/chrome.rs:4228-4252; crates/viewer-host/src/policy.rs:1653-1669.
*Against it:* Tried to refute: `may_open_uri` reads the scheme only. A form's address with userinfo is refused by `checked_authority`, so only links are open to it. It needs an address of many lines and a card too small for it, hence low.
*Test first:* chrome.rs: the card for such an address in a window too small for it keeps a line with `evil.example`, or offers no yes.

**3404-C06.** At the level `print` nothing is counted, so the first page asked for is the one being printed, and that asking still uses `query`, where a page not answered yet is `Answer::None`. The GTK window then ends the job with the sentence for a page that is not to print; the page sizes, the other windows and C are the same. `copy_command` tells a person that nothing is selected where nobody has answered. No window in this process has a viewer that answers so today; this waits for the first that is lent one behind a pipe.

*Where:* crates/viewer-gtk/src/host/printing.rs:660, 796, 944-950; crates/viewer-qt/src/host/printing.rs:298, 341, 488, 744, 812-818; crates/viewer-ui/src/bin/quorra/printer.rs:102, 147-151; crates/viewer-ffi/src/session/printing.rs:24, 46; crates/viewer-host/src/copying.rs:124-131.
*Against it:* Tried to refute: section 8 of plan r3374 names the confined windows' count at `print` and not this. At the other three levels the count has asked for each page first, so its answer is there. ADR 10459's reason for `print` is that the job prints whatever the count would be; behind a pipe it would not.
*Test first:* tests/an_answer_from_behind_a_pipe.rs: at `PrintLosses::Print`, a first page not answered yet leaves the job standing, and the page prints when heard.

**3404-C07.** The half of `an_honest_message_is_far_inside_the_bound` that is about display lists compares two constants, MOST_DRAWN and MAX_LIST_BYTES, and the first is defined as twice the second. It never counts an honest list as the reader counts it, so a wrong size in the table of element costs would leave it green while honest pages are refused.

*Where:* crates/viewer-confined/src/protocol/tests/refusals.rs:543-548.
*Against it:* Tried to refute: other tests decode honest lists, but small ones, far below either bound.
*Test first:* refusals.rs: a list `pdf_model` charges close to MAX_LIST_BYTES, encoded and read, is accepted, and the bytes the reader counted are below MOST_DRAWN.

## The drafts' doubts

Round 3402:

1. *A command sent while a dialogue is being raised.* Holds. `dispatch` queues or sends to a channel, and the next dialogue is put from an idle.
2. *What an honest list costs.* Accepted. The worker's own address space has the same limit; the cost is the host's, and it is stated.
3. *An alert passes at every level.* The reason is good (XFA's own notice). What it leaves open is C04.
4. *A yes for the worker's life.* As the ADR says. It is wider than the core, which keeps the yes for each document.
5. *Qt's scroller.* As ADR 10555 says. The Qt dialogue's own code was not read.
6. *The peak while a list grows.* Agrees with the code by reading.
7. *Ledger rows.* Glanced at only; no verdict.

Round 3388: the waiting paths of the four windows were walked by hand. In GTK every other input is held and Escape ends the wait; in Qt
Cancel does; `quorra` looks again; in C the tick asks again. No second print can start. C06 is what was found beside them. Whether each
new test was seen red was not checked.

## What held

- Words are escaped once, where they are put into the question.
- A closed tab, a dead worker and a replaced file take their waiting dialogues with them; a second password request is declined to the worker.
- The joins in the files both rounds touch show no wrong merge in what was read.

## Looked at and not filed

- `pressed_at` guards keys and not the pointer, so a double click on one dialogue may reach the next one put in its place. Review
  3400's C02 names the pointer already; the queue removes the overlap and not this. G1 can look at it.
- `every_line_is_escaped.rs` does not see a stream bound to a name first. No present line does that.
- Section 8 of plan r3374 was left alone.

## Not read

`relay.rs` past line 140, `kept_edits.rs`, `asker.rs`; the confined window's `files.rs`, `media.rs`, `filling.rs`, `courier.rs` and
`heard.rs`; `display_list.rs` beyond its diff and its cost table; the C header; Qt's dialogues beyond printing; the fuzz targets;
`pdf-script-worker`. The words of XFA 3.3 page 642 were not compared.

## Fix groups

- G1, the confined GTK window's questions: crates/viewer-gtk/src/confined/asking.rs, crates/viewer-gtk/src/confined/printing.rs, crates/viewer-gtk/src/confined/scripts.rs, crates/viewer-gtk/src/confined/tests/asking.rs, crates/viewer-host/src/question_queue.rs, crates/viewer-host/src/printing/losses.rs.
- G2, a search begun twice: crates/viewer-host/src/finding.rs, crates/viewer-gtk/src/confined.rs.
- G3, whose yes lets a script run: crates/viewer-confined/src/window_runners.rs, crates/viewer-confined/src/lib.rs, crates/viewer-confined/src/asked.rs.
- G4, what a shortened card keeps: crates/viewer-ui/src/chrome.rs, crates/viewer-host/src/policy.rs.
- G5, a printed page not answered for yet: crates/viewer-gtk/src/host/printing.rs, crates/viewer-qt/src/host/printing.rs, crates/viewer-ui/src/bin/quorra/printer.rs, crates/viewer-ffi/src/session/printing.rs, crates/viewer-host/src/copying.rs.
- G6, a test that states a constant: crates/viewer-confined/src/protocol/tests/refusals.rs.

No two groups share a file.
