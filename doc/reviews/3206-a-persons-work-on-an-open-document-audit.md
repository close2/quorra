# Review 3206 — a person's work on an open document: filling, marking, undoing, saving, searching

2026-12-22. A read-only audit of `d836292e2`, for what changed since `b4fb6627c` in the code a person's edit goes
through. It was worked in the worktree `pdf-viewer-audit3206`. Nothing was built or run. Each finding is evidence from
reading the code and the standard, and each names the failing test a fix round writes first.

Findings: [`3206-a-persons-work-on-an-open-document-audit/findings.json`](3206-a-persons-work-on-an-open-document-audit/findings.json),
`3206-W01` to `W25`: **25 findings: 3 high, 13 medium, 9 low.**

## The question

Is work lost or changed without a word? Is what is written what is shown? Is a restriction asked about in the one
policy place, and can the reader turn it off? Do the windows and the C interface answer one act alike? Does work on
the window's thread grow with the document?

## Where the findings gather

- **Readers that ask the file and not the session** (W02, W03, W10, W14, W17). ADR 8165 gave the page's annotations as
  this session shows them one reader. Five others still read `/Annots`, so an annotation a person deleted, moved or
  rewrote is answered, walked, replied to or sent to a server as the file had it.
- **One place for something each document or act has its own of** (W01, W04, W06, W07, W12). A question, a held
  annotation, a set of levels: each is kept once for the window, and a second act or another tab finds the first
  one's.
- **A control that shows what the field does not hold** (W21, W22, W23, W24). Where a toolkit control stands over a
  field the page draws nothing, so the control is the value as far as a person can tell. The choice fields are written
  back in neither toolkit window as they should be.
- **The confined GTK window's own key list** (W16, W19, W20). It gained every edit, and neither undo nor the shared
  meaning of Escape.
- **What arrives late** (W11, W13, W15): a yes, a save's script and an imported file's pages each miss something the
  ordinary road does.

## The findings

| id | severity | what |
|---|---|---|
| W01 | high | A second question replaces the first in Qt, `quorra` and the C interface's window, so a yes given to one act is spent on another. |
| W02 | high | Free text drawn on a page on the screen that is not the current one is written on the current page. |
| W21 | high | The Qt window shows a drop-down list with no value as holding its first option, and that option cannot then be chosen. |
| W03 | medium | A free text or attachment moved or deleted this session is still answered where the file had it. |
| W04 | medium | `quorra` keeps the held annotation across a change of tab, and Delete then deletes in the other document. |
| W06 | medium | An import or remote document asked about over full screen names no document, and may be resolved against another. |
| W11 | medium | A signed revision opened after a question is no longer read-only. |
| W12 | medium | A C session gives one document's restriction levels to another, or loses them. |
| W13 | medium | A field a save's script changes is saved and not redrawn. |
| W15 | medium | An imported file with `/Pages` fills fields and adds pages without the reader's level being asked. |
| W17 | medium | A submission that includes annotations sends the deleted ones, and the others as they were before the session. |
| W19 | medium | Escape in an idle confined GTK window ends the worker and drops the unsaved work. |
| W20 | medium | The confined GTK window has no undo or redo. |
| W22 | medium | A GTK list or drop-down list keeps its old choice after an undo, a reset, an import or a script. |
| W23 | medium | After a script rewrites a field's options, the Qt and GTK controls list the old ones and pick another item. |
| W24 | medium | In the Qt window the caret of a multi-line field whose text has carriage returns goes back to the start at every update, so typing lands there. |
| W05 | low | Delete removes a held annotation that is no longer on the screen. |
| W07 | low | The C window's free text editor and offered removal do not say which document they are about. |
| W08 | low | A document whose name is near 255 bytes can never be saved. |
| W09 | low | Two lines of a rich note run together at `<br/>`. |
| W10 | low | Tab passes over annotations added this session, and the focus ring stays where a moved one was. |
| W14 | low | A reply is placed where its annotation used to be, and an imported one can answer a deleted annotation. |
| W16 | low | The confined GTK window does not open a file's own free text for editing until the person has drawn one. |
| W18 | low | A lone carriage return in a submitted value is not sent as a line break. |
| W25 | low | A Qt multi-line field or list left for the find bar or a panel is not committed, and Escape keeps the text. |

## What holds

- **The log.** Undo and redo replay the surviving prefix, and every kind of edit has its arm; an import, a reset and a
  chosen file each replace what they should.
- **The writer.** The incremental update keeps the producer's bytes, and states what it could not write.
- **The policy place.** Core asks each restricted act once, at the level set for it, with off the default; W15 is the
  one road found around it, and W12 the one place the levels are kept wrongly.
- **Tabs in GTK and Qt.** Typing, notes and levels are parked with their document.
- **Search.** It reads a page at a step in every window, and a changed field is found by its new text, W13's apart.
- **Launch.** Nothing on the edit path was found to run before the first page.

## What was read, and what was not

Read whole or nearly so. **`viewer-core`:** `viewer.rs` and its modules (of `printing.rs` one passage), `open.rs` and
its edits, destinations, fragments, pages and magnification, `interact.rs`, `select.rs`, `readback.rs`, `search.rs`,
most of `command.rs`. **`pdf-model`:** the `view` modules for edits, fields, actions, markup, comments, annotations,
writing, attachments and scripts, `submission.rs`, `forms_data.rs`, `form.rs`, `restriction.rs`, `popup.rs`,
`tab_order.rs`. **`viewer-host`:** saving, annotating, typing, forms, questions, documents, presentation, submission,
restriction, keys, most of `policy.rs` and `panel.rs`. **`viewer-ffi`:** the calls for edits, forms, pointer,
commands, questions and events, and the session and window behind them. **The windows:** `quorra`'s dispatch, filing,
typing, find, sidebar and window; the confined windows' exchange, typing, asking and panels; GTK's and Qt's host
modules for the same acts, and GTK's `controls.rs`; Qt's `window.cpp` at its input, find bar, controls, notes,
dialogues and updates.

**Not read:** `pdf-model`'s `annotation.rs`, and `appearance.rs` and `variable_text.rs` but for what changed or a
finding needed; `pdf-syntax`'s `write.rs` after its opening; `viewer-core`'s `event.rs`, `report.rs`,
`accessibility.rs` and `scripting.rs`, and most of `query.rs`; `viewer-host`'s `policy.rs` from line 2500 and its
modules other than `document_acts.rs` and `errors.rs`, `password.rs`, `measuring.rs`, the end of `loading.rs` and of
`panel.rs`; `viewer-ffi`'s `answers.rs`, `settings.rs`, the popup, panel, page and structure reads, and the second
half of `host.rs`; the confined GTK window's media, archiving and speech; about half of Qt's `window.cpp`, which is
its panel models, painting, print dialogue and chrome; the Windows application, read only at its dialogues and
controls. The tests were read only beside a finding. W23 is not settled for the Windows application.

W21 rests on one fact about Qt that no file here states: a combo box makes the first item added to it current. The
finding's test shows it at once.

Not filed again: what the queue and the earlier reviews hold, Qt's dimmed read-only controls (ADR 8273 leaves them to
a Qt round), and the subjects of round 3188.

## Fix groups

1. **G12-a-choice-control-shows-the-fields-choice** (W21, W22, W23, W24, W25): `viewer-qt`'s `cpp/window.cpp`,
   `host/react.rs` and `host/forms.rs`; `viewer-gtk`'s `controls.rs`.
2. **G1-one-question-at-a-time** (W01, W06, W07): `viewer-host`'s `presentation_pump.rs`, `native_window.rs` and
   `native_window/requests.rs`; `quorra`'s `dispatch.rs` and `presentation.rs`; `viewer-qt`'s `host/questions.rs`;
   `viewer-ffi`'s `window.rs`, `window/{owed,annotating,shown}.rs` and header; the Windows application's `Dialogs.cs`.
3. **G2-marks-on-the-page-they-were-put-on** (W02, W03, W10, W14): `viewer-core`'s `viewer/editing.rs`,
   `viewer/answers.rs` and `open/edits.rs`; `pdf-model`'s `view/markup.rs` and `view/annotations.rs`; `viewer-host`'s
   `annotating.rs`.
4. **G3-the-held-annotation-is-its-documents** (W04, W05): `quorra`'s `app.rs` and `window.rs`; `annotating.rs`, so
   after G2.
5. **G11-the-confined-gtk-windows-keys** (W19, W20): `viewer-gtk`'s `confined.rs` and `confined/tests.rs`.
6. **G10-a-submission-says-what-the-session-shows** (W17, W18): `pdf-model`'s `submission.rs`.
7. **G6-what-a-late-yes-and-a-save-script-leave** (W11, W13): `viewer-core`'s `viewer.rs` and
   `viewer/{opening,signed_revision,editing}.rs`; `pdf-model`'s `view/script_sites.rs`. After G2, which shares
   `viewer/editing.rs`.
8. **G8-an-import-of-pages-asks** (W15): `viewer-core`'s `viewer/outcomes.rs` and `interact.rs`.
9. **G7-the-c-sessions-levels-per-document** (W12): `viewer-ffi`'s `session.rs`, `session/{policy,documents}.rs` and
   header. The header is G1's too, so not beside it.
10. **G4-names-a-save-can-take** (W08): `viewer-host`'s `saving.rs`.
11. **G5-the-text-of-a-note** (W09): `pdf-model`'s `popup.rs`.
12. **G9-the-confined-gtk-windows-free-text** (W16): `viewer-gtk`'s `confined/annotating.rs`, and a comment in
    `annotating.rs`, so after G3.

But for the orders named, no two groups share a file.
