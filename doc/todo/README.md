# The todo directory

One file per piece of owed work. `doc/state-of-play.md` says what the program *is*; these say what
it still owes, and they hold the detail that used to make that file long — the evidence, the
clause reading, the measurement and the cost of each item live with the item.

**The index below is one line per item, and that is deliberate.** Each file's own header block
carries its status, its corpus witnesses, its clauses and its code, and *that* is the authority:
a summary here that restates them is a second copy to keep in sync, which is how this index came
to say a clause was ignored eighty-seven rounds after it was implemented. Read the line to choose
an item; open the file to take it.

## Sorting

The number prefix **is** the priority wherever the band has room, and `ls` sorts by it:

| band | means |
|---|---|
| `00`–`09` | **standing** — take some of this every round, whatever else is on |
| `10`–`19` | **defects**: wrong pixels or wrong output, with a diagnosis and usually a fix already argued |
| `20`–`29` | **owed features with corpus demand** — a real document asks and we refuse |
| `30`–`39` | **capability** — things the program cannot do at all, mostly hosts and interfaces |
| `40`–`49` | **performance**, each already measured and priced |
| `50`–`59` | **blocked** on a dependency, a decision or an infrastructure this program does not have |
| `_`-prefixed | not a todo: shared background several items refer to |

**A band holds ten numbers and can fill, and then the prefix stops being the priority** — the
header block's `Priority:` line takes over, and `ls` sorts those items last rather than by
priority. `60`, `61` and `62` are 50-band items and `63` is a 30-band one, each because its band
was full when the file was written. The sentence above carried no such qualification and had been
wrong since the first of the four (ADR 0983).

**A number a deleted item used to have is not free.** A todo file is deleted when its item is
done, and the ADRs that argued it go on citing `doc/todo/NN` — so writing a new file at that
number makes every one of those citations resolve, silently, to an item about something else.
`--bin pointers` sees it only as *findings disappearing*, which is the shape nobody reads as a
regression. Grep `doc/` and `crates/` for the number before naming the file; one round took `17`
and had to give it back (ADR 0730).

**A number two live files share is the same defect without a deletion in front of it**, and it is
worse: both files exist, so every pointer is *live* and `--bin pointers` cannot see it at all —
where a deleted number at least moves the count of findings. `ls doc/todo/ | grep -oE '^[0-9]+' |
sort | uniq -d` is the sweep, and what it prints today is the number to trust: the round that found
these found two of the three by reading and the third only once that command was run (ADR 0974's
postscript), which is why the command is written here rather than its answer.

**`36` was resolved and `46` and `47` were not** (ADR 0983). `36` was both a retrieval API and a
frame cadence; the grep across `doc/` and `crates/` settled it, because nearly every citation of
`doc/todo/36` — and every one written from `crates/` — is about the cadence. The frame item keeps
the number and the retrieval API is [`63`](63-a-retrieval-api.md), which says in its own header what
it used to be called.

**`46` and `47` keep their duplicates, because the rename costs more than the ambiguity.** All four
files are cited **by full filename** from `doc/adr/` and `doc/history/`, and those are not edited to
follow a file that moved underneath them (ADR 0232 §2) — so moving either half turns live pointers
into absent ones in files nothing may repair. What is available instead is a disambiguation by
subject, and the subjects are disjoint:

| a citation of | about | means |
|---|---|---|
| `doc/todo/46` | the compute kernels, the zoom step's floor, flatten-from-quadratics | [`46-the-kernel-floor.md`](46-the-kernel-floor.md) |
| `doc/todo/46` | §12.5.3, the annotation pass, the seam in `content.rs` | [`46-a-wheel-tick-that-interprets.md`](46-a-wheel-tick-that-interprets.md) |
| `doc/todo/47` | `encode`, the record-replay seam, host work per zoom step | [`47-the-encode-term.md`](47-the-encode-term.md) |
| `doc/todo/47` | a window drag, `WindowEvent::Resized`, the two arms of a resize | [`47-the-resize-frames.md`](47-the-resize-frames.md) |

**And each of the three numbers has a *third* referent that no longer exists**, which is the
paragraph above happening rather than this one: a `doc/todo/47` written before ADR 0335 is the cold
document-wide search that ADR deleted, a `doc/todo/46` in ADR 0373 is the region item it deleted,
and a `doc/todo/36` in ADRs 0200 and 0202 is an item about a collection's ordering.
`grep -rn 'todo/36\|todo/4[67]' doc/ crates/` is the population; the sentence around the citation is
what resolves it.

Within a band the number is a rough order, not a queue. `CLAUDE.md`'s two tracks still decide:
take from the *demand-driven* side (10–29, what the corpus and oracle name) **and** the
*spec-driven* side (00–09, what the ledger and the standard name) in every round.

## What a file holds

A header block — status, priority, corpus witnesses, the clauses, the code — then the argument.
A todo file is a place to *think*: what the clause determines, what has been measured, what the
fix would cost, and what has to be settled before it can be taken. When an item is done the file
is **deleted** and its argument lives on in an ADR, which is where a decision belongs — **unless
something outside `doc/adr/` cites it** (a comment under `crates/` or `tools/`, a ledger note,
`CLAUDE.md`). Then it stays whole, its `Status:` line says it is done and names what cites it, and
it leaves the index of owed work for the table of done files below it. It is reduced to its header
block only where every paragraph of its body is shown to be held by an ADR the header names, since
a reading nobody else holds is the one thing a deletion cannot give back (ADR 1416).

## The index

| | item |
|---|---|
| [00](00-ambiguous-bucket.md) | Empty the oracle's ambiguous bucket — emptied, so the item is the ratchet plus step 7's ink sweep, which a round that changes pixels re-runs. All seven of the gate's verdicts are held by name |
| [01](01-ledger-partial-rows.md) | Read the ledger's `partial` rows against the code — and the sweeps, which that file catalogues and counts, each with an ordinal and none with a superlative |
| [02](02-every-round.md) | **What every round does** — the gates, the sweeps, the commit, and the batch loop whose merge installs the binaries a person runs (`tools/batch.sh install`, ADR 1511) |
| [03](03-more-corpora.md) | More corpora, the fetcher and the survey. What is left is *taking* a chunk a round and the oracle over the new corpora; the rule for adding one is the owner's — include unless a licence clearly forbids |
| [05](05-an-instrument-for-the-interactive-surface.md) | An instrument for the interactive surface — all three are built and two of them gate; what is left is the save round-trip's ratchet and each item's named remainder |
| [10](10-bounds-that-cap-size.md) | Bounds that cap size rather than guard against a bomb, asked for by the project owner. The three defects owed on any road are carried out, and the choice is made: the owner ordered the roads D → B → C, each with a file of its own ([14](14-stream-the-decompression.md), done; [15](15-ship-the-confinement.md); [16](16-resumable-interpretation.md)). What stays here is the comparison, road A and the residue §3 names |
| [11](11-shapes-that-still-disappear.md) | Shapes that still disappear. Most of the file is closed, item 8 — a mark under a matrix with no inverse — with it; the file's status line names what is left on each backend |
| [15](15-ship-the-confinement.md) | **Road B**, second: ship the confinement and let the kernel hold the bound. The tier change, the stoppable draw, its policy, the owner's warn-then-abort and the first window on the boundary are built; what is left is moving the three established windows onto it |
| [16](16-resumable-interpretation.md) | **Road C**, third: interpretation as a resumable job the host pumps — the only always-interruptible road, a state-machine rewrite against the oracle's pages, and it contains road A |
| [21](21-font-substitution.md) | `Identity` orderings; per-character fallback, with no witness left |
| [23](23-transparency-departures.md) | §11.4, §11.4.7 and §11.6.6, each reported where it can change a pixel. What stands wants a conversion between **two presses** per pixel at a group boundary, which is a function rather than a quantity and which no corpus document asks for |
| [27](27-the-interfaces-own-font.md) | The interface's own font: the face reaches every script it carries now; what is open is a script it does not |
| [28](28-a-catalogue-that-draws-nothing.md) | A catalogue that drew nothing — **nothing is left to build and the whole file is one run**: every departure it printed is expected to be gone, and only the owner has the document |
| [30](30-a-native-host.md) | All three native hosts are built and level, and `tools/state.sh hosts`/`windows` count what a C caller and each window reach rather than claiming it. What is left is surface, named in the file: a note's paragraphs separated by a line feed where §12.5.6.2 asks for a carriage return, an archive choice made once per window, `quorra`'s missing printer, the native windows' refused free-text drag, and a draw a C caller cannot stop |
| [31](31-accessibility-host.md) | AccessKit over `Query::AccessibilityTree` — built and read back off a real AT-SPI bus, with the actions a client may request, §14.8.3.3's content rectangle and §14.8.5.4.5's other two derivations closed; what is left is four questions for the platform |
| [33](33-annotation-editing.md) | Editing a free text annotation the *file* states — built, with `LockedContents` read through the restriction policy, Table 177's `/CL` callout line drawn and §12.5.4's border with it. What is left is bit 8's `Locked`, which waits on deleting or moving an annotation |
| [34](34-sandbox-the-interpreter.md) | Confine the interpreter and rasteriser — built, drawing real pages behind seccomp, answering every question, stoppable, and shipping marks to a host that holds the device. What the marks arm leaves a host is in [15](15-ship-the-confinement.md) |
| [35](35-confinement-off-linux.md) | Confinement on macOS and Windows — what the snapshot release cannot ship, and the three ways out |
| [36](36-a-frame-every-refresh.md) | A frame every refresh — 60 Hz as the floor and 120 Hz as the target, with the cadence built: a presenter on a clock of its own, a reprojection standing in for a missed frame and a re-base on a late one. **The frame is measured now, stage by stage, against the 8.333 ms a 120 Hz refresh allows** (ADR 1260), and its turn and step rows are held to bands by `--test turn_path`, judged only on a quiet processor and a quiet device (ADRs 1513, 1537); what that measurement names is the open half |
| [38](38-a-documents-restrictions-have-levels.md) | A document's restrictions are the reader's to set: every Table 22 bit named, the operations a level attaches to (`Print`, `PrintFaithfully`, §12.11.6's `Process` and the media hand-over among them), the four levels and the verdict in one module asked once, a level per restriction, a per-document scope, a menu and the *ask* prompt in all three windows; what is left is the attach and detach gestures, which wait on the owner's HTML mockups, and `Assemble`, which awaits a verb no window has |
| [40](40-mask-chain-crop.md) | A clip chain as one crop and one intersect — unblocked and re-priced, with the copying and the chain step that admits every pixel of its band both taken. What is left is the chain itself, now a priced choice rather than an open question |
| [41](41-decoded-stream-cache.md) | A decoded-stream cache — taken on the population a reader is in, with the memoised *refusal* and `image_stream` beside it. What is left is a refusal whose **encoded** bytes exceed the budget, which ADR 0586's argument keeps unremembered, and `NestedContent::damage`'s pump, confined to §12.7.4.3's regeneration (ADR 0723) |
| [42](42-the-launch-path.md) | The launch path: four of five items closed, the fifth is quorra's |
| [43](43-the-projects-own-turnaround.md) | The *project's* performance rather than the program's: what a round reads and which gates it chooses, both taken; §5's fat link measured against what it buys and kept |
| [44](44-a-draft-that-takes-ten-seconds.md) | A draft the owner supplied that **took** ten seconds to appear and now takes one and a half, every phase of it named. What is left is one upstream ask and §3.1's page-space scene, which this document does not exercise |
| [45](45-where-a-frame-goes.md) | Where a frame goes, once the instrument could attribute one: quorra's `encode` (theirs), the other two backends' copy of the reduced-raster cache — which wants a measurement in the *confined host* first — the owner's own windowed run, and §5's fit against covered pixels rather than commands |
| [46](46-the-kernel-floor.md) | The kernel floor: the zoom step *is* the compute kernels, and after three experiments declined by number the floor is the serial per-tile arena walk and the edge traffic, not register occupancy. What remains with the step's magnitude are quorra-side designs, each owing its own argument |
| [46](46-a-wheel-tick-that-interprets.md) | §12.5.3's re-interpretation on the event thread, on a `NoZoom` document. The shape was chosen by measurement and the seam is built — the annotation pass is a tail on every accumulator, so the state at that seam is kept and the pass re-run instead of the page. It holds on tagged documents again and a tick over an unchanged view reads nothing (ADR 5205); what is left is `content::replace` itself, attributed and a third of a millisecond — a priced remainder |
| [47](47-the-encode-term.md) | The encode term: host work per zoom step, deliberately deferred with a stated revisit condition — take it up when a kernel-floor round makes encode the largest term, **measured on the compute lane the window actually takes for the gesture**. Successor to `45`'s encode item |
| [47](47-the-resize-frames.md) | The resize frames, **attributed**: interpretation is not on the path, and only the arm where the page's raster follows the window has a cost — which is the compute kernels under [`46`](46-the-kernel-floor.md) with the encode term under [`47`](47-the-encode-term.md). What is left is one decision about §14.7's tree, republished on every step of a drag |
| [48](48-the-specification-we-check-against.md) | The specification we check against: `doc/md/` dropped every annotation and the annotations are the **errata**. The sixth population — every quotation of the standard in the Markdown this project wrote — is read; what the file still owes is its own steps 4 and 5, the disagreement sweep and the substrate question |
| [49](49-restrictions-worth-re-examining.md) | Which restrictions are load-bearing and which are habit — four of five settled, and `MAX_FORM_DEPTH` decided as a stack figure; item 3, the API that hands a thread pool in, is what is left, plus `MAX_PRESSES`, now per-interpretation |
| [50](50-the-windows-dx12-retest.md) | The Windows DX12 retest — the owner's first traces arrived and half the file is answered. The file says exactly what to run next, including the `--coverage cpu` A/B only that machine can take |
| [51](51-signatures-and-public-keys.md) | A signature's three questions: the first two are answered for **every algorithm family the standard names**, and every digest either table names is computed. The second covers every ISO/TS 32002 curve, two of them this tree's own under A170 until a reviewed crate covers them; then the signer's *trustworthiness* — a certificate store and a network — and §7.6.5's public-key handlers |
| [52](52-zlib-rs-deallocates-through-the-wrong-pointer.md) | `zlib-rs` is fixed upstream and pinned. The ten Miri declinations each need a size argument before they come off: CI's 30-minute ceiling cannot hold them as they stand |
| [56](56-a-script-engine-that-is-memory-safe.md) | §12.6.4.17's two `shall`s — **the owner accepted RFC 0008 (A193) and ratified the exclusion's amendment (A286, ADR 1904)**: Tier 0's `AF*` library runs natively, and Tier 1 evaluates a document's scripts in Boa behind the `engine` feature under budgets, at the reader's `Scripts` level. What is next is chosen from the causes of what the engine still throws |
| [57](57-the-transform-suite.md) | **The transform suite** — RFC 0002's stream. The serializer, the verbs that write a file (`attachments --attach`, `split`, `merge`, `pages`, `optimize` and `optimize --linearize`, `redact`, `archive`) and §14.7's carried structure tree are done. What is left is section 1's items beside the encoder and section 3's prompt; the DCT encoder the owner chose (`doc/questions/A01`, ADRs 2138, 2139) and the confinement tranche (`A02`, ADRs 2140, 2141) are built |
| [58](58-the-file-system-faces.md) | **The file-system faces** — RFC 0003's stream: the shared core, the confined worker, the write side, the `pdffs` mount, the KIO face with its question channel and both corpus walks have all landed. What is left is a decision the owner has not been asked, the KIO face's own first use, and the one departure from the approved §4 the owner should overrule or ratify |
| [59](59-the-resource-port.md) | **The resource port** — what a confined worker may be *given*, and by whom. Built for its first resource: the worker asks by description, the broker matches and answers, no path crosses either way, and every host withholds it by default. What is left is the other resources (ICC profiles first), a way for a person to choose, and `CLAUDE.md` principle 3's amendment, whose wording the owner took in `doc/questions/A24` and which is not yet written into `CLAUDE.md` |
| [60](60-paths-a-document-names.md) | **Paths a document names** — §7.11.3's `/F` and §7.3.8.2's external streams, which are the *other* half of the resource question and are the half that must **ask**: a resource the document names is not a resource the reader's machine offers, so [59](59-the-resource-port.md)'s port is the wrong shape for it and `doc/todo/38`'s four levels are the right one. Accepted, not started |
| [61](61-what-a-library-asks-the-machine.md) | **What a library asks the machine** — confined-worker deaths on a system call no document caused, and the rule that keeps them from becoming permissions: a *probe* is answered before the lockdown, while a **precondition** the standard library checks on a resource the worker was *given* is not a probe. The allow-list moves only by the owner's word, and this file is where a round prepares the case (`doc/questions/A26`) |
| [63](63-a-retrieval-api.md) | Retrieve the standard from the standard — a 30-band item, and `doc/todo/36` until ADR 0983. The CLI is built and all three joins are closed; what is left is one `Query` variant for a page's text on the confined pipe, and the substitution itself |
| [65](65-the-remaining-frontier.md) | **The remaining frontier** — every `partial` and `reported` row grouped by why it is not done, for steering the campaign, and after them the decisions whose premise the tree has removed and the `implemented` rows held only by corpus walks (ADR 1497); membership re-derived from the live ledger and no tally carried, and **gated**, so a row that closes owes the map a deletion and a row that opens owes it a bucket (`cargo test -p conformance --test conformance the_frontier_map`, ADR 1250). `doc/HANDOVER.md` points at it for "what is left". |
| [66](66-the-mitigation-catalogue-build-out.md) | **The mitigation catalogue, site by site** — RFC 0007's mechanism is built and its bulk is not: a shipped profile's answers are carried out only at the sites with code behind them, and the converter says so per site. Grouped by the code one build unlocks; `tools/state.sh remedies` prints how many sites each target and each profile still leaves unbuilt, and how many corpus documents fail each of them. |
| [68](68-the-fuse-face-has-two-names.md) | **The FUSE face has two names** — the binary is `quorrafs`, its diagnostics and its mount name say `pdffs`; one deliberate rename owed. |
| [69](69-a-mark-sized-before-it-becomes-geometry.md) | **A mark sized before it becomes geometry** — a 40-band item, ADR 1817's pick for the owner's witness, where 99.4 % of the processor draw was marks under a pixel. Sections 1 to 3 and 6 are built, section 4 in `quorra` and section 5's scene half; section 7 is the next build for the first frame (ADR 1888) |
| [70](70-doom-in-a-pdf.md) | **Doom in a PDF** — ADR 1950's evaluation of the owner's `tmp/doom.pdf`: a script past the bound is said once, a `/DA` font is loaded once per interpretation for its layouts and its `Tf`, a timer cannot starve the window, two silent constructions are said and a refused method is refused at its call (ADRs 1950, 1956, 1957, 1974, 1975); running the document itself is a decision, not recommended. |
| [72](72-every-viewable-document-converts-under-a-profile.md) | **Every viewable document converts under a profile** — the archive slot's standing list (ADR 1942): the window's missing archive path, the sites with no remedy ranked by `examples/archive_unbuilt.rs`, and what `as-if-printed` and `as-shown` still owe. |
| [75](75-the-page-resident-on-the-device.md) | **The page resident on the device** — ADR 1992's evaluation of the owner's ask that a zoom send only a matrix: what one step sends, stream by stream, and the order the page's marks are moved onto the device in; a replayed encode sends none of its instance streams (ADR 1993), the window's trace says what each frame sent (ADR 2009), and the line lane in page space waits for `doc/questions/Q473`, the op list built once after it (ADR 2008). |
| [76](76-the-trigger-gates-lifted.md) | **The trigger gates, audited and lifted** — the owner's `doc/questions/A800` item 2: every text that held work back behind a trigger, one line each with its kind (ADR 2800). The first effort-only gate, the attachments panel's row for a file outside the document, is built (ADR 2799); the rest is the order, and the gates only the owner can lift are `doc/questions/Q828`. |
| [77](77-european-signatures-and-their-levels.md) | **European signatures, their levels, and *locally valid*** — the owner's `doc/questions/A800` item 3. A path to the reader's own anchor is reported *locally valid*, a TS 119 612 trusted list a host supplies is read and TS 119 615 clause 4.3 run over it (ADRs 2834, 2835); the lists' authentication, the QC statements and the level (TS 119 615 clauses 4.1, 4.2, 4.4, 4.5) are the order. |
| [78](78-xfa-dynamic-half-page-one-priced.md) | **XFA's dynamic half, page one priced** — `doc/todo/76` row 10's measurement (ADR 2837): the `/NeedsRendering` documents of every corpus on this machine counted by this tree's own reader, page one's layout read from XFA 3.3's processing model and priced; the amendment it prices is `doc/questions/Q840`, and nothing of the dynamic half is built. |
| [79](79-the-projection-methods-past-the-thirteen.md) | **The projection methods past the thirteen** — the owner's A1095: the EPSG registry carried (ADR 3821) and five methods built (ADR 3822); the 34 left, over 185 of the table's projected systems, ordered by how many systems state each, each with its Guidance Note 7-2 section; §12.10.4's row owes them (ADR 3823). |
| [80](80-rich-media-sound-and-video-and-a-movie-played-backward.md) | **Rich media's Sound and Video configurations, and a movie played backward** — review 2278's D01 and D03: RFC 0015 section 10.1's five rich media rounds for the configurations the audio and video players already decode, and Table 307's negative `/Rate` and `Palindrome` in the media worker (ADRs 3818, 3820); nothing of either is built. |
| [81](81-every-transform-keeps-pdf-ua.md) | **Every operation of ours keeps a PDF/UA document PDF/UA, or says what it could not keep** — the owner, 2026-12-03: merge, split and every other verb read against ISO 14289-1 and -2, a gate over a PDF/UA corpus, and the claim removed by name where it cannot be kept; nothing is built. |
| [82](82-the-private-walks-folded-into-the-shared-walk.md) | **The private walks and budgets, folded into `pdf_syntax::Walk` where they walk the same graph** — finding 2498-R15: which private types walk a reference graph, what folding each costs, the smallest first; a direction, nothing built. |
| — | [`_scan-conversion.md`](_scan-conversion.md) — shared: §10.7.4, what this tree departs from and why |
| — | [`_brief-template.md`](_brief-template.md) — shared: the fixed shape a batch's briefs are written from, a common part that points and a per-slot part that contracts (ADR 1638) |
| — | [`_image-codecs-and-the-sandbox.md`](_image-codecs-and-the-sandbox.md) — shared: the three sandboxed codecs are already pure safe Rust, what the sandbox is really for, and what a subset would and would not buy |

### Done, and kept because something cites it

Nothing in these is owed. Each is the reading a comment, a ledger note or `CLAUDE.md` points a
reader at, so a citation resolves to the argument rather than to nothing (ADR 1416); a round that
takes work does not take it from here. A file's `Cited by:` line is held to its citers —
`cargo test -p conformance --test todo_citers` fails on a directory, document or ledger note it
names that no longer mentions the file (ADR 1451).

| | item |
|---|---|
| [12](12-one-bound-two-jobs.md) | One bound doing two jobs — **answered in both halves and nothing here is owed**: the floor is derived, implemented and priced, and the two knobs turn out to be one knob, which the gate re-runs as a counterfactual every run. Cut to its header, which names the ADRs that hold every paragraph; the two re-run commands are `doc/verify.md`'s, and the file stays while a ledger note and a trap cite it (ADR 1439) |
| [13](13-the-transfer-function.md) | §10.5 — applied to solid colours, image samples and every colour a shading makes, and read from a halftone dictionary's `TransferFunction` besides, so the clause is `implemented`, and so is §11.7.5.2's per-region model (ADRs 1266, 1279). Nothing is owed; the file is the reading `CLAUDE.md` cites |
| [14](14-stream-the-decompression.md) | **Road D — done**, first of the three the owner ordered out of `10`: all five of §7.8.2's content streams are read through a window and all five of §7.4's byte filters pump in a chain. The file is kept because comments under `crates/` and ledger notes point a reader at it, and `01`'s sweeps read it |
| [22](22-variable-text-edges.md) | §12.7.4.3's edges — **nothing is owed**: the Arabic free text value draws, joined and right to left in a face from the machine (ADRs 1413, 1414); the file stays while comments under `crates/` and `doc/todo/65` cite it, for the reasoning behind seven closed items |
| [25](25-view-dependent-annotations.md) | View-dependent annotations and Table 197's events — **done**, §12.5.6.22's `/FixedPrint` with them (ADR 0934); the file stays while a comment under `crates/` and a ledger note cite it, and what is left of the subject is RFC 0004's printing half |
| [26](26-icons-a-clause-only-recommends.md) | `Stamp`'s icon, whose standard names are legends rather than symbols — **nothing is owed**: `doc/questions/A72`'s bound decided it, §12.5.6.12 is `implemented` with the choice named (ADRs 1367, 1622), and the file is the argument the row cites |
| [32](32-presentation-player.md) | Table 164's transition styles — **nothing in §12.4.4 is owed**: all twelve are drawn, four at a quantity this program chose and reports as its own (ADR 1299), §12.4.4.2's states are walked, full screen is carried out (ADR 0470) and all three hosts drive the clock (ADR 0473); the file stays while `doc/ui-boundary.md` cites it |
| [37](37-a-frame-that-says-it-is-stale.md) | A frame that says it is stale — built for both windows and the same arrangement on both, with each of the five rules enforced by a test, a type or the structure. Nothing this item names is owed |
| [39](39-a-fragment-that-says-where-to-open.md) | Annex O's fragment identifiers — `tools/state.sh annex-o` says which are carried out and which are reported, and nothing here restates its answer. The file is kept as the reading beside that command, and the two limits it names are not this annex's |
| [53](53-what-hayros-tracker-asked.md) | The residues of reading hayro's tracker against this tree — **closed**, all three (ADR 1004); the file stays while a comment under `crates/` and a ledger note cite it |
| [62](62-the-exemption-no-row-states.md) | ISO 19005's exemption for a resource the content never names — **taken** (ADR 1021) on `crate::reach`'s whole-file answer; what is left of it is one sentence the base standard owes. The file stays while comments under `crates/pdf-archive` and `doc/crate-map.md` cite it |

**What is not implemented has a file, and that is what the first table is**; the second holds
only what is done. Every one of them is
*reported* at runtime rather than silently skipped; the corpus witnesses, the clause and what it
would cost live with the item rather than here.

**Closed by decision rather than by work** — recorded in `doc/conformance/ledger.toml` and not
here: a stream whose data is in an external file (§7.3.8.1 — the renderer has no filesystem, principle 3),
§12.6.4's sound and movie actions (clause 13's media engine, which the clauses themselves hand
over), a launch action naming an application (principle 3's sandbox), an appearance-less caret and a stamp's legend (`doc/questions/A72`'s bound, ADR 1367), a filled degenerate subpath's device pixel (§8.5.3.3.1, which the clause
itself calls "device-dependent and not generally useful"), the output medium's white point that
`AbsoluteColorimetric` asks to be left uncorrected (ADR 1032 selects a profile's transform by
intent and §8.6.5.8's row carries what that name still owes), and **a glyph a document's own
embedded subset does not contain**, which
was traced to the end of every route the standard states: §9.7.4.2's and §9.6.5.4's rows carry
the evidence, and `poppler` draws such glyphs from a face this machine has, which is a fallback
rather than a reading. **The two halves of that last one are two different refusals** (ADR
0270): a `loca` entry that is empty *is* the program's statement that the code makes no mark, and
`Interpretation::codes_reaching_a_blank_glyph` counts it apart from a code that reaches nothing
at all.
