# Project: PDF Viewer

A PDF viewer in Rust, targeting Acrobat-class fidelity, with the goal of being the
noticeably fastest PDF viewer available — and clean enough to be taught from.

> **New here?** Run `tools/round.sh <kind>`: it prints what a round reads, in order.
> `doc/HANDOVER.md` is the index for any file that list did not give you, and
> `doc/state-of-play.md` is what the program already does.

**This file holds the principles and nothing that a command can print** — a fact that can be
counted is written down as the command that counts it, and `tools/state.sh` is that command. Where
a number appears below it is the standard's, not ours.

| moved out of this file | now in | opened when |
|---|---|---|
| the stack table, and why `rustybuzz` is not in it | [`doc/stack.md`](doc/stack.md) | you are choosing or questioning a dependency |
| the working agreements, the machine, the agent user, the display | [`doc/environment.md`](doc/environment.md) | you are about to run something |
| the ratification of each exclusion and each authoring-line amendment: date, question and answer, ADR pointers, reopening trigger, construction | [`doc/scope-ratifications.md`](doc/scope-ratifications.md) | you are about to declare a clause out of scope, touch an exclusion or an amendment, or ask what a construction on the near side is |

## The machine: the server VM (`quorra@agents`)

`doc/environment.md` § *The machine, the account and the display* is the long form of this section —
the repository and CI, the shared GPU and its ticket queue, processor and memory, storage — and it is
read before running anything heavy. What every session needs without opening it:

- **Repository** `github.com/close2/quorra` at `~/pdf-viewer`; commits and tags are **unsigned**.
- **The GPU is shared and the code holds its lock** (`gpu_lock.rs`, ADR 3093; ADR 2675). **Use the
  device, and hold it briefly** (the owner, 2026-11-03). **A shell never wraps a build, a gate or a
  suite in `with-gpu-lock`**, and nothing takes a bare `flock` of `/run/lock/gpu.lock`. A software
  run needs **both** `WGPU_BACKEND=vulkan` and the `lvp` ICD path (ADR 2663).
- **Memory and disk are capped**: read them, never remember them (the commands are in
  `doc/environment.md`). Hot builds on `~/fast`, everything large and cold under `~/scratch`.

## Non-negotiable principles

These are stated by the project owner and override convenience, velocity, and any
default habit. When a suggestion conflicts with one of these, say so explicitly rather
than quietly compromising.

### 1. Quality first — no shortcuts

- No placeholder implementations, no `todo!()` left in merged code, no "we'll fix it
  later" paths. If something cannot be done properly now, it is not started now.
- No silent error swallowing. Every error is typed, propagated, and handled somewhere
  deliberate. No `unwrap()` outside tests and provably-infallible cases (and then with a
  comment naming why it cannot fail).
- Every public item documented, with `#![warn(missing_docs)]` enforced.
- `clippy::pedantic` clean. Warnings are errors in CI.
- If a shortcut is genuinely the right call, it is documented as a deliberate decision
  with its cost written down — never taken silently.

### 2. Fast — including startup

- Performance is a feature owned from day one, not an optimization phase later.
- Parallelism (rayon) and GPU offload (quorra, `render-raster`, on wgpu; vello's `render-gpu`
  is the cross-backend comparison) are used wherever they genuinely help.
- "Genuinely" is decided by measurement, never by assumption. For an interactive viewer,
  *latency* usually matters more than throughput — a parallel path that improves
  throughput while worsening time-to-first-page is a regression.
- Perf gates run at every merge: cold open, time-to-first-page, page-turn latency, memory
  high-water (`launch_path` and `turn_path`, `doc/todo/02` §2). A regression fails the gate.
  **Their counted rows run at every merge; their clocks run once a day.** An instruction count and
  a counted MiB do not move with the machine's load, so a merge can judge them whatever else is
  running; a millisecond under five busy lanes judges nothing. Another account shares
  some of the machine's processors, and no hour is quiet by itself: once a day the orchestrator makes one,
  letting the running rounds finish without launching new ones, runs the clock rows on `main` on the
  processors no other account reaches (ADR 9805), then relaunches the lanes. A red clock row is bisected within that day's merges. Stated by the project owner on 2026-12-21; the cost is written down in ADR 9366.
- Remember where the time actually goes: parsing, xref resolution, and font loading
  usually dominate time-to-first-page — not rasterization.

#### Startup time is a first-class requirement

Launch latency is what a user judges the program by before it has rendered anything, and
it is the easiest thing to lose gradually to unnoticed initialisation. Rules:

- **Nothing eager.** Anything not needed to show page one is deferred until first use
  (`OnceLock`, not startup). No system font enumeration unless page one names a font it does
  not embed, no full page-tree walk unless page one needs it, no configuration or recent-file
  scanning, no thumbnail generation on the launch path. **One exception**: one file of settings of
  the person's and one of their organisation's, each bounded at a few kilobytes and read in one call. The
  person's holds only what page one's own look needs — the window's size, the form of its tools, the page
  colours, the layout, and a restriction's level the person changed. `launch_path` counts the cost of
  both, inside the bands that stand (`doc/questions/A2948`, `doc/questions/A2980`).
- **No parsed data at startup.** The Arlington-generated tables are compiled-in `static`
  data, so the object model costs zero parse time at launch. Any future data resource
  follows the same rule.
- **Incremental parsing.** Opening a document reads the trailer and the objects page one
  needs — not the whole file — and defers what page one does not need: a 500-page document
  must reach its first page no slower than a 5-page one.
- **Page one goes to the GPU by default, and GPU bring-up is therefore on the critical path
  by choice.** Stated by the project owner: drawing the first page on the graphics device is
  what is wanted, so showing page one from the processor while the device initialises on
  another thread is *not* the rule here. The obligation that follows: **creating the device and
  compiling the pipelines is now part of time-to-first-page, so it is a number to measure and to
  keep small** — tens to hundreds of milliseconds of it are the driver's, which is exactly why
  it may not be left unmeasured. Three requirements follow:

  - **The graphics library must return a usable device before it is warm.** Shaders
    compile in the background and the first frames go through whatever is ready; a
    library that blocks until every pipeline exists has put the driver's worst case in
    front of the first page.
  - **Nothing on the launch path waits for warmth.** No `wait_until_warm` before the
    first present, no probe frame, no pipeline pre-compilation "to be safe".
  - **Cold bring-up is its own gate**, separate from time-to-first-page, so that a
    regression in the driver, the adapter selection or the shader set is legible as
    itself rather than as a slower page.

  **The CPU backend keeps its other two jobs, and takes page one only where it is
  predicted the faster lane.** It is the correctness oracle — the whole cross-backend
  comparison rests on it — and it draws a frame the graphics device refuses (a coverage or
  budget refusal, not a swapchain state), reported out loud. It is not a way to hide the
  device's bring-up: the device comes up whatever page one costs, so a processor frame drawn
  only to cover that wait is the unnecessary work this rule exists to prevent. **Where the page
  itself is past what a frame was budgeted to be, the faster lane draws it, page one included.**
  Stated by the project owner on 2026-10-12: "yes, you are allowed to print the first frame on
  the CPU instead of the GPU. (The limitation was just to avoid 'unnecessary' work and assumed
  that the only reason to draw on the CPU was to avoid the cost of setting up the GPU
  pipeline)". The device draws every frame it is predicted to draw inside the warning bound,
  and past it the lane with the smaller prediction draws, said out loud in the title and on the
  terminal (ADR 1831, `doc/questions/A393`).
- **No heavy runtime.** No async runtime unless something genuinely requires one; a
  thread pool for rasterisation is not a reason to pull in one.
- Cold-start and time-to-first-page are gates with numbers attached, measured with a cold
  page cache; `doc/checks/launch-path.toml` holds the band on each.

### 3. Secure from the start

- Untrusted input never reaches unsafe code. `#![forbid(unsafe_code)]` on every crate
  that touches PDF bytes; this is compiler-enforced, not a convention.
- Multi-process sandbox: renderer runs unprivileged under seccomp-BPF + Landlock, with no
  filesystem and no network access. **It may be *given* things, and that is not the same
  sentence**: the broker — which already opens the document and passes it across as a descriptor
  — may answer a description the renderer sends with a resource it opened itself. The renderer's
  system-call set does not change, no host may change it, and the renderer can still name no path.
  Every such port is off by default and turned on by a host, never by a document. Stated by the
  project owner, who answered `doc/questions/Q24` with "yes, take the suggested wording"
  (`doc/questions/A24`, `doc/todo/59`).
- Memory safety is not enough. Explicit memory and time budgets guard against
  decompression bombs, xref cycles, and pathological content — Rust does not prevent
  resource exhaustion.
- Fuzzing from the first parser commit. Every crasher found becomes a permanent
  regression test.
- Any C dependency (notably JBIG2 / JPEG2000, both historically severe attack surfaces)
  must be isolated in the sandboxed process and justified in writing. **One exception is named**:
  TLS for a transmission a person allowed — `ring`, the provider under `rustls`, runs in the
  unconfined host, with the URL's host checked before it enters the TLS stack — until a pure-Rust
  provider is stable, and revisited then (`doc/questions/A130`, ADR 1327). **Two more are named, each
  used only when a person asks for it** (`doc/questions/A2948`): Tesseract, for text in a picture, in a
  locked worker that is given pixels and gives back characters; and the driver of a person's own card or
  token (PKCS#11), in a process of its own that is given a digest and a PIN and never the document.

#### A document's restrictions are the reader's to set, and they have levels

Stated by the project owner. This is about the permissions a *document* asserts over the
person reading it — Table 22's `/P` flags, §12.8.2.2's `/DocMDP`, §12.8.6's usage rights —
and not about the sandbox, which is the opposite direction and is not negotiable.

- **They are low priority**, and **it shall always be possible to turn them off.** A
  restriction a reader cannot switch off is a restriction imposed on the reader by somebody
  else's file, and this program is the reader's.
- **The finished product has four levels**: `off`, `on`, *ask before the operation*, and
  *warn before the operation*, and the interface that offers them is in scope to build.
- **The shape they attach to is settled.** Whenever a restriction is implemented or
  touched, the *policy* is asked once, in a place a host can supply — not hard-coded as a
  refusal at the point of the operation, and not decided inside `pdf-model` where no host
  can reach it — so the four levels and their controls attach to that one place without
  revisiting the decision. A refusal that cannot become an "ask" is the thing to avoid.

### 4. Exemplary — a project others can learn from

The aim is for this codebase to be worth showing to students as an example of how to
build an application cleanly.

- Architecture is legible: clear layer boundaries, no circular dependencies, each crate
  with one stated responsibility.
- Names say what things are. Comments say *why*, never *what*.
- Every non-obvious decision gets an ADR in `doc/adr/` — the reasoning matters as much as
  the result.
- Prefer the clear construction over the clever one.

### 5. The specification is the only source of truth

Stated by the project owner, and absolute:

> Never use the other libraries as source of truth. The truth is the spec only. If we have
> the same results as the other libraries, we can assume that we understood the spec
> correctly — but if not, we don't try to match what the others do, we find out what the
> spec says.

poppler, mupdf, ghostscript, pdf.js and Acrobat are **evidence about our reading**, never
the definition of correct. The direction of inference runs one way: agreement raises
confidence that we understood the specification; disagreement is a question to take back to
the specification, never a target to move toward.

**An erratum the standard's working group agreed is the standard**: where one — published on
pdf-issues.pdfa.org, or recorded as agreed in `pdf-association/pdf-issues` — corrects a clause, the
corrected text governs and the printed text is recorded as retired (the owner, 2026-11-24; ADR 3581).

In practice:

- A test's expected value must be derivable from the specification, and its comment must
  say *from where*. "This is what poppler produces" is not a justification for anything.
- When another implementation disagrees, find the clause. Either we misread it, or they
  did, or it is genuinely unspecified — and those three have different consequences.
- Where the specification genuinely defines nothing (a `Text` annotation's icon is the
  standing example: §12.5.6.4 requires "predefined icon appearances for at least the
  following standard names" and states not one line of their artwork), say so plainly, make
  a deliberate choice, and document it *as a choice*. Presenting a de-facto convention as
  though it were derived is the failure mode this rule exists to prevent.
- **"The specification defines nothing here" is itself a claim about the specification, and
  it decays.** `DeviceCMYK` → RGB was recorded as a silence on §8.6.4.4's "the concentrations
  of these process colourants", while §10.4.2.5 defines that conversion outright and §10.4.2.1
  ranks it below §10.3's ICC route (trap 6). Before recording a silence, read the *titles*
  around the subject in `doc/md/`; it takes a minute.
- Curve-fitting to another renderer's output is forbidden outright. An implementation is
  correct for all valid PDFs or it is not correct; tuning constants until a corpus matches
  produces neither correctness nor knowledge.

#### What *done* means

**Every PDF that exists renders as its producer specified.** That is the target. It follows
from "Acrobat-class fidelity" at the top of this file, not from anything the standard
permits us to skip.

Scope is therefore stated the other way round from the usual: **everything is in scope
except a closed list of exclusions, decided once, each with a reason.** A clause may not be
declared out of scope after the fact because it turned out to be hard — that is the
corpus-going-quiet failure wearing better clothes.

In scope, without exclusions:

- **Clauses 7, 8, 9 and 11** — syntax, graphics, text, transparency. These decide whether a
  page is correct. Complete means complete, including encryption and every filter.
- **Clause 12, everything that displays** — every annotation subtype's appearance including
  synthesised ones, form field appearance construction, optional content, outlines,
  destinations, page labels.
- **What a reader does with an open document**: selecting its text, filling a field, adding an
  annotation or a markup. A viewer that can only look is not the target and never was.
- **Clause 10 where it applies to a screen**, and the standard decides which clauses those are
  rather than this file: **§10.6's halftones are inapplicable on the standard's own condition**,
  and **§10.5's transfer functions are in scope** — they decide what a screen shows, and a corpus
  document drew wrong while this entry called them inapplicable. Flatness and smoothness are
  **not** inapplicable either: §10.7.2 makes ignoring flatness an explicit permission, and
  §10.7.3 says "[e]ach output device may have internal limits" on smoothness — a clause that
  permits is a clause that has been read, and it is a stronger answer than one that does not
  apply. The reading, with the standard's words under each clause number, is
  `doc/todo/13-the-transfer-function.md` and §10.5's ledger row.

  **The lesson is the project owner's**: the restrictions in this file were drawn early, around
  the most important functionality, and they come off step by step as each is read against the
  standard rather than staying because they are written down. An entry here that says a clause
  does not apply is a *claim about the specification*, and it decays exactly the way a ledger
  row's does.
- **Clause 14** — output intents, and tagged PDF as far as accessibility needs it.
- **The normative annexes**: **D** (character sets and encodings), **E** (extending PDF), **F**
  (linearised PDF), **I** (versions and compatibility), **K** (XFA), **L** (structure element
  nesting), **O** (fragment identifiers) and **Q** (a method for determining transparency) — the
  ledger carries a row for each, because a requirement is a requirement wherever the standard
  prints it. The rest say *informative* on their own title line and state nothing. Annex O's
  `shall`s are addressed to "the PDF processor"; `tools/state.sh annex-o` counts where they
  stand, and `doc/todo/39` and ADR 0209 say what each of the remainder needs.

The exclusions, closed, each with its reason (the ratification of each — its date, its question and the owner's answer, its ADR pointers, the trigger that reopens it, and the construction behind each amendment — is in [`doc/scope-ratifications.md`](doc/scope-ratifications.md)):

- **Clause 13, the playing of video and the rendering of 3D artwork** — a media engine, not a rendering question. What a still page shows of a media object, the media file saved or handed to this machine's own player (`ask` by default, under *A document's restrictions are the reader's to set*), and **audio and video decoded and presented by this program** — decoded in a confined worker of its own started on first play, the host given samples and frames and never the document's bytes, video opened by the owner's `doc/questions/A1006` in RFC 0015 section 6's order with interlaced H.264 left on the hand-off by name — are in scope; rendering U3D or PRC artwork stays excluded, each until the trigger written beside its ratification is met.
- **JavaScript and script-driven form behaviour beyond this document and this viewer** — a script runs only as far as it reaches *this document's* field values and appearance properties and *this viewer's* state, in a confined worker of its own under a memory and a wall-clock budget, and only at the level the reader sets under *A document's restrictions are the reader's to set* (`off` by default). Every call that leaves the process, any effect that would mutate `pdf_syntax::Document`, ISO 21757-1's 3D API and XFA under Annex K stay excluded.
- **Authoring content from nothing** — we do not compose pages: no page layout, no chart drawing, no "HTML to PDF", no document begun from an empty page, and no words of this program's own. No clause whose subject is deciding what marks a page should contain falls on this project.

  **Assembling documents from existing documents is in scope**: splitting, merging, reordering, rotating, cropping, resizing, extracting and optimising, one whole page laid over another, several whole pages on one sheet, and a page that holds one picture file whole. Every mark in the output is a producer's, and the writer this requires emits structure, never content.

  **Editing a document that is open is in scope.** What a *person* does to a document they have open is theirs: an annotation, a field filled or added, a line of the page changed or added, a thing on the page moved, sized, replaced or taken away, the same words or picture put on many pages, a layer, a bookmark, a page label, a title, a tag, a signature.

  The boundary line that keeps the exclusion enforceable: **who gives the marks?** Every mark has an owner, the producer who wrote it or a person who gave it to a
  document they have open. This program works out what follows from what they gave, by a rule it states, and never decides what a page says. Three duties come with
  it. **What nobody touched stays as it was**, letter for letter. **What this program had to choose** — another font, a line that moves — is shown to the person
  before it is kept. **What it guessed** — a field, a paragraph, a tag — is a proposal until a person takes it, and with nobody at the window it is not written.

  A tool that runs with no person at a window writes only what its command or its profile states; an archive carries nothing a person did not state there or the
  document did not hold. Variable-text field
  appearances (`crates/pdf-model/src/variable_text.rs`) sit on this line, sanctioned by
  §12.7.4.3's own requirement. Eight amendments, each ratified by the owner, place eight
  constructions on the near side — **a page composed solely of content the document already holds**,
  **clause-driven relocation of producer-written appearance streams**, **a page or a
  document archived as the picture this reader draws of it, where nothing that keeps more meets the
  target**, **one page of facts about a file nobody could open, in the archive that holds that file**,
  **a page laid out by a producer's own XFA
  template** (XFA's static half stays in scope as it was), **text recognised in a producer's picture**, **the box of a signature**,
  and **a page, or the heavy part of it, drawn as a picture because its painting is what makes the file large, where a person chose it**. Each construction's exact boundary is in
  [`doc/scope-ratifications.md`](doc/scope-ratifications.md), read before work touches one.

  What a person does to a document already open is written back by §7.5.6's incremental update: the new objects and a new cross-reference section appended, never a rewrite of what was there. The producer's bytes stay in the file, byte for byte, under whatever the person added. Two things are written as a new file, because an update cannot do them: a redaction, and a copy that is asked to forget what was.

  **`pdf_syntax::Document` stays immutable, and that is not a style preference.** An edit is a
  log beside the document rather than a change to it — the pattern `view.rs` already uses for
  §12.6.4's actions — so `interpret` remains a pure function of what the file says, what the
  viewer state is, and what the user did. The oracle's whole comparison rests on the first of
  those three being a function of the bytes alone, and an editor that mutated the document
  would cost it silently.

Revisit an exclusion by argument, never by attrition.

One honest limit on "as its producer specified": where the standard defines nothing — an
annotation icon's artwork, how a fractional page becomes a whole number of pixels — done
means a documented choice, not a match with anyone.

**ISO's own conformance clause is the floor, not the goal.** §6.3.2.1 lets any processor
choose which subsets it supports; that is what the standard owes a thumbnail generator, and
adopting it as our definition of done would hand the project an escape hatch. It stays useful
for one thing — **ranking**. §6.3.2.2 places three obligations on a rendering processor:
render the page contents as defined, respect the default or user-specified optional content
configuration (§8.11), and draw the appearance stream of every annotation whose flags call
for one (§12.5.3, §12.5.5). Where that ordering disagrees with the corpus's, the
specification's wins.

#### Two questions, two denominators

"Every PDF renders correctly" contains two claims, and conflating them is how a project comes
to treat a corpus as a specification:

| | asks | denominator | instrument |
|---|---|---|---|
| **Coverage** | which of the standard's requirements are implemented | the specification | the conformance ledger |
| **Robustness** | what share of the files that actually exist render correctly | the world | corpus + oracle |

Real files are malformed, truncated and written by twenty-year-old generators; the standard
describes *valid* files and says nothing about the rest. The corpus and the oracle are the only
instrument for the second question, and no amount of clause coverage answers it. Equally, a
corpus cannot rank a requirement no document exercises, and it declares success the moment the
last file goes green.

**Work is chosen from both, never one.** A session that ships code while leaving the clauses
it touched `unreviewed` has answered only the robustness question.

#### The specification appears in the code

- **Every item implementing a normative requirement cites its clause** — `ISO 32000-2
  §9.6.5.4` — in its doc comment, its module comment, or the comment above the block.
- **Quotation marks mean verbatim.** A load-bearing normative sentence goes in as a rustdoc
  blockquote, exact, under its clause number, so that the conformance checker can verify it
  against `doc/md/`. Anything less than verbatim is prose *without* quotation marks:
  paraphrase is fine and often clearer, paraphrase that claims to be a quote is not.
- **Quote the rule, cite the rest.** The load-bearing sentence, or an algorithm's steps, sit
  beside the code; the clause number carries the remainder. Copying the standard wholesale
  would drift from `doc/md/` and would bury the *why* comments principle 4 asks for.
- **Every clause a change touches leaves the conformance ledger non-`unreviewed`.** This
  binds new and modified code. The existing tree is retrofitted clause-family by
  clause-family as work reaches it, never as a separate marathon.

The ledger's format, statuses and checker are infrastructure and live in `doc/PLAN.md` §5a.

### On the tension between 2 and 4

The project owner has noted that speed and exemplary clarity partly conflict. They
conflict less than they appear to, and the resolution is a rule:

**An optimization must be justified by a benchmark and explained by a comment.**

Clean architecture at the top, optimized code in measured hot spots, with every
optimization carrying (a) the benchmark number that justifies it and (b) a comment
explaining what it buys and what it costs in readability. Optimized code that is
*explained* teaches more than naive code does — a student learns both the technique and
the discipline of proving it was needed. What is forbidden is unexplained cleverness and
speculative optimization of code nobody measured.

Where the conflict is real and unresolvable, clarity wins in cold paths, speed wins in
hot paths, and the choice is written down.

## Where knowledge lives

A rule about these documents, and it is the project owner's:

> **A fact that can be counted is not written down. What is written down is the command that
> counts it.**

It binds *derived* facts — counts, rates, gate results, "N of M", session numbers, dates. It
does not bind, at all, the things no command can produce: the principles above, the argument
for a decision, a trap, a clause reading. Those are the project's memory and they are why this
works; deleting one is the only unrecoverable mistake a round can make.

The sharpest consequence: **a round asked to measure something must not be able to read the
answer in a document.** A table of gate numbers is what lets a round write "unchanged" without
running anything. So the numbers are not in the instruction files — `tools/state.sh` prints
them — and session bookkeeping is one file per round under `doc/history/`, which no round reads
to do its work. ADR 0281 has the argument, ADR 0232 its predecessor.

**The same rule points the other way, at the prose beside the code: a comment carries the
current reason and nothing about how it got there.** A comment states why the code is as it is
*today* and cites by number the ADR that argued it; it does not say what the comment used to say,
which session changed it, or that an earlier reading was wrong. A retired sentence is deleted
rather than annotated, because when a correction is appended the first sentence a reader meets
is the retired one, and **the reading cost of a function becomes the history of that function**. The
four navigational documents — `doc/PLAN.md`, `doc/crate-map.md`, `doc/state-of-play.md`,
`doc/HANDOVER.md` — are written the same way, as *what is*. `tools/comment-history.py` sorts
what `grep -rE "hundred-and-|session" --include=*.rs crates tools` finds, and three gates
(`spelled_ordinals`, `round_numbers`, `ledger_notes` in `tools/conformance/tests/`) hold the
history at zero. What this does **not** bind: `doc/adr/`, `doc/history/` and `doc/reviews/` are
*records*, they keep their chronology, and rewriting one for tidiness is the single thing a
record may not have done to it. Nor does it bind a trap or a habit, each of which **is** an
incident with a rule attached — there the history is the lesson, and deleting it deletes the
reason anybody believes the rule. ADR 1023 states the rule, ADR 1005 §2 priced it, and
`doc/reviews/984-direction-and-boundaries.md` Finding 2 measured what it costs.
