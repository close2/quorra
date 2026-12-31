# Annotation editing, a caret, and logical-order selection

Status: **markup is built** (ADR 0196), **a window types into a field** (ADR 0201), **a caret says
where the next character goes** (ADR 0211), **a click places it and a drag selects** (ADR 0225),
**§12.5.6.6's free text is built** (ADR 0238), and so are **the *file's* own free text annotation**
(ADR 0304), **Table 177's callout line** (ADR 0329) and **§12.5.4's border** (ADR 0432). What is
left is five reader verbs — a text note, a reply, a review state, a deletion and a move — planned
in section 4 (ADR 7991), and a flag that waits on the last two.
Priority: 33
Clauses: §12.5.6.6, §12.5.6.10, §12.7.4.3, §7.5.6, §14.8.2.5
Code: `crates/viewer-core/src/command.rs` (`Edit`), `crates/pdf-model/src/view.rs`,
`crates/pdf-syntax/src/write.rs`

`CLAUDE.md`'s exclusion list permits exactly this: what a *user* does to a document already open
is not authoring, and §7.5.6's incremental update is how it is written back — the producer's
bytes stay in the file, byte for byte, under whatever the user added.

## 1. ~~Markup annotations~~ — **done** (ADR 0196)

`Edit::Markup { kind, colour }` marks up what is selected in one of §12.5.6.10's four ways;
`ViewState::add_markup` builds the annotation; §7.5.6's update writes it and appends the reference
to the page's `/Annots`. ADR 0196 has the argument. Three decisions worth keeping here:

- **`Page` gained its own identity**, which is what the three-hundredth session found in the way
  and what this round added because it now has a consumer. `Pages::get` sets it from the `/Kids`
  entry that named the node; the interpreter needs no page-tree walk.
- **The log records what was *done*, not what was asked for.** `Edit::Markup` names its target as
  "what is selected", which is a fact about the moment the command arrived, so `Open::resolve`
  fixes the page and the quadrilaterals before anything reaches the log — undo and redo are a
  replay, and a replay has to reproduce what happened.
- **`/QuadPoints` is in default user space** and everything this crate answers with is in the
  display list's, so `content::page_transform` is public and its inverse is what an author
  composes.

## 1a. ~~Free text~~ — **done** (ADR 0238)

`Edit::FreeText { from, to, colour }` puts §12.5.6.6's annotation over a rectangle a person
**drew**, `Edit::SetFreeText { annotation, text }` says what it says, and `Query::FreeTextAt { at }`
is how a host learns which annotation the drag made — asked at a point inside it, because a host
that can ask needs no event. `viewer-ui` binds `f`, `viewer-confined` carries all three, and ADR
0238 has the argument. Four things worth keeping here:

- **A drag, because this subtype has no text to be over.** §12.5.6.10's four "appear as
  highlights, underlines, strikeouts … in the text of a document" and need only a selection;
  §12.5.6.6 "displays text directly on the page" and has to be given a box. The two corners cross
  in device pixels like every other point in the vocabulary and are mapped to default user space
  by `Viewer` — the map needs the viewport and the scale, which are the window's — before
  `Open::resolve` puts the rectangle in the log.
- **Two verbs rather than one carrying both.** One verb with a rectangle *and* a string would add
  an annotation per keystroke on replay, because nothing in the log would say the second entry was
  about the first one's object. The object is stable across a replay, which is what makes naming
  one in the log sound.
- **The caret needed no new arithmetic.** `appearance::caret`, `offset_at` and `selection` are
  unchanged; `frame` and `laid_out_in` one level below them dispatch on `/Subtype`. §12.5.6.6 sends
  this subtype to §12.7.4.3 itself, so the layout underneath is one layout and only the way in
  differs — which is what this file predicted in one line.
- **The `/DA` this program writes obeys §12.7.4.3's `/DR` `shall`.** A save states `/Helv` in Table
  224's `/DR`, creating the interactive form dictionary where the document has none. This tree
  reads six corpus documents that break that sentence; writing a seventh would be a different
  thing.

## 1b. ~~The file's own free text annotation~~ — **done** (ADR 0304)

`ViewState::set_free_text` takes an annotation the producer wrote as well as one this session added,
`free_text_at` answers for the page's own `/Annots`, and §7.5.6's update writes the annotation with
its new `/Contents` and a **replaced** `/AP`. ADR 0304 has the argument. Four things worth keeping
here:

- **The refusal named an architecture that did not exist.** This file said replacing an object the
  producer wrote is "a decision nobody has made"; §7.5.6's own list is "objects that have been
  changed, replaced, or deleted", the producer's bytes survive it byte for byte, and `write.rs` had
  long taken a map of replacements. What was missing was only
  what `pdf_model::view` was willing to say.
- **Replaced rather than spliced, and the census is the argument.** §12.7.4.3's closing paragraph
  appends its new contents where a stream holds no `/Tx` marked content, and
  `examples/free_text_census` counts **56 of the corpus's 67 free text appearance streams without
  one** — so the splice reading would have drawn the new note on top of the old for five annotations
  in six. A widget's stream is artwork *with* the text in a region; this subtype's whole appearance
  is its text.
- **Table 167 bit 10 is the flag, and bit 8 is not.** `LockedContents` forbids this; `Locked`'s own
  row says it "does not restrict changes to the annotation's contents". Both are read in
  `restriction::asserted` rather than at the edit, so `CLAUDE.md`'s four levels stay reachable.
- **No message was added.** `Query::FreeTextAt` and `Edit::SetFreeText` already said it, and all six
  consumers gained the capability by being recompiled.

## 1c. ~~The callout line~~ — **done** (ADR 0329)

`appearance::callout` draws Table 177's `/CL` — two points or three, with `/LE`'s ending at
(x1, y1) — wherever the annotation states no appearance stream and its `/IT` is `FreeTextCallout`.
ADR 0329 has the argument. Four things worth keeping here:

- **This file said the colour had to be invented, and it does not.** Drawing takes no entry: §8.4.1's
  Table 51 gives the graphics state's colour "Initial value: black", so a construction that names
  none paints in it. What separates this from `/BS`'s border — which stays refused — is not the
  silence they share but which mark the *file* asked for: Table 166's `/Border` gives every
  annotation a border by default, and nothing gives one a callout.
- **The condition is `/IT`'s value, not `/CL`'s presence**, and the other two intents report
  nothing. "[M]eaningful only if IT is FreeTextCallout" is the table's own condition, and a report
  fired outside it would name a gap the clause does not have (trap 11).
- **A fifth entry for ADR 0193's table.** `/CL`'s coordinates are "in default user space", the
  words that ADR found on four other entries, so a free text annotation is no longer bounded by
  `/Rect` — and its text loses nothing, because §12.7.4.3's own example puts the clip inside the
  construction.
- **Trap 8 is the whole instrument**: `examples/free_text_census` counts 0 of 73 free text
  annotations stating a `/CL`, so the fixtures are hand-built pairs differing in the two-point
  against three-point sentence, in `/LE`, in `/IT` and in `/RD`.

## 1d. ~~The border~~ — **done** (ADR 0432)

`appearance::free_text_border` draws §12.5.4's border round the inner rectangle `/RD` names, at
Table 168's or Table 166's width, in Table 168's style, and in black. ADR 0432 has the argument.
Three things worth keeping here:

- **The refusal's reason was a claim about producers, and it had an instrument.** This file said
  the `/Border` default `[0 0 1]` "fires on annotations that said nothing at all about a border".
  `examples/free_text_census` now counts it: **6** of the corpus's 73 free text annotations reach a
  constructed appearance at all, **every one states `/Border`** and **four state a width of zero**,
  so §12.5.4's default fires on none of them and the report's whole population was two annotations
  in one fuzzed document. A reason that says *would* rather than *does* is one nobody has measured
  (trap 11).
- **The colour is a choice and the silence was re-checked before it was recorded.** Every sentence
  in ISO 32000-2 relating a border to a colour was read: a link's (Table 166's `/C`), a widget's
  (Table 192's `/BC`), a collection card's, and a tagged element's `BorderColor`. For an
  annotation's border in general the standard states nothing, so black comes from §8.4.1's Table
  51 "Initial value: black" — the same place `/CL`'s does.
- **A cloudy `/BE` is refused whole and was read by nothing before.** §12.5.4 gives this subtype
  the entry — "Beginning with PDF 1.6, free text annotations may also have a BE entry" — and a
  different border is not an extra mark (ADR 0106). The note is drawn either way.

### What is still owed on this subtype

- **Table 167 bit 8, `Locked`, is still read by nothing**, and now for a reason that is a property
  of the code rather than a prediction: it restricts *deleting* an annotation and *moving* one, and
  this program does neither. The day either lands (section 4's verbs 4 and 5), the §12.5.3 row is
  the one to revisit.

## 2. ~~A caret~~ — **done** (ADR 0211)

`Query::Caret { at, offset }` answers with the segment the next character will be drawn against, in
device pixels of the viewport, and `viewer-ui` draws it: the arrow keys, Home and End move it,
Backspace and Delete take out the character on either side of it, and the tab key aims the keyboard
at whatever §12.5.1's walk lands on when that is a field with text in it. ADR 0211 has the argument.
Three things worth keeping here:

- **The place comes from §12.7.4.3's layout and not from the text layer.** An empty field has no
  glyphs, and 147 of the corpus's first-page widgets are empty text fields — so `Interpretation::text_layer`,
  which this file used to point at, cannot answer the commonest case at all. `variable_text::lay_out`
  computes the caret in the same walk that writes the stream.
- **The standard states no caret**, and §12.5.6.11's caret *annotation* is a different object. What
  it looks like is the host's, exactly as §12.5.1's focus ring is.
- **The host keeps a byte offset and clamps it** to the value the field accepted, because
  §12.7.5.3's `DoNotScroll` truncates — the same reason ADR 0201 has it keep the point and not the
  text.

### ~~A point turned into an offset~~ — **done** (ADR 0225)

`Query::Offset { at, point }` is the caret's inverse and `Query::FieldSelection { at, from, to }` is
the shapes over a range of a value; `viewer-ui` places the caret where a click landed, selects with a
drag, and copies, cuts and pastes inside a field. ADR 0225 has the argument. Four things worth
keeping here:

- **The inverse takes two points and not one.** `at` names the field and `point` is measured inside
  it, because a drag that leaves the widget's rectangle is still a drag inside its value.
- **A selection is a third question rather than two carets.** Table 231 bit 13 lets the layout break
  a value into lines a host cannot see, so the lines *between* the two ends are `pdf-model`'s to
  name. On a single-line field a host could have joined two carets itself; one rule for both shapes
  is what keeps it from needing two.
- **Copy, cut and paste needed no message.** The offsets are into the value a host has already read
  back, so the characters are a slice it holds and the edit is the `Edit::SetField` a keystroke
  already sends. The clipboard is the host's, and the system's is a platform's.
- **A point outside every glyph answers the nearest boundary** rather than refusing, which is a
  choice: a press a host has already decided belongs to a field has to leave the cursor somewhere.

## 3. ~~§14.8.2.5's logical order~~ — **done**

`Tree::logical_range` is the map between the two orders' offsets and
`viewer_core::Query::LogicalSelection` is what asks for it. Two decisions worth keeping:

- **It refuses rather than shortens.** A marked-content sequence the structure tree does not
  reach is not part of the logical content order, and leaving one out of a *page's* reading is
  the clause's own position — but leaving one out of what a person dragged over would be a copy
  that silently lost a paragraph. So the range form answers `Some` only where the tree reaches
  every byte, which makes what comes back a rearrangement of exactly the same characters.
- **A second query, not a second field.** `Query::Selection` is asked sixty times a second during
  a drag and this walks the structure tree.

`31-accessibility-host.md` needs the same map and now has it.

## 4. The five verbs a commenting reader has, and a resize — **built** (ADRs 8069, 8125, 8126, 8166)

A reader can mark up a selection, draw a free text box, attach a file and retype a note, and do the five
things every commenting tool does with a thread another tool wrote: place a note, answer it, accept or
reject it, remove it, or move it. The `quorra-qt`, `quorra-gtk` and `quorra` windows have all five (ADRs
11354 to 11356); the confined windows and the Windows window have the last two. Each is one §7.5.6 incremental update of the
kind `write_additions` and `write_retypings` already write — new objects appended, and a changed
object written again under its own number — so none of them touches `pdf_syntax::Document` and
none invents a mark beyond what Table 166 asks of an annotation a person made.

In the order to build them, each with the test that closes it:

1. ~~**Place a text note**~~ — **done** (ADR 8069: `ViewState::add_note`, `Edit::Note { at, text }` with the
   page under the point). (§12.5.6.4). `Edit::Note { page, at, text }` → `ViewState::add_note`, an
   `Added` Text annotation whose `/Rect` is the icon's size at the point, `/Name /Note`, `/Contents`
   the text, and a `/Popup` placed by `own_window`'s rule so that its window is the one the page
   already opens (§12.5.6.14). It is `add_free_text` without the layout: §12.5.6.4 draws the icon
   whatever the note says, so the appearance is `write_added_appearance`'s icon, and Table 172's
   `/Popup` on a person's markup — left out of review 2379 on purpose — is written here, where a
   `/Contents` finally exists for a window to show. Test: place, save, reopen; one Text annotation,
   its `/Popup` whose `/Parent` is it, and `Query::Popups` shows its text before and after.
2. ~~**Reply**~~ — **done** (ADR 8069: `ViewState::add_reply`, `Edit::Reply`). (Table 172 `/IRT`, `/RT` absent, which is `R`). `Edit::Reply { to, text }` → the same
   `Added` Text annotation as 1, on the page of `to`, with `/IRT` to `to` and no `/Popup` of its own:
   §12.5.6.2's "shall not display replies to an annotation individually but together in the form of
   threaded comments" is what `popups`' threading already does with a popupless reply. Test: the
   review's — reply "ok" to a Text note, save, reopen; `/IRT` names the note and the thread shows it.
3. ~~**Set a review or marked state**~~ — **done** (ADR 8069: `ViewState::set_state`, `Edit::State { to,
   state }`, the model named by the state). (§12.5.6.3, Tables 174 and 175). `Edit::State { to, model, state }`
   → the reply of 2 with `/StateModel` and `/State`. It is the same writer as 2 with two more entries,
   so it lands with 2 or right after it — with one condition 2 does not have. §12.5.6.3: "The T
   entry ... shall specify the user", and the state is set "for the specified user", so a state
   reply is the one annotation this program writes that *requires* Table 172's `/T`. ADR 4175 makes
   the author a host preference, empty by default; where it is empty the verb is refused out loud,
   naming the preference, rather than written without the entry the clause requires. Clearing a
   state another person set is that person's to clear (the state is per user); this reader sets its
   own, which is why a reader that cannot write the reply cannot answer one either. Test: `Accepted`
   on a note under an author, save, reopen; the reply carries `/T`, `/IRT`, both entries; and with
   no author the edit is refused with the reason.
4. ~~**Delete**~~ — **done** (ADR 8125: `ViewState::remove_annotation`, `Edit::Delete { annotation }`).
   The annotation, its Table 172 `/Popup` and its whole `/IRT` thread leave the page's `/Annots`, written
   where the array is, and each object the file states is marked free by `incremental_update_freeing`; one
   this session added is dropped from `added`. Table 167 bit 8 is `Restriction::AnnotationPropertiesLocked`,
   asked by `restriction::locked_in_place` under `Operation::Annotate`'s level. A popup alone, a widget and
   an annotation filing a file attached this session are refused, said before the log. **Still owed**: ADR
   4176's "until it can replace" — a refused import of a name the page holds replacing the holder. Tab order,
   links, retrieval and §14.7.5.3's object references read the page through the view state, and a save takes
   a deleted annotation's object reference out of its element (ADR 8165), searching the tree for it where
   the annotation states no `/StructParent` (ADR 8245).
5. ~~**Move**~~ — **done as a translation** (ADR 8126: `ViewState::move_annotation`, `Edit::Move {
   annotation, from, to }`, a drag's two ends). `/Rect` and every coordinate entry `comments::PLACED` names
   translated in default user space, the `/AP` kept, since §12.5.5 maps the form's `/BBox` into a rectangle
   of the same size by Algorithm 8.1. **A resize** (ADR 8166: `ViewState::resize_annotation`, `Edit::Resize`)
   maps the rectangle onto the new one and every coordinate entry with it, `/RD` scaled, and keeps the `/AP`:
   Algorithm 8.1 scales it into the new rectangle, so no appearance is constructed; Table 168's `/W` and
   Table 166's `/Border` are lengths in `/Rect`'s unit and are kept (ADR 8246). The GTK, Qt and quorra
   windows send all three by `e`'s mode (ADR 8389: a press holds, a drag moves, a corner's drag resizes,
   Delete deletes), asking `Query::Annotation` what is under the pointer; the confined GTK window keeps the
   same state over its worker's answers (ADR 8397), and a `quorra_window` carries the gesture out for
   its caller, the Windows host drawing the outline it reads (ADR 8398). `t`'s free text and a file carried
   to a page reach the same two hosts by the same `Annotating`: the confined window asks its worker
   `Query::FreeTextAt` and gives it the file's bytes (ADR 8429), and a `quorra_window` owes its caller the
   editor and reads the path its picker named (ADR 8430), for the
   document the picker was opened over (ADR 10011). Removing an attached file reaches them too, from one
   list: `attaching::names_of` over the confined worker's `Query::Attachments` answer (ADR 8493), and a
   list a `quorra_window` keeps and takes a choice from by position (ADR 8494).

**What all five share** is a stamp: each is something a person made or changed, so each carries
Table 166's `/M` from the host's clock (`Update::stamp`) and, where the person named themselves,
Table 172's `/T` (ADR 4175); none of them stamps what they did not touch (ADR 7989). Table 167's `Locked` is asked of
4 and 5 (ADR 8125).

## Far, and deliberately so

Editing the page's own *text* is out of scope until the two above exist: it means re-laying-out
content streams whose producer's intent is recorded nowhere.
