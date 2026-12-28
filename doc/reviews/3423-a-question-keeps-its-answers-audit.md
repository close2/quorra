# Review 3423 — A question keeps its answers

2026-12-27. A read-only audit of `eec567ef0` (round 3405, which mends review 3404; 46 files) in the worktree `pdf-viewer-audit3423`, by a
reader who did not write it. Nothing was built and no test was run: every finding rests on the code read, and names the test a fix round
writes first. One thing was run, a small GTK program of its own, to see what a dialogue does to the keyboard focus (C01).

Findings: [findings.json](3423-a-question-keeps-its-answers-audit/findings.json). **0 high, 4 medium, 4 low.**

| id | severity | what | group |
|---|---|---|---|
| 3423-C01 | medium | A document that keeps asking is never asked about while a field has the keyboard | G1 |
| 3423-C02 | medium | A wrong password for a linked file ends the scripts of the document that stays open | G2 |
| 3423-C03 | medium | A field that prints another value can be hidden behind eight kinds of small loss | G3 |
| 3423-C04 | medium | A font stated directly is loaded at each Tf, and glyph outlines past a font's cache are charged to nobody | G5 |
| 3423-C05 | low | A click in the side panel does not count as the person's act | G1 |
| 3423-C06 | low | A host written as a number is named as a host | G4 |
| 3423-C07 | low | The print card of quorra and quorra-confined can lose its last lines | G3 |
| 3423-C08 | low | quorra.h does not say what quorra_print_hold now answers | G3 |

**The patch may be gated as it stands, but C01 and C02 should be mended before it lands.** C01 leaves 3404-C04 open in the ordinary case of
a form, and C02 is new and fails an honest person. C03 is new too and can follow. C04 is older than the patch and is a pdf-model round's.

## The findings

**3423-C01, medium. A document that keeps asking is never asked about while a field has the keyboard.** `is_the_persons` counts `Command::CommitField` as an act of the person's, and `dispatch` then sets the count of dialogues to nought and takes back a no. A form control sends that commit when it loses the keyboard, whether or not anything was typed, and a modal dialogue takes the keyboard from it. So each dialogue resets the count that is to stop the next one. With the text cursor in a field, which is where it is when a validation notice comes, alerts follow one another without end, as before the patch. 3404-C04 is mended only for a window where no field has the keyboard. A no to the document's other questions is undone the same way; the no to its scripts stands, but the person never gets to say it.

*Rule:* ADR 10445: "After three dialogues in a row without an act of the person's between them, the window asks whether the document may go on"; CLAUDE.md principle 3.
*Where:* crates/viewer-host/src/question_queue.rs:215-227; crates/viewer-gtk/src/confined.rs:1061-1063; crates/viewer-gtk/src/controls.rs:600-632; crates/viewer-gtk/src/confined/filling.rs:573-578; crates/viewer-host/src/form.rs:320-332.
*Against it:* Tried to refute: `commits_on_leaving` returns early only for a drop-down's own list and while `suppress` is set, and `finished` makes the commit without asking whether anything changed. A probe in GTK 4.18 under Xvfb (no code of this project; scratch r3423/focus.py) shows an entry's focus controller saying `leave` at each of three modal dialogues, where the window is made active again between them. The probe did that by presenting the parent, which stands in for a window manager; without one only the first dialogue makes it leave. The confined window itself was not run. The test of the patch uses a window with no focused field, which is why it passes.
*Test first:* confined/tests/asking.rs: a form with a text field that has the keyboard, and a worker that meets each answer with an alert; the fourth is preceded by IN_A_ROW_TITLE. In question_queue.rs: a `CommitField` with `Committing::Unstated` alone is no act. Mend: count the press, the key and the edit, which are there already, and not the commit that leaving makes.

**3423-C02, medium. A wrong password for a linked file ends the scripts of the document that stays open.** At the level `ask`, `ScriptLevel::told` drops the yes at `Command::Open`, before anybody knows whether something opens. A link to a locked file is retried with `Command::Open` under the open document's own number. With a wrong password the worker's viewer says `PasswordRequired` and keeps the old document, its yes included, so it does not ask again. This side now refuses each of its runs with "nobody has said yes", and drops its beeps, notes and questions, until the tab is closed. The person did say yes. The other half errs the other way: the number stays in `arriving` after the failed open, so if a yes is given later, the next document that opens in place keeps it, which the ADR excludes.

*Rule:* ADR 10554: "The yes goes when that document closes or another opens in its place.".
*Where:* crates/viewer-confined/src/script_level.rs:53-56, 66-73; crates/viewer-gtk/src/confined.rs:904-923; crates/viewer-core/src/viewer/opening.rs:60-140.
*Against it:* Tried to refute: a cancelled prompt sends no `Open`, so only a password that was tried and is wrong, or an open that fails or is not followed because of unsaved edits, does it. `Reopened` puts a yes back, but is sent for a new worker only. The core answers the open without touching the consent of the document that stays. The way out is to close the tab and open the file again. It is new with this patch. The second half needs a worker that lies or two linked opens in one tab.
*Test first:* script_level.rs: at `Ask`, a yes for ONE, told `Open(ONE)`, heard `PasswordRequired`; `runs(ONE)` is still true. The same with `OpenFailed`. Then: failed open, a yes, an `Opened(ONE)` nobody sent for; `runs(ONE)` is false. Mend: take the yes at `Opened`, and forget `arriving` when the open's answer has been read without one.

**3423-C03, medium. A field that prints another value can be hidden behind eight kinds of small loss.** `by_kind` names the first eight kinds in the order they are met, and `losses_of` puts a page's annotations before its fields. An annotation's kind begins with its subtype and reason, so one page with eight different undrawn annotations uses up all eight lines. A field that "prints something else than its value", an amount or a name, is then only one of "N marks of M further kinds". Both GTK windows show every loss under the question. `quorra`, `quorra-confined`, `quorra-qt` and the C interface throw that list away and do not say that there is one, so there the person says yes to a wrong printed value without having been told. Where two fields or more are of one kind, their names and values are not shown there either.

*Rule:* ADR 10555 (at most eight kinds, the rest counted); CLAUDE.md principle 1, "No silent error swallowing".
*Where:* crates/viewer-host/src/printing/losses.rs:298-345; crates/viewer-core/src/query.rs:1276-1291; crates/viewer-host/src/print_route/panel.rs:549-556; crates/viewer-qt/src/host/printing.rs:444-452; crates/viewer-ffi/src/window.rs:1378-1384; crates/viewer-ffi/src/session/printing.rs:158-160.
*Against it:* Tried to refute: ADR 10555 states the limit of eight as a choice and does not rank the kinds. At a no, `declined` lists every loss; at a yes nothing does. Before the patch each loss was in the question of these windows. The C interface has no part for `each`. The case needs eight different reasons before the field, which is not common.
*Test first:* losses.rs: eight losses of eight annotation kinds on page 1 and then one field "where its value is"; the question contains "a field prints something else than its value" or that loss's sentence. Mend: the kinds about a field's value first, a line that says where the rest can be read, and a part for `each` in C.

**3423-C04, medium. A font stated directly is loaded at each Tf, and glyph outlines past a font's cache are charged to nobody.** This is the draft's doubt (audit-queue 3405-N01), with its cause. The test page states its font directly in /Resources. Such a font has no key, so `load_font` loads it afresh at every `Tf`, and each load has an outline cache of its own: 3 000 `Tf` of six letters are 18 000 outlines. It has nothing to do with the face being this machine's. (1) An honest page of this kind pays a font load and the font's bytes for each `Tf`; those bytes are charged, so it is refused in the end. (2) The outlines are charged to nobody. A font's cache is bounded at 64 MiB, but for each font, and past the bound `keep_outline` keeps nothing, so each shown glyph makes an outline of its own that the display list holds. The comment in list_budget.rs, that a glyph's outline "is built once per font and never comes through here", is false in both cases. A small file with many fonts, or one font with large outlines, therefore passes MAX_LIST_BYTES unseen and ends at the worker's address-space limit, as a dead worker and not as a named refusal. Older than the patch.

*Rule:* CLAUDE.md principle 3: "Explicit memory and time budgets guard against decompression bombs, xref cycles, and pathological content"; ISO 32000-2 §7.8.3 (a font named in a resource dictionary); ADR 4487.
*Where:* crates/pdf-model/src/content/font.rs:1184-1200, 1300-1308; crates/pdf-model/src/content/run/text_ops.rs:124-138; crates/pdf-model/src/content/list_budget.rs:399-405; crates/pdf-model/src/content/resident.rs:223-244; crates/pdf-font/src/loading/drawing.rs:231-242, 837-853; crates/pdf-font/src/loading.rs:66.
*Against it:* Tried to refute: `charge_font` says why outlines are not charged there (a page's refusal must not depend on the pages read before it) and is right for a cache that earlier pages filled; an outline this page's own list holds, counted once by its address, does not depend on them. ADR 9925 made the account of a direct font one and left its loading alone; the doc comment counts no corpus file that states a font so. A font with a number is loaded once and its glyphs share their outlines, so ordinary pages are not touched. The total was reasoned from the code and the draft's measured numbers; no hostile file was made. The 4 GiB limit of the worker is a last stop, which is why this is not high.
*Test first:* pdf-model: a page with a direct /Font and 3 000 times `BT /F 9 Tf (Honest) Tj ET` holds six distinct outlines and charges one font. And a page whose font's outlines pass MAX_OUTLINE_BYTES, each shown many times, is refused as ListBytes. Mend: keep a direct font for the page under the digest `FontOrigin::Stated` already takes, and charge each distinct outline the list holds once, by its address.

**3423-C05, low. A click in the side panel does not count as the person's act.** The side panel sends `Command::Activate` for an outline entry and `Command::Extract` for an attachment. `is_the_persons` lists neither, and a click there is no key and no press on the page. Four outline entries with links, clicked one after another, bring the question whether "this document" may keep asking. After a no, each further click is declined with the sentence that the person stopped the questions, until they press on the page or a key.

*Rule:* ADR 10445: "its other questions are declined until the person acts in the window again".
*Where:* crates/viewer-host/src/question_queue.rs:215-227; crates/viewer-gtk/src/confined/panels.rs:467-473.
*Against it:* Tried to refute: `pressed` counts keys of the window and `dispatch` counts the listed commands; neither sees these. A key anywhere gives the count back, hence low.
*Test first:* question_queue.rs: `is_the_persons` is true for `Activate` and `Extract`; confined/tests/asking.rs: four outline links activated in a row put four link questions.

**3423-C06, low. A host written as a number is named as a host.** `http://2130706433/`, `http://0x7f000001/`, `http://127.1/` and `http://0300.0250.1.1/` are names to RFC 3986, since none is a dotted IPv4 address of its grammar. The program that opens the link may read them as IPv4 addresses: the first three are then this machine itself. The question says "The host this goes to: 2130706433" and gives no warning, where the module promises that such an address is said to have no host that can be told.

*Rule:* RFC 3986 section 3.2.2; the module's own rule: "A host is named only where every reader of the address finds the same one.".
*Where:* crates/viewer-host/src/policy/address.rs:9-12, 40-68; crates/viewer-host/src/submit.rs:347-370.
*Against it:* Tried to refute: `check_name` allows letters, digits and hyphens and asks nothing of the last label. The host is shown as written, so nothing false is printed; what is missing is the warning. What a browser makes of such a host is known from its URL rules and was not tried here.
*Test first:* address.rs: `goes` answers Unclear where the last label is all digits, or begins with 0x, and the host is not four decimal numbers of 0 to 255 without a leading nought.

**3423-C07, low. The print card of quorra and quorra-confined can lose its last lines.** The patch shortens the question card and not the print card. `print_card` draws every wrapped line from the top and is not told the window's height as a limit. Eight kinds of up to 400 bytes each come to some forty lines, about 670 logical pixels beside the rest, so in a window 600 high the lines at the end are off the card. At the end stand the notice that the job may be cut or scaled on the paper, what a yes does, and the keys. Nothing says that something is missing.

*Rule:* ADR 10555 (what is cut is said to be cut).
*Where:* crates/viewer-ui/src/chrome/print.rs:30-85; crates/viewer-host/src/print_route/panel.rs:671-674, 737-748; crates/viewer-host/src/printing/losses.rs:302.
*Against it:* Tried to refute: the size is worked out from TEXT_SIZE 12, a step of 1.4 and some 100 characters a line, not drawn. Ordinary sentences take one or two lines and fit; it needs long ones, which a worker can send, or a low window. Before the patch the card had a line for every loss, so this is better than it was.
*Test first:* chrome/print.rs: a card of eight 400-byte reasons at 800 by 600 has its keys line inside the window, and a line that says how many are left out.

**3423-C08, low. quorra.h does not say what quorra_print_hold now answers.** Two sentences on `quorra_print_hold` are out of date. "Each mark is named with its page and object number": at ASK a mark is now named so only where it is the only one of its kind. And QUORRA_NO_ANSWER now also comes, at every level, PROCEED too, where a page has not been answered for yet; the job is then not over and the caller asks again. A caller who follows the header ends the job.

*Rule:* CLAUDE.md principle 1 (every public item documented); ADR 10459.
*Where:* crates/viewer-ffi/include/quorra.h:1289-1299.
*Against it:* Tried to refute: no viewer the C interface makes today answers later, so the second is about a case that cannot come yet. The draft names it itself, and round 3416 has been told.
*Test first:* None: the header's words. A check that reads the header for the part C03 adds would cover the first.

## The draft's doubts

1. *A glyph's outline is charged to no budget, and each had one of its own.* Right, and the cause is found: C04. The page of the test
   states its font directly, and such a font is loaded again at each `Tf`. The guess that the face taken from this machine matters is wrong.
2. *A yes for a run is the worker's and not the document's.* Accepted, as ADR 10554 argues. What takes the yes away is C02.
3. *`InARow` is in the confined GTK window only, and counts from nought at each act.* Accepted for the other windows, as ADR 10445 says why.
   That the dialogues themselves count as acts is C01.
4. *A double click may reach the next dialogue.* Still so, older than the patch, and open as 3405-N02. Not filed again.
5. *`quorra.h` says nothing of `NO_ANSWER` at `PROCEED`.* Holds: C08.

## What held

- A long word or address is cut in its middle and said to be; isolates stay balanced, and the line with the host is always in the part kept.
- The host line: user information, a second `@`, a backslash, controls, a percent sign, IPv6, an empty host, letters outside ASCII and a scheme
  without `//` each give the right host or none. `javascript:`, `file:` and `tel:` never reach the question.
- No run starts at `ask` before a yes or after a no, runs asked for during a query included. The level is noted when a command's answer is
  read, so commands sent ahead do not open a gap.
- The question that comes first waits at the head of the line. It goes with its tab, and the stopped ones are answered no.
- A search begun twice, turned round, stopped, or begun as another document opens is told apart by its commands.
- A print and a copy wait for what is not heard yet, at `print` too.
- The joins with round 3401 in `confined.rs`, `dispatch.rs` and `window.rs`: the hunks stand side by side and no wrong merge was seen.

## Tests that would pass with their fix taken out, or see less than they say

- `a_document_that_keeps_asking_does_not_hold_the_window` has no field with the keyboard, so it does not see C01.
- `an_honest_mark_is_counted_as_what_it_takes` bounds the count from above only. An element counted too small passes; that is its stated aim.
- `a_search_begun_twice_goes_on` tells `Steps` of its commands by hand, so it stays green if `send_held` stops doing so.

## What round 3416 must know

- `ScriptLevel` takes the yes at `Command::Open` (C02). A change to when viewer-core says `Opened`, `PasswordRequired` or `OpenFailed`, or to
  what `Reopened` carries, changes whose scripts run in the window.
- A new command that a person's hand causes must be added to `is_the_persons` (C01, C05).
- The save numbers in `Event::Saved`, `Appended` and `FreshCopy` meet this patch in `dispatch.rs` without conflict.
- C08 is the text for `quorra_print_hold`; C03 may add a part to the same section.

## Not read

- The loops that wait for a print in GTK, Qt, `quorra` and C: that Escape or Cancel ends the wait is taken from the ADR and the diff.
- `quorra-confined`'s events and `print_route/panel.rs` beyond what the patch touches; the confined window's `files.rs`, `media.rs`,
  `courier.rs` and `heard.rs`; viewer-confined's `relay.rs`; `kept_edits.rs`; `resume.rs`; Qt's dialogues beyond printing.
- The C header beyond its print section, the fuzz targets, and the teaching stages the draft lists for re-reading.

## Fix groups

- G1, dialogues in a row: crates/viewer-host/src/question_queue.rs, crates/viewer-gtk/src/confined.rs, crates/viewer-gtk/src/confined/panels.rs, crates/viewer-gtk/src/confined/tests/asking.rs.
- G2, how long a yes for scripts lasts: crates/viewer-confined/src/script_level.rs, crates/viewer-confined/src/window_runners.rs, crates/viewer-confined/src/asked.rs.
- G3, what a print says it loses: crates/viewer-host/src/printing/losses.rs, crates/viewer-host/src/print_route/panel.rs, crates/viewer-qt/src/host/printing.rs, crates/viewer-ui/src/chrome/print.rs, crates/viewer-ffi/src/session/printing.rs, crates/viewer-ffi/src/window.rs, crates/viewer-ffi/include/quorra.h.
- G4, a number for a host: crates/viewer-host/src/policy/address.rs.
- G5, a font stated directly and its outlines: crates/pdf-model/src/content/font.rs, crates/pdf-model/src/content/list_budget.rs, crates/pdf-model/src/content/resident.rs, crates/pdf-model/src/content/text/paint.rs.

No two groups share a file.
