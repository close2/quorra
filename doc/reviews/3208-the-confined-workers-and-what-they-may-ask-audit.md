# Review 3208 — the confined workers, and what they may ask

2026-12-22. A read-only audit of the boundary between this program's confined workers and the
processes that start them: `viewer-confined`, `pdf-sandbox`, `confined-transport`, `pdf-script`,
`pdf-script-worker`, `pdf-media-worker`, `windows-sandbox`, `darwin-sandbox`, `inherited-descriptors`,
`pdf-vfs`, `pdf-fuse`, `pdf-projfs` and `windows-projection`, and the host code that takes their
answers. It audits main at `d836292e2`, and was worked in the worktree `pdf-viewer-audit3208`. Nothing
was built or run, so no finding has been seen to happen: each is evidence from reading the code, and
each names the failing test a fix round writes first.

Findings:
[`3208-the-confined-workers-and-what-they-may-ask-audit/findings.json`](3208-the-confined-workers-and-what-they-may-ask-audit/findings.json),
`3208-B01` to `B22`: **22 findings: 0 high, 17 medium, 5 low.**

## The question

Take the worker as hostile. What can each of its messages make the unconfined half open, allocate,
wait for, show or believe? Do the layers of each platform hold what the records promise, and does a
missing one get said? When a worker dies, hangs or floods, are the document, the tab and the unsaved
work still there? Can a script reach past this document's fields and this viewer's state? And can a
mounted document make a path of a name, show a stale file, or lose a write?

## Where the findings gather

- **The image decoder's parent is the older of two supervisors.** `confined-transport` was given a
  deadline on its writes, a kill before every wait and a pipe for the worker's words. `pdf-sandbox`'s
  own parent, which every window uses for a document's images, has none of the three (B02, B03), and
  its Windows half reads without a bound (B19).
- **A check on the worker's side is taken for a check.** A script's numbers (B04), a mask's nesting
  (B16) and the size of the accessibility tree (B06) are all bounded by code that runs in the worker,
  and the host rests on it. For the first and the last, a comment in the host's code says so.
- **An answer nobody asked for is acted on.** ADR 9568 counts saves, whole copies and extractions
  against what the person asked. The clipboard and a conversion are not counted (B05), and in GTK
  question windows may stand on each other (B09).
- **The one escape for a worker's words (ADR 4040) misses three printers**: the confined winit
  window's questions, the mounts, and the decoder's inherited standard error (B07, B10, B02).
- **Windows has fewer layers than Linux and does not say so.** A worker may start processes, each with
  the whole memory ceiling (B18), and the container's own folder passes bytes from one document's
  worker to the next (B20). The projected folder loses a second write and an access list (B11, B13).
- **Two need no hostile worker, only a document**: a clip's stated duration aborts the window when it
  is played (B17), and, where the reader lets scripts run, resets cost time no budget counts (B22).

## The findings

| id | severity | what |
|---|---|---|
| B01 | medium | `tgkill` is admitted for every argument. On a kernel whose Landlock has no signal scope, a worker can end the window, the other workers and the reader's other programs, and the host says only that a layer is partial. |
| B02 | medium | The decoder inherits the window's standard error. From a terminal it can read what is typed there, and what it writes is unescaped. |
| B03 | medium | The decoder's parent writes a request with no deadline, and waits for a worker that closed its output without killing it. |
| B04 | medium | A number that is not finite in a script worker's answer is stored, and every later save of the document is refused. |
| B05 | medium | A confined GTK tab puts any text a worker sends on the clipboard, and both confined windows start a conversion nobody asked for. |
| B06 | medium | An accessibility answer of any size is taken. Past the tree's bands two nodes share an identifier, and the window aborts. |
| B07 | medium | `quorra-confined` prints the names and addresses in its questions and sendings unescaped. |
| B08 | low | A worker's standard error is echoed with no total, so it can fill the disk its `RLIMIT_FSIZE` keeps it from. |
| B09 | medium | The confined GTK window opens a new question over the one being answered, without a count. |
| B10 | medium | A mount prints its worker's sentences unescaped and at any length. |
| B11 | medium | On Windows a second write to a file the document has just taken is lost with no word. |
| B12 | low | A name Windows refused to forget is not tried again, so the old bytes stay under it. |
| B13 | medium | On Windows a commit drops the document's access list and its alternate streams, and says nothing. |
| B14 | low | The image names and sizes a mount keeps, and `document.txt`, are outside its cache's budget. |
| B15 | low | A commit waits for the document's lock for ever while it holds the mount's mutex. |
| B16 | medium | A display list's soft mask may name itself. The processor's drawing recurses until the stack ends, and the window aborts. |
| B17 | medium | A clip whose stated duration is past what a `Duration` holds aborts the window when it is played. |
| B18 | medium | A Windows worker may start other processes, and the memory ceiling is for each of them. |
| B19 | medium | On Windows a decoder that keeps writing fills the window's memory, and what it wrote early is read as the next answer. |
| B20 | medium | Windows workers of one kind share one lasting container, so one document's worker can leave bytes for another's. |
| B21 | low | A worker's pipe ends can leak on Windows into a program the window starts in the same moment. |
| B22 | medium | Applying a script's edits is outside the script's budgets, and repeated resets cost a product of two counts. |

## What holds

- **The framing.** A payload's memory grows as its bytes arrive (ADR 3931). Requests, notices, stream
  credit, sequence numbers and wall time are bounded and counted for a worker's whole life. The ring
  and the regions are sealed and checked before they are read.
- **The Linux filter, but for B01.** `clone` is narrowed, `clone3` refused, executable maps refused,
  and only the standard descriptors are kept. The media worker's `mmap` and `recvmsg` are narrowed.
- **macOS and Windows starts.** The macOS watch fails closed. A Windows worker is suspended until its
  job holds it, inherits three named handles, and reads its own layers back; one that is missing is
  named. A shared section has no name and the host's view of it is read-only.
- **What the host makes of a picture.** Decoder shapes and reductions are computed again by the host;
  raster, thumbnail and target sizes are checked; display-list indexes, clip parents, group depth and
  image sizes are checked.
- **Saves and files.** A save must extend the file the tab handed over. A file a document names is
  resolved inside the document's folder before the reader's level is asked.
- **A script's reach.** Files, other documents, mail, printing, menus and the network have no member.
  Field names, widgets and pages are looked up; a person's typing is not overwritten; launches and
  submissions pass the host's scheme list and level. The script worker is killed from outside at its
  deadline, and its deaths are counted.
- **The mounts.** No path is made from a document's name. A commit happens only under the lock, with
  the file's key and inode read again, and only where the update begins with the file's own bytes. An
  edit from elsewhere answers `ESTALE`, and a dead worker's generation is dropped.
- **The media worker's answers.** Tracks, access units, pictures and samples are checked against the
  file's length and the sizes declared, under a processor and a wall budget.

## Alarms that did not stand

- A worker beside a folder the container was not granted runs without its container: ADR 5309 decides
  it, and it is said.
- In-process decodes abandoned past the count: ADRs 6696 and 7046 decide it.
- No `RLIMIT_CORE`, and the host's environment inherited whole: no record promises otherwise.
- A NaN in the clamps of a view or a colour: a clamp does not panic, and `set_zoom` ignores it. What a
  NaN does do is B04.
- The media client's own times: they are nanoseconds in 64 bits, which the multiplication of B17 does
  not overflow.
- Many go-to edits in one run: the page table is kept and borrowed (ADR 4459), unlike B22's.
- NUL in a text given to GTK: 3174-H23. A stuck worker under a mount: 2387-Y34.

## What was read, and what was not

Read whole: `confined-transport`, `inherited-descriptors`, `darwin-sandbox`'s macOS half,
`windows-sandbox`, `pdf-vfs`, `pdf-fuse`, `pdf-projfs`, `windows-projection`, `pdf-script-worker`;
`pdf-sandbox` but for the four files below; `viewer-confined`'s decoders, supervision and policies;
`pdf-media-worker`'s `wire`, `client` and `client/video`; the engine and the wire's reading half in
`pdf-script`. In the hosts: the confined halves of `viewer-gtk` and `quorra-confined` where they take
an event, `viewer-accessibility/tree`, `viewer-host/video/timeline`, `render-cpu/soft_mask`, and
`pdf-model`'s applying of a script's edits, timers and requests.

**Not read**, and no claim is made of it:

- `pdf-media-worker`'s decoders (`worker`, `mp4`, `aac`, `wave`, `sound`, `video`, `vui`). They run
  inside the worker, and review 3174 read most of them; they have not changed since.
- The code of `pdf-sandbox`'s `decode`, `jpeg`, `protocol` and `untrusted` older than 2026-12-04; what
  changed since was read.
- `viewer-confined`'s `command`, `edit` and `query`, skimmed only: they carry the host's words to the
  worker, not the other way.
- Parts of `pdf-script`'s member tables, about half of `members`, the body of `depth`'s scan, and the
  tests of every crate.
- The kernels' own behaviour. Nothing was run on Windows or macOS, and what is said of Landlock, the
  AppContainer and ProjFS rests on the code, the records and those systems' published contracts.

## Fix groups, in order

1. **G8-media-times** (B17): `viewer-host/src/video/timeline.rs`. One helper; a document alone reaches it.
2. **G7-what-a-display-list-may-name** (B16): `viewer-confined/src/protocol/display_list.rs`,
   `render-cpu/src/{soft_mask,encode}.rs`.
3. **G9-the-script-worker-s-numbers** (B04): `pdf-script/src/{wire,engine/bridge}.rs`, `pdf-model/src/appearance.rs`.
4. **G2-the-decoder-s-parent** (B02, B03, B19): `pdf-sandbox/src/{lib,windows_start}.rs`.
5. **G1-the-filter** (B01): `pdf-sandbox/src/{lockdown,lockdown_linux}.rs`.
6. **G3-what-a-confined-window-believes** (B05, B06, B09): `viewer-gtk/src/confined.rs`,
   `viewer-gtk/src/confined/archiving.rs`, `viewer-gtk/src/host/questions.rs`,
   `viewer-ui/src/bin/quorra-confined/{events,archiving}.rs`, `viewer-host/src/saving.rs`,
   `viewer-confined/src/protocol/panels.rs`, `viewer-core/src/accessibility.rs`,
   `viewer-accessibility/src/tree.rs`.
7. **G4-one-escape-everywhere** (B07, B08, B10): `viewer-ui/src/bin/quorra-confined/{asking,sending}.rs`,
   `viewer-host/src/policy.rs`, `confined-transport/src/supervision.rs`, `pdf-vfs/src/wire.rs`.
8. **G11-applying-a-script-s-edits** (B22): `pdf-model/src/view/scripts/edits.rs`,
   `pdf-model/src/view/actions.rs`. With 3174-H07 if that is still open.
9. **G5-the-windows-face** (B11, B12, B13): `pdf-projfs/src/{lib,main}.rs`, `pdf-vfs/src/replace.rs`.
10. **G10-the-windows-layers** (B18, B20, B21): `windows-sandbox/src/windows.rs`,
    `pdf-sandbox/src/{windows_start,lockdown_windows}.rs`. After G2, which shares `windows_start.rs`.
11. **G6-what-a-mount-keeps** (B14, B15): `pdf-vfs/src/{inventory,cache,reading,generation}.rs`.

Every group can run beside every other, but for G10 after G2.
