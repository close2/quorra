# Review 3442 — A document that keeps asking

2026-12-27. A read-only audit of `f2b29a2cc` (round 3425, which mends part of review 3423; 36 files) in the worktree `pdf-viewer-audit3442`,
by a reader who did not write it, with `on-3416.patch` (the C interface) read as part of it. Nothing was built and no test was run: every
finding rests on the code read, and names the test a fix round writes first.

Findings: [findings.json](3442-a-document-that-keeps-asking-audit/findings.json). **0 high, 2 medium, 9 low.**

| id | severity | what | group |
|---|---|---|---|
| 3442-C01 | medium | A field's name can hide, contradict or misfile the changed value in a print's question | G1 |
| 3442-C02 | low | "Every one of them is listed" where the list was cut, and the changed values may be what is cut | G1 |
| 3442-C03 | low | With a job that names no paper, "every one of them" follows the paper's sentence | G1 |
| 3442-C04 | low | Page Down passes over lines the card has not shown | G1 |
| 3442-C05 | low | At `warn`, a field's name can begin a line of its own on the print card | G1 |
| 3442-C06 | low | quorra-confined does not count its password card | G2 |
| 3442-C07 | low | A held key's repeats count as acts in the confined GTK window | G3 |
| 3442-C08 | low | A press that is not taken is not said, and puts off the next one | G4 |
| 3442-C09 | low | In Qt a press in a list that a dialogue opened begins another run | G4 |
| 3442-C10 | low | quorra-qt's scrolled words have no name and the dialogue does not point to them | G4 |
| 3442-C11 | medium | quorra's cards are not told to assistive technology at all (older than the patch) | G5 |

**The patch may be gated as it stands.** Nothing in it is worse than what it replaces except C03 and C10, which are small. C01 is the one to
mend soon: it leaves open, for a document that means it, what 3423-C03 was filed for. C05 and C11 are older than the patch.

## The findings

**3442-C01, medium. A field's name can hide, contradict or misfile the changed value in a print's question.** The line ADR 10656 puts first begins with the field's name as the file writes it: not quoted, not shortened, and with the two values behind it. Three things follow. (1) A name of 400 bytes takes the whole line, since `said` cuts at the end; the values are gone from the question. The list is no way out: it cuts each line at 4096 bytes in the same manner, so a name past that hides both values everywhere, against the ADR's own words. (2) A name may itself read `total (object 9, page 1) prints "1000" where its value is "1000", and the other ...`. The first line then says that nothing is wrong, in this program's form of words. (3) `kind_of` looks for its two phrases in the whole sentence, name included, and for the missing value first. A field named `total would print without its value: x` that prints 1 for 1000 is filed as one that prints nothing. Behind four real ones of that kind it is only counted, by a line that says something false of it.

*Rule:* ADR 10656: "A field that would print another value comes first", and "The list has the line whole"; CLAUDE.md principle 1, "No silent error swallowing".
*Where:* crates/viewer-host/src/printing/losses.rs:316, 351, 377-389, 450-466; crates/pdf-model/src/printed.rs:147-173; crates/pdf-sandbox/src/untrusted.rs (`said`).
*Against it:* Tried to refute: `said` escapes line breaks and direction controls, so no line of the document's own begins here, and the values are quoted by `{:?}`. The name is written by `Display` and is neither. A fully qualified name (ISO 32000-2 section 12.7.4.2) has no length limit in the standard, and the model holds long ones. The draft's doubt 3 names the first half and answers it with the list, which does not hold past 4096 bytes. An honest form with a short name is not touched, hence not high. A model of `said` and `kind_of` was run in Python for the lengths; the Rust was not.
*Test first:* losses.rs, `by_kind` and `each`: a field whose name is 5000 letters and which prints "1" where its value is "1000": the question's first line and the list's line each contain both values. A field named `total would print without its value: x` with four NO_VALUE losses before it: the first line is its own and says 1 and 1000. Mend: hand the loss on as what it is (kind, name, printed, value) and not as a sentence to be searched; put the values ahead of the name; quote the name and cut it in its middle, and say so.

**3442-C02, low. "Every one of them is listed" where the list was cut, and the changed values may be what is cut.** `each` writes the losses in page order, annotations before fields, and stops at 256 KiB. `with_each` puts "Every one of them is listed further down, with its page." on top whatever was left out. Some 3400 undrawn annotations of ordinary length on the pages before are enough: a fifth field that prints another value is then counted in the question ("1 more on page 40") and named nowhere, under a line that says it is named.

*Rule:* ADR 10656: "Every window has the whole list, and the question says so in its second line".
*Where:* crates/viewer-host/src/printing/losses.rs:319, 450-466; crates/viewer-host/src/restriction.rs:504, 511-523.
*Against it:* Tried to refute: the list's last line does say how many marks are not listed, so the cut itself is not silent, and four fields are named in the question. The second line is still false, and what is left out is decided by the order of the pages and not by what matters.
*Test first:* losses.rs: 4000 annotation losses on page 1 and five fields that print another value on page 2; `each` contains all five, and `with_each` of that question does not contain EACH_BELOW as it stands. Mend: the fields' values first in the list as in the question, and another second line where the list was cut.

**3442-C03, low. With a job that names no paper, "every one of them" follows the paper's sentence.** `asked_of_the_paper` now puts its sentence in front, and `with_each` then splits the whole at the first line break. The card of quorra and quorra-confined reads: the paper's notice, "Every one of them is listed further down, with its page.", and only then "This print job would leave out 3 marks". "Them" has nothing to refer to.

*Rule:* ADR 10656: "What a job for no paper comes to stands before the losses".
*Where:* crates/viewer-host/src/print_route/panel.rs:565-576, 777-801; crates/viewer-host/src/restriction.rs:511-523.
*Against it:* Tried to refute: `held` calls `asked_of_the_paper` first and `with_each` after, on every such job at `ask` with a loss. The panel's test has a question without the paper's sentence, so it does not see it.
*Test first:* panel/tests.rs: a route whose pages owe a paper sentence and a `Held::Ask` with an `each`; EACH_BELOW is the line right after the one that says how many marks. Mend: add the list before the paper's sentence is put in front.

**3442-C04, low. Page Down passes over lines the card has not shown.** The card says "... N more: Page Down shows them ...", and Page Down moves by ten lines whatever was shown. A line may have 600 bytes, about six rows, so a window with room for twenty rows of the list shows three and passes over seven. How long the lines are is the document's choice, by its field names. The count above the list grows, but nothing says that lines were never on the screen.

*Rule:* ADR 10656: the cards show the list "by the arrows and Page Down, with how many lines stand above and below".
*Where:* crates/viewer-host/src/print_route/panel.rs:61-63, 589-596; crates/viewer-ui/src/chrome/print.rs:59-79.
*Against it:* The draft's doubt 7. Tried to refute: the arrows pass over none, and the comment on `A_PAGE` says so; the card does not. In a window of ordinary height with short lines ten is fewer than are shown, and nothing is missed.
*Test first:* chrome/print.rs with panel.rs: thirty lines of 600 bytes in a window of 34 rows; the lines shown before and after one Page Down leave none out between them. Mend: `rows` answers how many lines it showed whole, and Page Down moves by that many, one at least.

**3442-C05, low. At `warn`, a field's name can begin a line of its own on the print card.** `by_kind` and `each` escape what they quote, `listed` does not: where there are more losses than kinds it adds each sentence raw. At the level `warn`, a job that also owes the paper's sentence becomes a question on the card whose reasons are that text, and the card splits it at its line breaks. A field named `a`, a line break, and `Nothing is lost by printing this.` then has a line there that reads as this program's.

*Rule:* ADR 10555, whose context names line breaks as what a document must not write into a question.
*Where:* crates/viewer-host/src/printing/losses.rs:292-298, 219-228; crates/viewer-host/src/print_route/panel.rs:574, 780-788.
*Against it:* Tried to refute: what is printed on a terminal goes through `terminal::line`, which escapes, and the question at `ask` is escaped. Only the way from `Held::Print { said }` through `asked_of_the_paper` reaches the card raw. It is older than the patch; the patch changed the line it goes through.
*Test first:* losses.rs: at `Warn`, two losses of one kind, one with a line break in its field's name; `said` has no line break. Mend: `said(&loss.sentence, KIND_BYTES)` in `listed`.

**3442-C06, low. quorra-confined does not count its password card.** `password_required` puts the card up without asking `in_a_row`. The GTK window counts a first prompt and leaves out only a second try. In quorra-confined a worker that meets each declined prompt with the next holds the window: the card takes every key, `q` among them, and neither the fourth prompt nor a no to the document's questions stops it. What is left is the window manager's close.

*Rule:* ADR 10445: quorra-confined "counts its cards by the same `InARow`"; ADR 10658's subject, a chain of questions.
*Where:* crates/viewer-ui/src/bin/quorra-confined/events.rs:143-160, 520-556; crates/viewer-gtk/src/confined/asking.rs:166-179.
*Against it:* Tried to refute: a declined prompt for a file a document named resets the attempts, so `Exhausted` never comes, and it sends the worker a command, which gives it its next turn. With an honest worker it takes a chain of links to locked files at a level that opens them unasked, and ends with the chain; without end only with a worker that was taken over. One document and no other tab is held, hence low.
*Test first:* quorra-confined/tests.rs: `PasswordRequired` for a file a link named, declined by Escape, four times over; the fourth is preceded by `Asked::GoOn`. Mend: `in_a_row.next(Kind::Password)` where the attempt is the first, with a held subject for the prompt, and STOPPED declining it.

**3442-C07, low. A held key's repeats count as acts in the confined GTK window.** `ConfinedWindow::pressed` calls `acted` for every key it is handed, repeats too. A person who holds Escape a little long on "Do not" closes the question with the first press; the repeats then reach the window under it, take the no back and set the count to nought. The document's next link is asked about at once, though they had just stopped it. quorra-confined leaves repeats out.

*Rule:* ADR 10654: "A window's own keys count too, a held key's repeats and a key pressed at a card do not.".
*Where:* crates/viewer-gtk/src/confined.rs:1186-1188; crates/viewer-gtk/src/confined/tabs.rs:113-122; crates/viewer-gtk/src/host/pressed_at.rs:22-27, 56-75.
*Against it:* Tried to refute: `pressed_at::watch` knows which keys are down but keeps it to itself, and the strip's controller is told of a repeat as of a press. The scripts' stop is not taken back by an act. It needs a repeat to come between two dialogues, which on X11 the server sends to whichever window has the keyboard; under Wayland it was not tried, nor was the window run.
*Test first:* confined/tests/asking.rs: after a no at IN_A_ROW_TITLE, Escape handed to the window's controllers as pressed while it is down since the dialogue; a link's question is not put. Mend: `pressed_at` says whether a key was down already, and the strip counts only one that was not.

**3442-C08, low. A press that is not taken is not said, and puts off the next one.** A press that goes on with another window's run is dropped and also moves the run's end. Whoever clicks again within their double-click time is dropped again, for as long as they go on. At the usual 400 ms this is hardly met. The time is the person's setting, and it is long for just those who need it long: at two seconds, a person who reads for one, clicks, sees nothing happen and clicks again a second later never answers. Neither toolkit's window says why.

*Rule:* ADR 10658: "Who clicks through several questions faster than their own double click has to click again"; CLAUDE.md principle 1, "No silent error swallowing".
*Where:* crates/viewer-host/src/card_keys.rs:141-150; crates/viewer-gtk/src/host/pressed_at.rs:28-54, 111-118; crates/viewer-qt/cpp/window.cpp:466-470, 491-502.
*Against it:* Tried to refute: the keyboard and a press by assistive technology are not held back, so there is a way to answer, and ADR 10658 accepts one click more. It does not say that the wait begins again with each. The unit test asserts it (the press at 450 after the one at 100).
*Test first:* card_keys.rs: presses at 0 over dialogue 1 and at 1000, 2000 and 3000 over dialogue 2, with 1500 as the time; the third is the dialogue's. Mend: a press that is not taken does not lengthen the run, and is said in the dialogue or the status line. Then a triple click ends one time after its first press, which is a choice to write down.

**3442-C09, low. In Qt a press in a list that a dialogue opened begins another run.** Qt's filter compares `widget->window()` with the dialogue. The list of a combo box is a window of its own, so a press on a row of it is not the dialogue's: `PressesOnTheWindow` notes it as window 0. A person who picks "Pages per sheet" in the print dialogue and presses Print within the double-click time is not heard. In GTK the list belongs to the dialogue's tree and its press is the dialogue's.

*Rule:* ADR 10658: "a run belongs to the window it began in".
*Where:* crates/viewer-qt/cpp/window.cpp:454-470, 517-531, 2837-2890, 5122-5174.
*Against it:* The draft's doubt 2. Tried to refute: a row pressed within the double-click time of the press that opened the list goes on with the dialogue's own run and does no harm; it is the slower choice that begins one of its own. Otherwise the two copies agree. The clock's wrap at 32 bits is handled in Rust and begins a new run in C++, which errs once in 49 days towards taking a press. Read in Qt's documented delivery, not run.
*Test first:* window.cpp, `window_checks`: over a guarded dialogue with a combo box, a press on its open list at 100000 and one on the dialogue's button at 100100; the button is pressed. Mend: go up from the pressed widget by parent, past the popup's window, to the dialogue.

**3442-C10, low. quorra-qt's scrolled words have no name and the dialogue does not point to them.** The words of a question were a label. They are now a read-only text edit without an accessible name, and the keyboard is put on the answer. What is a label still is what this reader set and what a yes does. A person who hears the dialogue may be told "Go ahead", the default, before what it goes ahead with, the host of an address among it.

*Rule:* ADR 10555, "What it costs"; CLAUDE.md, clause 14 "as far as accessibility needs it".
*Where:* crates/viewer-qt/cpp/window.cpp:218-238, 3007-3018, 5088-5100, 5204-5226.
*Against it:* The draft's doubt 8. Tried to refute: the text comes first in the order of Tab, so Shift and Tab reaches it, and Page Down reads on there. What a screen reader says of a dialogue that opens is its own choice and was not tried, hence low.
*Test first:* window.cpp, `window_checks`: the dialogue of `askAQuestion` has an accessible description that begins with the question's first line, and the text edit has an accessible name. Mend: `setAccessibleDescription` on the dialogue with the first lines, `setAccessibleName` on the words.

**3442-C11, medium. quorra's cards are not told to assistive technology at all (older than the patch).** `quorra` publishes the page's tree and what was not drawn. Its password prompt, its questions and its print panel are drawn over the page and are in no tree, and a card is no reason to publish again. A person who hears the window goes on hearing the page while Enter and Escape answer a question they were not told of: Enter sends the form or opens the link. The print question's new list is not reachable for them either.

*Rule:* CLAUDE.md, clause 14 "as far as accessibility needs it"; crates/viewer-accessibility/src/tree.rs, on what "a reader that says nothing about it to the one person who cannot see the page" does.
*Where:* crates/viewer-ui/src/bin/quorra/access.rs:32-95, 278-300; crates/viewer-accessibility/src/tree.rs:115-122; crates/viewer-ui/src/chrome.rs:4019-4060.
*Against it:* Tried to refute: `speak` asks the viewer's queries only and `Showing` compares the page; access.rs names no card. No record in the audit queue or doc/todo was found by a search for the words; an older note elsewhere may exist. quorra-confined has no bridge to assistive technology at all, which is a matter of its own and not filed.
*Test first:* viewer-accessibility: a tree built with a question up has a node of an alert dialogue's role with the question's words, its two answers, and the focus. Mend: hand `Reading` the card's lines and publish again as a card goes up and down.

## The draft's doubts

1. *The guards of the presses were never tried with a real double click.* Still so. By the code both see every press before a widget does.
   In GTK the only test asks the rule itself and not the controllers.
2. *Qt has the rule a second time.* The same rule, but for the lists a dialogue opens: C09.
3. *A long name pushes the values out, and the list has them.* The second half does not hold past 4096 bytes, and a name can do worse: C01.
4. *A new command counts as no act until it is listed.* Accepted; it errs towards one question more. Each command was walked: see below.
5. *An endless chain of script boxes in quorra-confined.* Accepted. That window is pinned to `off`, and at `off` no box of a script's that asks
   for typing and no question about scripts comes through (`asked.rs`, `forbidden`). An alert does, as an XFA notice may. It is answered at
   once and holds no key for longer than an exchange; Escape and `q` stay in reach.
6. *A worker that was taken over can run a script on a yes carried over.* Accepted, as ADR 10655 argues: the yes is for the same file, and a
   worker that lies gains no more than ADR 10554 gives it already.
7. *Page Down can pass over long lines.* Holds, and the card says otherwise: C04.
8. *A screen reader may name the buttons first.* Holds as far as the code shows: C10.

## What held

- **Commands as acts.** `Edit`, `Activate`, `SetGroup`, `GoTo`, `Extract`, a press and Enter are sent by the confined GTK window from a person's
  hand or an assistive technology's request only. Values the worker writes back into a control are written with the signals held (`suppress`),
  also for lists and drop-downs, so no `SetField` follows from them. What a page turn or a remade control causes is `CommitField` unstated.
- **Honest acts that do not count**: Escape in a field, the wheel, a tab's own click, a point measured in quorra-confined. Each is followed by
  no question of the document's, or by one question more.
- **Qt and `quorra`** do not count, by ADR 10445.
- **The yes, by hand**: an open that waits, fails, wants a password, is held by unsaved edits, is answered no, or brings the same file again;
  another tab; a new worker before and after the question about processing. No yes passes to a document it was not given to. Two documents
  under one name are told apart by `Opened`, and the window drops an answer to a question of a file that has gone.
- An event is judged after those before it in the same answer, so what a new document's scripts send behind its `Opened` is held to its own yes.
- `anticipate` is heard by both levels; `route` and `cancel_read_ahead` drop their events and give none on.
- A chain in quorra-confined: the question that waits goes with its file, and after a yes it is put and counted.
- The host that is a number: the last label decides, as the module says, and no ordinary name is caught.
- `on-3416.patch`: the list goes with its question, and the header's words match what the function answers. The count of 490 entry points is to be
  checked against what lands beside it.

## Tests that would pass with their fix taken out, or see less than they say

- `a_dialogue_takes_no_press_that_goes_on_with_another` (GTK) calls `is_its_own`; it passes with `hear_the_presses` taken out of `guard` and `watch`.
- Qt's check of a long question builds `scrolledWords` by itself; it passes with the labels back in all three dialogues.
- Qt's double click is tried from the page to a dialogue and not from one dialogue to the next.
- The panel's test has no sentence about the paper, so it does not see C03; that of the card has one line length and no Page Down (C04).
- `a_document_that_keeps_asking_is_asked_about` (quorra-confined) asks about links only (C06).

## What the rounds beside this one must know

- **3416 (lane 7).** Any new way events reach the window must be told to both levels, `scripts.heard` and `asked.admit`, in the order they came.
  `told` ends the time a yes carried over lasts, so it must be called as a command's answer is read and never as the command is sent.
  C01 may change what a loss is on its way through the pipe.
- **3412 (lane 4).** A new command that a person's hand causes goes into `is_the_persons`; one sent as a field is left does not.

## Read and not read

- **Whole**: the commit's diff; `script_level.rs`, `question_queue.rs`, `card_keys.rs`, `pressed_at.rs`; `losses.rs` and `chrome/print.rs` but for
  their older tests; both `asking.rs`; quorra-confined's `input.rs` to the shared table; `on-3416.patch`; review 3423; the four new ADRs.
- **In part**: `confined.rs` 1035 to 1255; `controls.rs` 560 to 640 and 830 to 1380; the confined window's `filling.rs`, `panels.rs`, `speaking.rs`,
  `annotating.rs`, `scripts.rs`; `asked.rs` 210 to 470; viewer-confined's `lib.rs` 1095 to 1400; `opening.rs`; `panel.rs` 520 to 800; `window.cpp`
  around each dialogue.
- **Not read**: Qt's commands beyond its dialogues, and those of `quorra`, since neither counts; `kept_edits.rs` beyond the yes it keeps;
  `courier.rs`; the C header beyond the patch; the teaching stages. Neither toolkit was run, so what a window manager or a screen reader does is
  taken from the code.

## Fix groups

- G1, what a print's question says: crates/viewer-host/src/printing/losses.rs, crates/viewer-host/src/restriction.rs, crates/viewer-host/src/print_route/panel.rs, crates/viewer-host/src/print_route/panel/tests.rs, crates/viewer-ui/src/chrome/print.rs, crates/pdf-model/src/printed.rs, crates/viewer-core/src/query.rs.
- G2, the password card counted: crates/viewer-ui/src/bin/quorra-confined/events.rs, crates/viewer-ui/src/bin/quorra-confined/tests.rs.
- G3, a held key: crates/viewer-gtk/src/confined.rs, crates/viewer-gtk/src/confined/tabs.rs, crates/viewer-gtk/src/confined/tests/asking.rs.
- G4, presses and Qt's question: crates/viewer-host/src/card_keys.rs, crates/viewer-gtk/src/host/pressed_at.rs, crates/viewer-qt/cpp/window.cpp.
- G5, quorra's cards told to assistive technology: crates/viewer-ui/src/bin/quorra/access.rs, crates/viewer-accessibility/src/tree.rs, crates/viewer-accessibility/src/reading.rs.

No two groups share a file.
