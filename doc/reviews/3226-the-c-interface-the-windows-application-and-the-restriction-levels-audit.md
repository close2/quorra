# Review 3226 — the C interface, the Windows application and the one place a restriction is asked

2026-12-22. A read-only audit at `4270a794a`, the tip of `land-O` when it was read; the brief named `d836292e2`, the
same tree before a rebase. It was worked in the worktree `pdf-viewer-audit3226`. Nothing was built or run, so each
finding is evidence from reading the code, and each names the failing test a fix round writes first.

Findings: [`3226-the-c-interface-the-windows-application-and-the-restriction-levels-audit/findings.json`](3226-the-c-interface-the-windows-application-and-the-restriction-levels-audit/findings.json),
**11 findings: 0 high, 6 medium, 5 low.** The ids run from `3226-J02` to `J16` with gaps: the missing five are
defects that review 3218, which ran beside this one, had already filed.

## The question

What can a C caller, a slow answer or a second document do to this boundary: a null or freed handle, a wrong length, a
string that is not UTF-8, a panic; and is a restricted operation asked once, in one place, and carried out on the thing
that was asked about.

## Where the findings gather

- **The question is right and the act that follows is not** (J16, J02). The core answers for the document the question
  named. The windows then write the result beside whichever document is in front, and a print ended from the keyboard
  leaves its question behind.
- **What a document names is read and shown as it comes** (J04, J07, J08). A file beside the document is read whole with
  no size and no check that it is a file. Seven questions print the document's own string with its direction characters.
  The list of endings a machine *runs* does not know the Windows ones.
- **The shared rules speak for the desktop they were written on** (J06, J08, J09). The C window took them over with
  `xdg-open` in the sentences, and with buttons that do not say what the sentence beside them says.
- **The header is ahead of, or behind, the code** (J03, J13, J14).

## The findings

| id | severity | what |
|---|---|---|
| J02 | medium | A print ended with P while its losses are being asked about leaves the question. Its yes then owes a print that is over, and until then every fetch is declined because "another question" waits. |
| J03 | medium | `quorra_print` and `quorra_print_placed` answer 2 for a number that is not finite. The header promises 8. |
| J04 | medium | An import's file and a linked or launched file are read with no bound and no check for a regular file, on the window's thread. A FIFO beside the document stops the window for good. |
| J07 | medium | Seven of the policy's questions show the document's string raw. ADR 8271 cleaned two. |
| J08 | medium | The list of endings a handler runs lacks `lnk`, `url`, `hta`, `js` and ten more that a Windows shell runs. |
| J16 | medium | A conversion, a kept attachment and, in `quorra`, a save are written beside the document in front and not beside the one the question was about. A granted print gets no page. |
| J06 | low | The Windows question's buttons say "Allow" and "Decline" where the question's text explains "Go ahead" and "Do not". |
| J09 | low | Questions and a warning name `xdg-open` and the desktop portal in windows that use neither. |
| J10 | low | One sentence of the policy module holds a run of 26 spaces. |
| J13 | low | Nine sentences of the header and of the documentation beside it that the code does not bear out. |
| J14 | low | Most entry points build a slice from a caller's length without the check four of them make. |

## What holds

- **Null, strings and kinds.** Every entry point read tests its handles and out pointers before it uses them, refuses a
  string that is not UTF-8 without repair, and answers an unknown code as an unknown kind. A handle freed or passed
  twice is undefined behaviour, and the header says so.
- **Ownership on the error path.** The calls that consume a handle test everything they can refuse first, so a refusal
  leaves the handle with the caller, as the header says.
- **A panic** ends the process at `extern "C"`; none crosses into the caller.
- **The structures.** Header, Rust and C# agree on the order and the width of every field read, a C `bool` is one byte
  on both sides, and `header_and_interop_agree` holds it.
- **Reads that carry no level.** `quorra_selection_text` and `quorra_page_text` are documented as the readback and not
  the copy (ADRs 2844, 2087); the copy is asked.
- **The levels.** A level changed while a question is out does not change the question; the answer does what was asked.
  The refusal "that group is locked" follows the level (ADR 4008).
- **The Windows application's threads.** The library is called from the interface thread alone, and the strings and
  handles it hands over live long enough.

## Already filed, and still so at this commit

These were met and are not filed again.

- By 3218: a file question's answer goes to the document in front (H07), a second question replaces the first (H08),
  stale layer switches (H06), the removal card outside the queue (H12), Ctrl+D unreachable on Windows (H23), and a lost
  pointer capture (H25). On H23 a fix round should know that `Keys.cs` has no arm for D at all, so Ctrl+Shift+D does
  not reach the library either; the window's "not in this window yet" is the next thing it would meet. On H12,
  `OnRemoveAttached` and `OnAttachToPage` are also `async void` with no `try`.
- **2396-I01 is high and still true**: `QuorraWindow.CarriesText` omits `LIST_OPENS`, `OPEN_FILE` and `OPEN_URI`, so
  in the Windows window an allowed link, launched file or clip is handed on as an empty string.
- 2325-Y02, 2342-H03, 3174-H25 (`quorra_set_view` takes a scroll that is not finite), 3206-W01 and W12 (one record of
  departures for all of a session's documents), 3215-A13 and A15.
- 2501-I09 is half repaired: the sizes given to `with_capacity` are now bounded, and J14 is the other half.

## What was read, and what was not

Read whole: `viewer-host`'s `policy.rs` and its submodules but for one test file, `native_window.rs`, its
`requests.rs` and `restriction.rs`; `quorra.h`; of `viewer-ffi` the entry points for the host, print jobs, window
calls, events, edits, queries, rendering, commands, conversion, page reads and popup reads, `status.rs`, `session.rs`
and its policy, editing, printing, reports, archiving, documents, frames, navigation and scripts, `settings.rs`,
`keyboard.rs`, `events.rs`, `window.rs` and most of its submodules; all of `Quorra.App`; `Native.Window.cs` and
`Structs.cs`. Of the callers of the policy: `quorra`'s `files.rs` and the parts of `dispatch.rs` that ask or answer,
`quorra-confined`'s `asking.rs`, `sending.rs` and most of `events.rs`, and the confined GTK window's `asking.rs`,
`files.rs`, `media.rs`, `saving.rs` and `scripts.rs`. The code of `pointer.rs` and most of `forms.rs` was read
without its comments.

**Not read whole:** `viewer-ffi`'s `kinds.rs`, `answers.rs`, `panels.rs`, `reads.rs` and `form.rs`, the panel,
structure, collection and layout reads, the window's picture, placement and wheel parts, the C programs and most of the
Rust tests; the other `Quorra.Interop` files and `Quorra.Chrome.Tests`; the GTK and Qt `host.rs`. The changes since
2026-12-04 were not walked commit by commit: the files were read as they stand.

## Fix groups, in order

1. **G1-the-question-and-its-document** (J16): `viewer-host/src/native_window.rs`, `archiving.rs`; `viewer-ui`'s
   `quorra/dispatch.rs` and `files.rs`. Shares its files with 3218's G1 and G2; H07 is the same idea and belongs in the
   same round.
2. **G4-the-policy-files** (J04, J07, J08, J09, J10): `viewer-host/src/policy.rs`, `policy/{launched,document_acts,media}.rs`,
   `native_window/requests.rs`, `saving.rs`, and `quorra/files.rs` after G1.
3. **G2-the-c-window** (J02, J06): `viewer-ffi/src/window.rs`, `window/owed.rs`, the header, then the C# dialogue.
   3206's G7 and 3218's G4 touch the same files.
4. **G3-the-header-says-what-the-code-does** (J03, J13, J14): `quorra.h`, `viewer-ffi/src/abi/*.rs`, `events.rs`. After
   G2, since both edit the header. 3174-H25 fits here.
