# 74 — The god classes: what the census finds, in the order to split it

Status: **open** — entries 1 to 14 are split (ADRs 2004, 2018, 2032, 2046, 2064, 2080, 2081, 2096, 2097, 2112, 2128, 2144, 2160, 2176, 2192, 2288, 2304, 2320), and so are the files entry 15 names (ADRs 2216, 2217, 2226, 2227, 2256, 2272); section 17 is the order. Ranking rule: ADR 2005.
Priority: the owner's, 2026-10-19: "Refactor god classes,..." and "Do not fix any bugs.", in a round
asked to improve code quality for "the 'project which we can show students' part".
Instrument: `python3 -I -B tools/god-census.py --top <n>`; `tools/state.sh gods` prints the top five
of each of its four tables. The census counts and this file orders; a number is read from the
command, never copied here.

**A split here is a move.** Behaviour held byte for byte, proved by the multiset of the moved lines
(habit 93); the ledger rows that named the file re-pointed to the module holding the row's item
(habit 96); every `pub` narrowed to what a sibling reads; a module's doc comment says what it is for
and nothing about how it came to be (ADR 1023). A bug met on the way is a line under "Found, not
fixed" below, never a change.

## 1. Built — `Viewer` (`crates/viewer-core/src/viewer.rs`), ADR 2004

One `impl` of the census's largest block, over a hundred methods, now one module per concern under
`viewer/`: `opening`, `layout`, `navigation`, `pointer`, `outcomes`, `editing`, `printing`,
`search`, `geometry`, `accessibility`, `answers`, `media`, `scripts`, `anticipation`; the root keeps
the state, the identities, the bounds and the one routing function.

## 2. Built — `ViewState` (`crates/pdf-model/src/view.rs`, with `view/scripts.rs`), ADR 2018

The second block, and the second type by methods once its files are summed. `view.rs` is now the
root — the state, the types a host names, the constructor, the re-exports and the tests — and ten
modules each hold an `impl ViewState` for one concern: `settings`, `optional_content`, `annotations`,
`markup`, `attachments`, `fields`, `field_tree`, `writing`, `pages`, `actions`. The `view/script_*.rs`
files remain separate concerns. ADR 2202 splits `scripts.rs`'s method block into
`commit`, `events`, `edits`, `calculation`, `queries`, `keystroke` and `state` under
`view/scripts/`; its root keeps the script types, limits and shared helpers. The entry named eight modules; the field-tree walk
(`field_tree`) and the reading of an annotation (`annotations`) are the two it did not, and the
fields did not have to be cut last: they call the others through `pub(super)` and no field was
widened.

## 3. Built — `Walk` (`crates/pdf-transform/src/redact.rs`, with `redact/`), ADR 2032

The third block. `redact.rs` is the root — the state, the entry points and the page's planning and
writing — and seven modules each hold an `impl Walk<'_>` for one concern: `text`, `painting`,
`frames`, `images`, `inline`, `graphics_state` and `regions`, beside the six constructions
(`forms`, `located`, `mesh`, `paths`, `shading`, `type3`) that were already there. The entry named
`text`, `paths`, `images` and `forms`; `paths` and `forms` are constructions the walk calls, so its
side of them is `painting` and `frames`. What is left in the root past the walk is the page's
writing (`write_document`, `build_page`, `Carried`) and the sample arithmetic, free functions and
types that are a different split.

## 4. Built — `Rewriter` (`crates/pdf-archive-convert/src/rewrite.rs`, with `rewrite/`), ADR 2112

One `impl` of 65 methods, now a root and eight modules. `rewrite.rs` keeps `Rewrite`, the state
`Rewriter` holds, the object walk, the routing (`rewrite`, `rewrite_array`, `rewrite_dictionary`,
`owed_rewrites`) and the free helpers; each module holds an `impl Rewriter` for one concern: `values`
(an entry restated in place), `appearance_states`, `configurations`, `page_structure` (resources,
boundaries, content taken out of the page, appended pages), `attachments`, `annotations`, `catalogue`
(the catalogue and the interactive form, permissions, signatures) and `streams` (dictionary, filter
chain, data). About 1 100 lines of the root are the `Rewrite` enum and its descriptions, a different split.

## 5. Built — `Tree` (`crates/pdf-model/src/structure.rs`, with `structure/`), ADR 2046

The largest source file. `structure.rs` is the root — the state, the entry points that read `/K`,
`logical_range` and the types and free functions the concerns share — and five modules each hold an
`impl Tree` for one concern: `roles` (roles and namespaces, one walk), `attributes`, `tables`,
`owners` and `logical`; the tests are `structure/tests.rs`. `logical_range` stays in the root until
the clause slot of batch ninety-five that edits it has merged; moving it into `logical` is then one
cut. About 3 000 lines of types and helpers remain in the root, a different split.

## 6. Built — `LoadedFont` (`crates/pdf-font/src/loading.rs`, with `loading/`), ADR 2064

64 methods in one block, now a root and eight modules. `loading.rs` keeps the state (`LoadedFont`),
the entry points (`standard`, `load`, `metrics_only`), the types and free functions the concerns
share, and the tests; each module holds an `impl LoadedFont` for one concern: `opening` (the simple
and the composite route), `findings` (what loading found out and repaired), `codes` (a code, its
text and the inverse), `program` (what the embedded program states), `advances` (widths, vertical
metrics, pair kerning), `glyphs` (a code to a glyph index), `drawing` (outlines, the cache and the
hinting instance) and `substitution` (a stand-in face and its classes). About 1 200 lines of types and free functions remain in the root beside its four test modules (about 1 200 lines more); moving either is a different split.

## 7. Built — the transparency and pattern interpreters (`content/transparency.rs` and `transparency/`, `content/pattern.rs` and `pattern/`), ADRs 2080 and 2081

Two blocks of the one `Interpreter` type (the type is the largest by methods and is already split by
file), and the answer to "one clause or several" was several. `transparency.rs` keeps the group
entry points (`run_transparency_group`, `transparency_group`, `appearance_group`,
`imported_page_group`), the three types they share and the tests; twelve modules hold the rest by
concern: `transfer`, `commands`, `blending_space`, `into_parent`, `press`, `group_runs`, `soft_mask`,
`readings`, `shape`, `knockout`, `implicit_knockout` and `departures`. `pattern.rs` keeps the paint
types and the entry points `pattern`, `tile`, `fill_paint`, `stroke_paint` and `mark_transfer`; eight
modules beside `reach` hold the rest: `initial`, `colouring`, `shading`, `tiling`, `lattice`, `cell`,
`repeat` and `wrapping`. About 1 960 lines of tests remain in the transparency root, which is a
different split; `shape.rs`, `readings.rs` and `blending_space.rs` are each above 550 lines and are
the next cuts if one is wanted.

## 8. Built — `Document` (`crates/pdf-syntax/src/document.rs`, with `document/`), ADR 2096, and `ColourSpace` (`crates/pdf-colour/src/colour.rs`, with `colour/`), ADR 2097

`Document` was one 1 880-line block of 66 methods; `ColourSpace` one 1 740-line block of 45 methods in a
7 600-line file that also held the compositing key, the grey and RGB routes, the presses, the ink
search and the CIE arithmetic. Both are now a root and one module per concern.

`document.rs` keeps the state (`Document`), the entry points (`open`, `open_with_limits`,
`open_with_password`, `empty`), the bounds, the public result types and the tests; nine modules hold
`impl Document` for one concern: `objects` (resolution and the catalogue), `parsing` (one object at an
offset), `repair` (an entry the file disproves), `encryption` (§7.6, both directions), `object_streams`
(§7.5.7), `reports` (what a recovery found), `decoding` (§7.4's chain), `images` (a codec still to be
applied) and `sources` (how a caller reads the decoded bytes); `cache` holds the decoded-stream cache.
About 600 lines of the root are tests, which are a different split.

`colour.rs` keeps `ColourSpace`, `Tints`, `Separations`, `Reading` and the tests (about 1 460 lines);
fifteen modules hold the rest: the `impl ColourSpace` by concern (`parsing`, `separation`, `queries`,
`to_rgb`, `to_cmyk`) and the free types and functions by clause (`compositing`, `spots`, `grey_route`,
`rgb_route`, `conversion`, `device_cmyk`, `press`, `ink_search`, `cie`, `entries`). About 1 460 lines of
tests remain in the root, a different split; `ink_search.rs`, `press.rs` and `spots.rs` are each above
600 lines and are the next cuts if one is wanted.

## 9. Built — `App` (`crates/viewer-ui/src/bin/quorra/surface.rs`, with `surface/`), ADR 2128

`surface.rs` held one `impl App` of 1 652 lines and 30 methods: the frame of a window with a device,
the frame of one without, the bring-up and the settling after it. It is now a root and five modules.
The root keeps `Surface`, `State`, the four accessors (`device_window`, `device_window_ref`,
`composer`, `composer_ref`), `redraw_requested` (the tick that routes to a path) and the free
functions `predicted`, `in_the_window` and `wake_on`; each module holds an `impl App` for one
concern: `device_frame` (adopt, ask, place, the placements and `present`), `device_adoption` (taking
a finished picture in, naming the lane, a reported fault or a refused swapchain), `processor_frame`
(the same tick over `composer`), `bring_up` (the device or the software surface) and `settling`
(the cadence and the compiled pipelines). The entry said to read it against `window.rs` and
`viewer-device`'s `renderer/` first; the cut follows the two paths, and neither file was touched.

## 10. Built — `Encoder` (`crates/render-raster/src/scene.rs`, with `scene/`), ADR 2144

The census's second impl block by lines once the first four were split: one `impl Encoder` of 1 511
lines and 40 methods, the walk that turns a display list into the window's scene. `scene.rs` is now
the root — the state (`Encoder`), the types the concerns share (`ClipOutline`, `ResolvedClip`,
`Admitted`, `ShadedPaint`, `GroupParts`, `FunctionPaints`), the constructors, `commands` (the one
routing walk) and the view bookkeeping — and six modules each hold an `impl Encoder` for one concern:
`clips` (chains, what they admit, §14.11.2.1's crop), `groups` (a group, a soft mask, the knockout
state), `fills`, `shadings` (ramps, function programs, sampled grids, meshes), `images` and
`outlines`. `vocabulary` holds the free functions that state a display-list value as raster's
(transform, colour, blend mode, path, image spec); `own_space` was already there. About 330 lines of
the root are state and types; `shadings.rs` is the largest module at about 530 lines and is the next
cut if one is wanted.

## 11. Built — `Open` (`crates/viewer-core/src/open.rs`, with `open/`), ADR 2160

One document's state and the walk over it: one `impl Open` of 1 356 lines and 44 methods in a
2 545-line file. `open.rs` is the root — the state (`Open`), the types the concerns share (`Spot`,
`Chosen`, `OnScreen`, `Interpreted`, `Done`, `Committed`, `Read` and the rest), the three
constructors (`new`, `read`, `around`), `first_read`, `interpret`, `Preparation` and `Prepared`, and
the tests — and seven modules each hold an `impl Open` for one concern: `deferred` (the outline, the
placed page tree and the document's report, read at first use), `interpretation` (what is stale, the
page showing at a point, the selection's spans), `pages` (a page, its size, the count),
`edits` (resolve, apply, log, replay, commit), `magnification` (zoom, step, scroll origin, with
`raster_extent`, `content_box` and `fitted`), `fragments` (Annex O's parameters) and
`destinations` (§12.3.2.1's views). About 1 150 lines of the root are the state's field
documentation and the types, a different split; `fragments.rs` is the largest module at about 390
lines and `apply_parameter` in it the next cut if one is wanted.

## 12. Built — `Walk` (`crates/pdf-archive/src/survey.rs`, with `survey/`), ADR 2176

The survey's one `impl Walk` of 1 457 lines and 52 methods, in a 4 300-line file. `survey.rs` is the
root — `Survey` and the observation types a requirement reads, the walk's state (`Walk`, `State`,
`Context`, `Operands`), the free functions that classify a space or a profile, and the tests — and
eleven modules each hold an `impl Walk` for one concern: `pages`, `operators` (the stream loop),
`fonts`, `xobjects`, `graphics_state`, `colour_spaces`, `painting`, `patterns`, `records`, `literals`
and `marked_content`. About 1 500 lines of tests and 1 000 of `Survey` and its types remain in the
root, a different split.

## 13. Built — `Session` (`crates/viewer-ffi/src/session.rs`, with `session/`), ADR 2192

The highest ranked block outside the active interpreter work: 1 291 lines and 97 methods.
The root keeps the state, `new`, `reads`, the one command router `handle`, the free helpers and
the tests. Nine modules hold the wrappers by concern: `documents`, `navigation`, `frames`,
`printing`, `editing`, `policy`, `scripts`, `reports` and `archiving`. No visibility widened;
all method signatures and bodies retain their tokens, including literal contents.

## 14. Built — the interpreter's §9 block and its operator loop (`content/text.rs` with `text/`, `content/run.rs`), ADRs 2288, 2304 and 2320

Two blocks of the one `Interpreter` type again. `text.rs` is the root of the §9 block — the types a
sibling outside `text/` reads (`TextObject`, `Coverage`, the re-exported `WordGaps`) and the tests —
over eight children: `show`, `readback`, `word_gaps`, `glyph_painting`, `placement`, `paint`,
`end_object` and `type3` (ADR 2288). `show_text` in `show` is the setup of one string and a loop of
one method per step of §9.4.4 — `read_code`, `place_in_text_layer`, `draw_code`, `advance_past` —
with the string's constants and tallies in one private `ShowString` (ADR 2320). `run.rs`'s loop
reads a token and calls `run_operator`, whose one `match` over Table 50 sends each operator to the
method for its family, the loop's thirteen locals one `Machine` each method destructures (ADR 2304).
The block is still the census's largest by lines, because its families are; section 16 names the
arms that are the next cuts if one is wanted.

## 15. Files with no large block

`viewer-ffi/src/abi/` (the exported surface, one child per concern since ADR 2272; `wc -l` sizes them),
`pdf-colour/src/colour.rs`, `pdf-model/src/appearance.rs` (one `construct`
arm per annotation subtype), `pdf-signature/src/signature.rs`. Test files (`pdf-model/tests/oracle.rs`,
`pdf-archive-convert/tests/archive.rs`, `viewer-core/tests/headless.rs`) are lists of scenes, ranked by
the census but not god classes: the remedy is a directory of test modules by clause, and it is a
different round.

The confined protocol is a root and one codec per concern under `protocol/` — the question and
answer dialogues in `protocol/script_dialogues.rs` and the signature-policy codecs in
`protocol/published_policy.rs` among them (ADRs 2226, 2227, 2256); each move kept helper bodies,
tags and errors, and `tools/state.sh gods` sizes what remains.

The signature root's security-store and legal-attestation concerns live in
private `signature/security_store.rs` and `signature/legal_information.rs`
(ADRs 2216–2217). Fourteen items moved with unchanged tokens and literals;
explicit root re-exports retain the nine public names. The cryptographic
implementation and original tests remain in `signature.rs`.

## 16. Functions

`archive/prepare.rs::of`, of which nine phases are out, each a struct `of` calls in order: `FailedRows`
(ADR 8768), the failed rows and the device rows an output intent is prepared as; then (ADR 8789)
`Destinations`, the destination profiles, the intent and the press; `Surveyed`, the reasons to
walk and the one walk; `Definitions`, the resources defined and the font row they raise;
`ColourDefaults`; `StreamRepairs`, the content-stream repairs in the order each keeps from the
last; `InlineRepairs`; `PacketEdits`, the XMP packet's editors; and (ADR 8847) `AnnotationReads`, the
section 6.3 removals and what reads them — the embedded files, the relocation by default and the
held clips — none of which takes a number from `Spare`, so they are prepared together ahead of the
shipped CMaps and the transcodes, which do; and (ADR 8871), where they stood, `NamedLosses`, the
losses the packet's history names before the packet is written with the three stream preparations
whose entries they are, and `SettledRepairs`, section 5.1's damaged data and section 6.1.13's reals
settled once the photographs are known, both borrowing one `Reads`; and (ADR 8879) four more on
the same `Reads`, none taking a number from `Spare`: `FormReads`, the form's two keys with the
reference XObjects; `HistoryReads`, the history cut with the information rows and the parent tree;
`FontRestatements`, the identity `CIDToGIDMap` with the font maps; and `LastReads`, the structure,
actions, external data and actual texts. What is left is some 900 lines, and what is left in it is
the preparations that do take a number from `Spare` — the shipped CMaps, the transcodes, the
constructed appearances and the fonts, the preserved pages and the attachments, the TrueType
routes, the packet, the `ToUnicode` maps, the two appearance constructions and the boundaries —
each where it takes its numbers, with the histories and the `unless_recorded` withdrawals between
them that read the packet's outcome. A further cut would have to carry `Spare` through a phase in
that order, which is a different argument from the one these phases rest on. The codec
functions under `protocol/` (`command.rs`'s `encode_command` and `decode_command_holding`,
`answer.rs`'s `encode_answer`, `event.rs`'s `encode_event`) are exhaustive matches over a
`viewer-core` enum on purpose and want splitting only if the vocabulary does; so is
`archive/rewrite.rs`'s `Rewrite::describe`, one sentence an arm, which a split could reach only
through a catch-all or an arm that cannot be reached (ADR 8767).

`notes.rs::about_one` is split by the family of sentences it says about one signature (ADR 8766):
`about_one` keeps their order as a sequence of calls — `signer_note`, `coverage_note`,
`range_notes`, `indirect_values_note`, `verdicts`, `reference_dictionary_notes`, and under a
readable CMS value `carried_attribute_notes`, `pades_departure_note` for each departure,
`pades_profile_note`, `signature_policy` and `signing_certificate_notes`. The longest functions
the census prints are tests — `protocol/tests/panel_answers.rs`'s round trip and `launch_path.rs`'s
bands — which are lists of cases, the remedy section 15 names for test files.

`linearize.rs::place` is split (ADR 8574): `place` keeps §F.3's order as a sequence of calls, one
function a step — `page_tree_nodes`, `part_four`, `walk_pages`, `parts_seven_and_eight`,
`part_nine` and the six groups of categories `part_nine` calls — with the two structs the steps
share.

`linearize.rs::lay_out` is split the same way (ADR 8589): `lay_out` keeps the order the layout is
fixed in as a sequence of calls — `cut_parts` (with `parts_four_and_six` and `part_nine_runs`),
`number_items`, `render`, `Entries`, `page_entry` and `extended_identifiers` — with the `Cut` and
`Numbering` they answer.

`function.rs::apply_operator` is split by Table 42's rows (ADR 8613): it routes each operator to
`arithmetic_operator`, `relational_boolean_or_bitwise_operator` or `stack_operator`, one arm an
operator, with the row functions inlined into every arm so that the evaluator matches once, as it
did; the ADR has the instruction counts of the forms that matched twice.

`run_text_op` is three groups of Table 50 (ADR 2336). The text path's long function is
`content/text/show.rs::show_text`, split by what is decided once per show-text operator (ADR 8645):
`font_to_show` (§9.3.1 Table 103), `painting_of_show` (§9.3.6 Table 104 and §11.7.4) and
`ShowString::begin` (§14.8.2.5.3, Table 120) before the loop over its codes, which stays whole.

`run_marked_content_op`'s `BDC` arm, `begin_marked_properties` in `content/run/marked_ops.rs`, looks
the operand's property list up once, by §14.6.2's two forms, and hands that one dictionary to every
entry read from it (ADR 8685): `hides_optional_content` (§8.11.3.2, the one lookup that wants the
group's reference) and `read_property_list` (§14.9's four entries, §14.8.2.2.2's artifact, §14.13.5's
files, §14.7.5.2's `/MCID`).

## 17. Next, in the census's order

`tools/state.sh gods`'s impl-block table, read past the blocks split above: `App` in
`viewer-ui/src/bin/quorra/typing.rs` (split into five modules, section 21, ADR 2424) until the census says otherwise (`Carry` in
`pdf-transform/src/structure.rs` is split into six modules, section 19, ADR 2390; `Vfs` in
`pdf-vfs/src/lib.rs` is split into seven modules, section 18, ADR 2368; `Host` in
`viewer-ui/src/bin/quorra-confined.rs` is split into five modules, ADR 2352); each is split as entry 1 was, by concern, behind the proof the
opening paragraph names.

## 18. Built — `Vfs` (`crates/pdf-vfs/src/lib.rs`, with seven children), ADR 2368

`Vfs` was one impl block of 1 180 lines and 38 methods, and not one `match`, so it was taken and
`Carry` left. `lib.rs` keeps the type, its constructors, the layout and shortfall answers, the
generation and its structs, and the three small helpers every child shares. The children, each
continuing `impl Vfs` where it holds methods: `mount` (which generation is served, and the counters),
`directory` (`list`, `stat`), `reading` (`consult`, `answer`, `open`, the generators), `writing` (the
verbs §7.5.6's update lands) and `inventory` (the free functions that answer what the document has);
`error` holds `VfsError` and `Refused`, `consent` the seam every worker question crosses and what it
counts. Tokens are unchanged; private items a sibling reads became `pub(crate)`, and `Totals::twice`
is the one field widened.

## Found, not fixed

- None in the code the entries moved: each move changed no line of behaviour.
- Several `pub(super)` fields on `GlyphPainting` and `WordGaps` (`content/text/`) are read in one
  sibling only and could be reached through a method (`doc/history/1727`).
- The intra-doc links the splits wrote to `Interpreter::…` and `super::…` are long lines a later
  pass may rewrap (`doc/history/1719`, `doc/history/1727`).

## 19. Built — `Carry` (`crates/pdf-transform/src/structure.rs`, with `structure/`), ADR 2390

`Carry` was one impl block of 1 085 lines and 21 methods. `structure.rs` keeps the module
documentation, the `Host` seam, the data types, `plan` (the one entry that drives the others) and the
free functions that read a `/K` or a `/StructTreeRoot`. The children each continue `impl Carry`:
`reconcile` (Table 354's root entries, `/IDTree`'s refusal and Table 353's flags), `hierarchy` (the
walk that keeps what reaches a page, and the slots it numbers), `wrapper` (Annex L's one `Document`),
`keys` (the parent-tree keys and the plan's small answers), `write` (the rebuilt elements and the
parent tree) and `report` (the warnings). Tokens are unchanged; the eight methods a sibling calls
became `pub(super)`.

## 20. Built — `Interpreter`'s operator loop (`crates/pdf-model/src/content/run.rs`, with `run/`), ADR 2406

The impl block was 1 579 lines. `run.rs` keeps the loop (`run`, `run_source`, `run_from`, `settle_step`, `run_operator`,
the stream's end). The children: `steps`, `operands`, `machine`, `graphics`, `text_ops`, `xobject_ops`, `marked_ops`,
`compat_type3_ops`, `nested` and `notes`; the methods of each Table 50 family are in the file named for it. Tokens are
unchanged; the next block `gods` named was `App` in `crates/viewer-ui/src/bin/quorra/typing.rs`, section 21.

## 21. Built — `App`'s keyboard in `typing.rs` (`crates/viewer-ui/src/bin/quorra/typing.rs`, with `typing/`), ADR 2424

The impl block was 1 039 lines of twenty-five methods. `typing.rs` keeps the types (`Typing`, `Target`, `Aim`,
`Pressed`, `Choosing`, `Drawing`), the caret arithmetic and its tests. The children: `clipboard` (a copy off the page,
a field's copy, cut and paste), `aiming` (which control a press or a focus addresses), `choices` (the open list),
`annotations` (free text being drawn, a note being typed into) and `keys` (one press while a field has the keyboard).
Tokens are unchanged; the eight methods a sibling calls became `pub(super)`.
