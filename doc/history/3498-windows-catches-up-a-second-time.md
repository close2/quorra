# 3498 — Windows catches up a second time: saving, What I Changed, the bar of a task

2026-12-30, `pdf-viewer-lane4`, `round-3498` on `1c0704e01`. What the other windows got since the first time (3481), brought through the C interface.

- **Ctrl+S goes into the open file on Windows too** (ADR 11320). Windows permits the swap in one step, by the rename the standard library makes, and every refusal leaves the file as it was and the save beside it with the
  reason. Tried on a Windows 11 machine: a file that somebody reads, one another program holds, one with a second name, one changed outside, a save stopped before the swap, and what Windows keeps of a file besides its bytes.
- **The first save asks, *Save Goes* and `--save=` are there, and what was not saved is offered after a crash** (ADR 11321). These are lines above the page, so no call was new for them. `NativeWindow::saves_into_the_file` is gone.
- ***What I Changed* stands in the panel, and *Undo* and *Redo* say what they will do** (ADR 11322). Five new calls.
- **The bar of a task lies over the page, which stands still** (ADR 11323), for all six tasks. One new call. No structure changed, so the interface's revision stays.
- **The check of the window** saves into the file and reads it again, saves one that another program holds, takes a change out of the middle and brings it back, and ends a window by its number with a change in it and opens
  again. On its last run the step took three and a half of its 24 minutes, so the limit stands.
- **CI runs the save's own tests on Windows**, since whether a name can be taken from a file in use is Windows' to answer.

- **Left.** Nobody has seen the window yet: the check's new lines and photographs are CI's. The strip of tabs, title and author, and the shorter errands are not in it. On Windows a power cut in the moment after the swap
  may bring back the old file, whole (ADR 11320).

- **CI's first look at the window**: 117 lines held and 10 did not. All ten were the check's own and not the window's. Three of its helpers called what they look for `$like`, which inside `Wait-For` is that function's own block, so they
  found nothing that was there; and it asked for a task *Pages*, which no window offers yet. The photographs showed one fault of the window: the second line of a change stood beneath the button that
  unfolds it, and the keyboard's frame cut it. It stands beneath the sentence now and off the frame, and the check has a line for it.

**Gates.** On `1c0704e01` with this round's changes. Clippy with every target and warnings as errors over `viewer-ffi`, `-host`, `-qt`, `-gtk`, `-ui`, `windows-sandbox` and `pdf-vfs`, rustdoc over the four of them this round
edits, the Windows lint, formatting and `tools/dotnet-check.sh`: exit 0. The tests of those four crates: 1495 run, 1494 passed; the one is the C program's count of row kinds and acts, which wanted the new numbers and passed with them.
On a Windows 11 machine, cross-built: the save's and the kept list's tests 12 run, 12 passed; the window's behind the C interface about both, the list of changes, the line and the bar 14 run, 14 passed; `windows-sandbox` 4 run, 4 passed. There
too the window's own project builds with its markup, exit 0, and `check-winui-window.ps1` parses without an error. The documents' tests: 612 run, 610 passed; the two wanted this paragraph and the teaching stages read, and passed once they were. Not run: the
window itself and its check, which need a desktop and are CI's; the tests of the Qt, GTK and own-drawn windows, which were linted alone; every walk and the clocks.

On the joined tree with `train-4` (3496's plain words): clippy over the viewer crates, the Windows lint and `tools/dotnet-check.sh`, exit 0; `viewer-host`, `-ffi` and `-core` 2574 run, 2574 passed, `plain_words` among them; Qt, GTK and
own-drawn under Xvfb 909 run, 908 passed, the one being GTK's `shift_a_converts_in_the_worker_and_shift_escape_ends_it`, which passed alone three times of three; the documents' tests 612 run, 612 passed. The mended window's project was built with
its markup on the Windows 11 machine, exit 0; the mended check parses there, and its three helpers find what they are given where the old one finds nothing. The check itself has not run again.
