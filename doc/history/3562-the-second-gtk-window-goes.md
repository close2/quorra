# Session 3562 — the second GTK window goes, and a worker's side learns the order of pages

2027-01-02. Lane 3, stage W round 8. ADRs 11715 to 11724.

## What was done

- **Pages that are moved, over a worker.** The worker says the order of its pages with each answer that changed it, and the lists, the small pictures, the finds and the comments are asked again (ADR 11715).
- **What was wrong over workers only.** A page that crosses as pixels is drawn beside the answers (ADR 11716), a picture says under which ink it was made (ADR 11717), a link's `/NewWindow` opens a tab with a worker of its own
  (ADR 11718), and a page that takes long is said, with Escape to end its worker (ADR 11719).
- **The steps of the drive that were wrong over workers only** pass: `82-zoom-stand-in`, `82-retained-page`, `82-zoomed-window`, `100-presentation-switched` and `errand-as-it-was-mouse`. A page zoomed until it is drawn as its
  window had stood at half its size until the next command, since a page that was still drawn was taken for one that was still read (ADR 11716).
- **Errands over workers** (ADR 11721), and the archive's three steps with them.
- **The former window of GTK is gone** (ADR 11723).
- **A fault of safety, found in the ordinary window over a worker and mended**: the bytes a worker handed over as a save were written without a look at them (ADR 11720).
- **A limit the ordinary windows lacked**: a document that keeps asking is stopped, in GTK, Qt and the C window (ADR 11722).
- **A close right behind a change asks, and an arrow key leaves a page that is read for long**, though the worker has not answered yet (ADR 11724).
- **The comments of pages that changed places** are read again, in one process and over a worker: with as many pages as before, each page's comments stayed listed under the page's old number.

Who holds each behaviour that the former window's tests held, file by file, is the table in ADR 11723.

## What is left

- *Bookmarks and files* of a document over a worker lists the files a page names and not every file in it: no message asks the worker to go through the whole document for them. The test says so.
- `quorra` has no limit for a search that is begun again by the document, and Qt and the C window do not count the keys that are held down. Both are of the rounds that take those windows over workers.
- While a page is drawn by its worker, the pixels the window already has can cross once more.
- `quorra-gtk` ended once in cairo, in one of four drives, while the step about who signed was open: a write into a value cairo keeps for an empty clip. It came in none of 18 launches after it, which did not reach that step. The cause is not known.

**The drive**, every step of `quorra-gtk` over workers: 136 work, 8 are wrong, 43 are not offered and 5 are to be looked at. The 8 are those that session 3553 found wrong in one process too
(`20-tab-order-and-save`, `46-script-alert`, `47-script-response`, `68-script-pointer`, `73-list-arrows`, `74-combo-arrows`, `66-signature-policy`, `66-signature-policy-altered`), and were not looked into here. None is wrong over workers only.

**Gates.** On the tree joined with the tenth train: format, clippy with warnings as errors, the lint for Windows, rustdoc and the fuzzers' check are clean. The tests of the twelve crates concerned pass, 8713 of 8713, and the GTK
window's own suite again over workers, 211 of 211. Conformance passes whole. `launch_path`, counted rows alone, since this machine has no clock bands: 49 of 49 in band in one run; three others had one or two rows out by a small margin, never the same set.
`confined_path` is red in eight rows of the worker's instructions, all eight red on the commit before; its byte rows went up by the eight bytes of ADR 11717 and their bands with them. The corpus walks, the clocks and `turn_path` were not run.
