# How a form field is filled

Status: **standing** — a walk, not a reference. Read by: a student, or a new contributor, who has
followed [how a page lands on the screen](how-a-page-lands-on-the-screen.md) and now wants to follow
the other direction — a person's keystroke going *into* a document — from the `/AcroForm` entry
that declares a text field, through a window's keyboard, to the bytes a save appends to the file.
`doc/crate-map.md` says what each crate is responsible for; this says what happens **in order**.

**This document is checked and it is also allowed to be wrong, and those two facts are the reason
for its last section.** `tools/conformance/tests/teaching.rs` holds every path and every
`file::name` pair it writes to a file that exists and a name the file contains, and every ADR it
cites to a record. It cannot hold a *sentence* true: when a round moves a stage, the sentence about
the stage is the round's to redraw. Each diagram below ends with a **Maintenance note** that says
which files and records it depends on, so the round that changes one knows which diagram it has
made stale. The rules for that are in [Keeping this document true](#keeping-this-document-true).

## The running example

ISO 32000-2 §12.7.5.3 ends with an EXAMPLE, "the object definitions for a typical text field", and
the walk follows it. Around it are the three objects a file needs for the field to be reachable: the
catalog's `/AcroForm` entry (§12.7.3), the page whose `/Annots` lists the widget (§12.5.2), and the
resource dictionary the field's `/DA` names a font in.

```text
1 0 obj  << /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [6 0 R] /DR 21 0 R >> >>
3 0 obj  << /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Annots [6 0 R] >>
6 0 obj  << /Type /Annot /Subtype /Widget /Rect [100 100 400 220] /P 3 0 R
            /FT /Tx /Ff 4096 /T (Silly prose) /DA (0 0 1 rg /Ti 12 Tf)
            /V (The quick brown fox ate the lazy mouse) /AP << /N 5 0 R >> >>
5 0 obj  << /Type /XObject /Subtype /Form /BBox [0 0 300 120] /Resources 21 0 R >>
stream
/Tx BMC q BT 0 0 1 rg /Ti 12 Tf 1 0 0 1 100 100 Tm 0 0 Td (The quick brown fox) Tj
0 -13 Td (ate the lazy mouse.) Tj ET Q EMC
endstream
21 0 obj << /Font << /Ti 22 0 R >> >>
```

Read aloud: *the document has an interactive form whose one root field is object 6; object 6 is at
once a field and the widget annotation that shows it on page 3; it is a text field (`/FT /Tx`) with
Table 231's bit 13, Multiline, set (`/Ff 4096`); its name is `Silly prose`; its text is drawn in
blue, 12-point, in the font the resources call `/Ti`; it currently says "The quick brown fox ate
the lazy mouse"; and the picture of that, stream 5, has the text inside a `/Tx BMC` … `EMC` pair.*

A person clicks into the field, types " today", presses Tab to leave it, and saves. Everything below
follows those three acts.

Two sentences of the standard frame the whole walk. §12.7.4.3, on why this program has to write a
content stream of its own here when everywhere else it only reads them:

> In such cases, the PDF document cannot provide a statically defined appearance stream for
> displaying the field. Instead, the PDF processor shall construct an appearance stream dynamically
> at rendering time.

and §7.5.6, on how what the person did gets back into the file:

> The contents of a PDF file can be updated incrementally without rewriting the entire file. When
> updating a PDF file incrementally, changes shall be appended to the end of the file, leaving its
> original contents intact.

Between the two sits the rule that shapes every stage: **`pdf_syntax::Document` is never changed.**
What the person typed is a log beside the document (ADR 0065), the page is a pure function of the
bytes, the view state and that log, and only the save turns the log into bytes — appended, never
rewritten (`CLAUDE.md`, the authoring exclusion).

## The whole walk

Six stages. The first is *reading* — what the file declares. The next three are *the edit* — a key
in a window, the value it becomes in the log, and the scripts that may judge it. The fifth is
*drawing* the value, and it joins the page walk at its stage 3. The sixth is *writing* it.

```mermaid
flowchart TD
    FIELD["the file declares a field<br/>stage 1: crates/pdf-model/src/view/field_tree.rs, form.rs<br/>clause 12.7.3, 12.7.4.1, 12.7.4.2"]
    KEY["a key press in a window<br/>stage 2: crates/viewer-ui, crates/viewer-gtk, crates/viewer-qt, crates/viewer-host<br/>clause 12.5.1, 12.7.5.3, ADR 0526, ADR 0244"]
    LOG["Edit::SetField and Command::CommitField into the log<br/>stage 3: crates/viewer-core, pdf-model/src/view/fields.rs<br/>clause 12.7.4, Table 22, ADR 1592, ADR 1787"]
    SCRIPT["the field's scripts judge it<br/>stage 4: pdf-model/src/aform, crates/pdf-script, crates/pdf-script-worker<br/>clause 12.6.3, Table 199, ADR 1579, ADR 1591, ADR 1904"]
    DRAW["the appearance is constructed<br/>stage 5: pdf-model/src/appearance.rs, variable_text.rs<br/>clause 12.7.4.3, ADR 1956, ADR 1974"]
    PAGE["the page walk, from its stage 3<br/>doc/teaching/how-a-page-lands-on-the-screen.md"]
    SAVE["the save appends an update<br/>stage 6: pdf-model/src/view/writing.rs, pdf-syntax/src/write.rs<br/>clause 7.5.6, ADR 1159"]

    FIELD -->|"a FormField a host can place"| KEY
    KEY -->|"the whole value, then the commit"| LOG
    LOG -->|"before a widget takes it, and at the commit"| SCRIPT
    SCRIPT -->|"stands, rewritten, or refused"| LOG
    LOG -->|"the pages showing the field are stale"| DRAW
    DRAW -->|"a form XObject in the display list"| PAGE
    LOG -->|"Command::Save"| SAVE
```

**Maintenance note.** Depends on: `crates/pdf-model/src/view/field_tree.rs`,
`crates/pdf-model/src/form.rs`, `crates/viewer-core/src/command.rs`,
`crates/viewer-core/src/open.rs`, `crates/pdf-model/src/view/fields.rs`,
`crates/pdf-model/src/view/scripts.rs`, `crates/pdf-model/src/appearance.rs`,
`crates/pdf-model/src/variable_text.rs`, `crates/pdf-model/src/view/writing.rs`,
`crates/pdf-syntax/src/write.rs` and `doc/crate-map.md`. Redraw it when a stage moves to another
crate, when scripts stop running between the keystroke and the log, or when the save stops being an
incremental update. The rule it draws — every arrow into the document goes through the log, and only
the save writes a file with them in it (the list kept for a crash holds the log and nothing of the document, ADR 11291) — is
the one to keep true above all.

## Stage 1 — from the catalog to a field (`pdf-model`)

**Question answered:** which fields does this document have, what are they called, and where on
which page is each one?

The catalog's `/AcroForm` is §12.7.3's interactive form dictionary, and its `/Fields` is "[a]n array
of references to the document's root fields (those with no ancestors in the field hierarchy)". A
field may have `/Kids` — more fields, or widget annotations — and the tree is walked by
`crates/pdf-model/src/view/field_tree.rs::field_table`, which every question about fields asks.

1. **The name is built, not read.** §12.7.4.2:

   > For a field that is the child of another field, the fully qualified name shall be formed by
   > appending the child field's partial name to the parent's fully qualified name, separated by a
   > PERIOD (2Eh)

   so `field_tree.rs::qualified_name` extends the parent's name by the child's `/T` as the walk
   goes down. Object 6 has no parent, so its fully
   qualified name is its partial name, `Silly prose`. That name, and never an object number, is what
   every later stage addresses the field by, because §12.7.4.1 makes the value the *field's*: one
   field may own several widgets and they all show the same value.
2. **A field and its widget may be one dictionary.** §12.7.2 says that when a field has a single
   widget, the two "may be merged into a single dictionary containing entries that pertain to both a
   field and an annotation", which is what object 6 is. `field_tree.rs` treats a leaf with no
   `/Kids` as its own widget.
3. **The walk goes to the end of the tree and recovers what the array forgot.** `/Kids` may point
   back up the tree, so a walk down keeps the set of fields it entered and a walk up `/Parent` finds a
   cycle with two positions on the chain, and neither stops at a depth; each field's inherited entries
   are resolved once per document, in `crates/pdf-model/src/inheritance.rs` (ADR 2448); a widget a page lists whose root `/Fields` omits is recovered from the page (ADR 1653). A field or
   widget named through a chain of references is read where the chain ends (§7.3.10, ADR 10362).
4. **The table is asked for at most the page in view, and walked once.** `field_tree.rs::widgets_by_field_name`
   reaches every page and is for what a person asked of the whole document — a typed value, a save;
   `field_tree.rs::widgets_on_page_by_field_name` is what a page being shown asks
   (`CLAUDE.md` principle 2, nothing eager). Neither is walked again per question: `/Fields`' own
   walk and the every-page table are each made once and kept beside the document, in
   `crates/pdf-syntax/src/document.rs::derived`, and a page's recovery goes on from the first without a copy of it (ADRs 4458, 11265). Each
   qualified name in the table is a link to its parent's, so a deep tree costs one link per field
   (ADR 4657).
5. **A host is handed a description, not a picture.** `crates/pdf-model/src/form.rs::fields` turns
   one page's widgets into `FormField`s — the control a field is (`Control`), its flags, its value
   and each widget's rectangle — so that a toolkit can place a real text entry there. A widget no
   person can reach, hidden by its flags, by an action or by its layer, is not among them (ADR 10083).
   `viewer_core::Query::Fields` answers with them (`crates/viewer-core/src/viewer/geometry.rs::form_fields`),
   and `crates/pdf-model/src/view/fields.rs::field_at_in_view` is what a click asks
   (`Query::FieldAt`, in `crates/viewer-core/src/viewer/answers.rs`), under the open view state;
   `fields.rs::field_at` is the same test under the state the document opens in, so a widget on a
   layer its default configuration turns off is no field under the pointer by either (ADR 9321).
   The widgets there are looked up by `field_tree.rs::last_named`, which makes no table (ADR 11265).

```mermaid
flowchart LR
    CAT["catalog /AcroForm<br/>pdf-syntax/src/document/objects.rs<br/>clause 12.7.3"]
    FIELDS["/Fields, /Kids, /Parent<br/>pdf-model/src/view/field_tree.rs<br/>clause 12.7.4.1, ADR 2448, ADR 1653"]
    NAME["fully qualified name: Silly prose<br/>field_tree.rs::qualified_name<br/>clause 12.7.4.2"]
    TABLE["name to widgets, walked once per document<br/>widgets_by_field_name, widgets_on_page_by_field_name<br/>ADR 4458"]
    DESC["FormField, Control, Widget<br/>pdf-model/src/form.rs<br/>clause 12.7.5"]
    ASK["Query::Fields, Query::FieldAt<br/>viewer-core/src/query.rs, viewer-core/src/viewer/geometry.rs"]

    CAT --> FIELDS
    FIELDS --> NAME
    NAME --> TABLE
    TABLE --> DESC
    DESC --> ASK
```

**Maintenance note.** Depends on: `crates/pdf-model/src/view/field_tree.rs`,
`crates/pdf-model/src/inheritance.rs`, `crates/pdf-model/src/form.rs`,
`crates/pdf-model/src/view/fields.rs`, `crates/viewer-core/src/query.rs`,
`crates/viewer-core/src/viewer/geometry.rs`, `crates/pdf-syntax/src/document.rs`,
`crates/pdf-syntax/src/document/objects.rs`, `crates/pdf-model/src/view/field_name.rs`,
`crates/viewer-core/src/viewer/answers.rs`, ADR 1653, ADR 2448, ADR 4458, ADR 4657, ADR 9321, ADR 10083 and ADR 11265. Redraw it
when the field table stops being kept once per document, when a host is handed something other than `FormField`, or when a field
comes to be addressed by anything but its fully qualified name.

## Stage 2 — a key press in a window

**Question answered:** who has the keyboard, and what does a keystroke send?

The standard says almost nothing here. It names a key once for this job — §12.5.1:

> Interactive PDF processors may permit the user to navigate through the annotations on a page by
> using the keyboard (in particular, the tab key).

— and Table 231's bit 13 decides what Enter is: in a field restricted "to a single line" it enters
no character, so it commits. Everything else about a keyboard is a host's documented choice
(`crates/viewer-host/src/keys.rs`, ADR 0526), and that module's own rule is the one that matters
here: **a field being typed into takes the keyboard before the page does**, and
`crates/viewer-host/src/keys.rs::meaning` is asked only for a key that reached the page.

There are two shapes of window, and the difference is who draws the field.

- **The toolkit hosts place a real control.** `viewer-gtk` builds a `GtkEntry` or, for object 6's
  Multiline flag, a `GtkTextView` (`crates/viewer-gtk/src/controls.rs`); `viewer-qt` a `QLineEdit`
  or a `QPlainTextEdit` (`crates/viewer-qt/cpp/window.cpp`). Which control a field is, is decided
  once for every host by `crates/viewer-host/src/form.rs::control_kind`. The page is then drawn
  **without** the widget's appearance underneath, or the person would see the field twice:
  `Command::Delegate`, sent at open, asks for that page (`crates/viewer-host/src/native_window.rs`, ADR 0244 and
  ADR 0245). Where the words would not stand upright, on a page turned on its side by its file or by the
  person, the page keeps drawing them, since a toolkit's control writes upright only: the control is
  there unseen, and in sight while it has the keyboard (`crates/pdf-model/src/form.rs::delegated_widgets`,
  ADR 11251). The toolkit owns the caret and the selection. The window's tools are asked before the control,
  for a few keys alone: F6, which goes round the window's parts, and, while the tools stand large with
  words, Ctrl + F1, Alt with a tab's letter, and a letter or Escape while the letters are shown
  (`crates/viewer-host/src/ribbon.rs::press`, ADR 11188). The menu key, and Shift with F10, opens the
  toolkit's own menu of a text field, with this program's lines beneath it (ADR 11212). A letter with Alt
  alone is the window's too, which GTK's controls leave to it and Qt's would type, as would the search above its comments
  (`crates/viewer-qt/cpp/window.cpp`'s `altChordInAField`, ADR 11282). Every other key is the control's.
- **`quorra` draws the field itself.** It places no toolkit control: a click aims the keyboard at
  the field (`crates/viewer-ui/src/bin/quorra/typing/aiming.rs::aim_at_field`, through `Query::FieldAt`),
  and the caret and the selection are asked of the core (`Query::Caret`, `Query::FieldSelection`)
  so that they sit on the glyphs stage 5 lays out. `crates/viewer-ui/src/bin/quorra/window.rs`'s
  `pressed_at` offers every key to the card it was pressed at — a question, a script's among them,
  the print panel (ADR 8998), *Make Smaller…* (ADR 11586), *Take Them Out…* (ADR 11741), or the three steps of an archive (ADR 11667) — then, where no card was up, to the box of a note and the bar beside marked words while the
  keyboard is in them (`crates/viewer-ui/src/bin/quorra/noting.rs`, ADRs 11354, 11355), then to the menu of a right click while it is open or
  where the key opens it (`crates/viewer-ui/src/bin/quorra/context_menu.rs`, ADR 11212), then to *Find a Command*'s list while it is up or where
  the key opens it (`crates/viewer-ui/src/bin/quorra/commands.rs`, ADR 11166), then to the strip that names the signatures, and what was changed after them, beside the
  page while the keyboard is in it (`crates/viewer-ui/src/bin/quorra/signatures.rs`, ADR 11427), then to the row of tools and the task's bar
  while the keyboard is in them, or where F6 brings it there (`crates/viewer-ui/src/bin/quorra/tools.rs`, ADR 11297), then to the line above the page
  while the keyboard is in it, or where F6 brings it there (`crates/viewer-ui/src/bin/quorra/message_line.rs`, ADR 11213),
  then to the field being typed into, and, past the window's own surfaces — the side panel's
  list among them, while the keyboard is in it (ADR 11250), where they also choose pages (ADR 11705), a line typed there (ADR 11314), and the search above its
  list of comments (ADR 11379), and the switches in the find bar, once Tab has brought it there (ADR 11481) — to
  `crates/viewer-host/src/keys.rs::decide`, which asks the field the focus is on — a button pressed, a
  check box or radio set moved, a choice walked or its list opened (ADR 10053), a comment's box opened by
  Enter (ADR 11354), the frame of *Black Out…* put on the page, moved, sized and kept while that tool is in the hand
  (`crates/viewer-ui/src/bin/quorra/blackout.rs`, ADR 11410) — and then the key table
  for all four hosts (ADR 2092), in which a few keys are each system's own and Alt has rows of its own
  (ADR 11148). One key means something when it is let go too: V, which shows the page as it was signed while it is
  held, and which a field takes as a letter before the table is asked (ADR 11509). The space bar does too on the
  page that the archive's steps show beside the original (ADR 11695). Which `winit` key is which of the table's is
  `crates/viewer-ui/src/winit_input.rs::stated`, one translation for both `winit` windows, and a key that
  was already down as such a window got the keyboard is no press in it (`pressed_elsewhere` beside it, ADR 11573). The
  confined window offers the key to the field the same way over its boundary
  (`crates/viewer-ui/src/bin/quorra-confined/typing.rs`, ADR 0713), reading the field's value back
  from its worker and sending the whole of it as one errand on a thread of its own (ADR 9086). It keeps
  each edit it sent, since the log they are in goes with the worker, and sends them once to the worker
  that replaces a dead one (`crates/viewer-seat/src/kept_edits.rs`, ADR 9821), as it does with those a window that ended
  had not saved, where the person asks for them back (ADR 11293). A letter for a field that no
  page on the screen shows, or that the focus has left, is not sent and is no key of the page (ADR 10318),
  and one typed behind a click waits until the worker has said which field the click reached (ADR 10371). A
  key that reaches its page goes to `crates/viewer-host/src/keys.rs::meaning` directly, because
  `decide`'s question about the focused field is asked of a viewer, and that window's viewer is in the worker
  (ADR 9326).

**A question takes only a key pressed after it was on the screen** (ADR 10370). The document's answer may
put a card up while a person types, and the keys already on their way were meant for the field: they go
there, and Enter among them sends nothing. Which card a key was pressed at is one rule for both `winit`
windows (`crates/viewer-host/src/card_keys.rs`), and the toolkit windows' dialogues drop what comes before
their first paint.

**What waits is done before a value is made.** While a page is read on a thread of its own, some
commands wait for it, and until then the viewer answers as it stood before them. A key or a click
that would be made into a command out of such an answer has what waits carried out first, and is
dropped with a sentence where what it was meant for is gone, by one rule in every window
(`crates/viewer-host/src/in_order.rs`, ADR 10192). It is kept for that as what was pressed, for a second at most (ADR 10734), and
so is one whose answer is still on its way from a worker: it is decided when the answer comes, and what was pressed after it
after that (ADR 11571). Over a worker no answer from before a letter was typed writes over what the control shows
(`crates/viewer-host/src/native_window/hearing.rs`, ADR 11641). Where the worker said that nothing has the focus, and nothing
was sent since that may have given it to a field, a key is the page's at once and waits for no answer (ADR 11724). A Tab pressed before the document is there is kept for it with
the moves of the view (`crates/viewer-host/src/before_the_document.rs`, ADR 11574). *Find a Command*'s list, put up then, stays up as it comes
and keeps the keyboard (ADR 11602).

**In every window a keystroke sends the whole value, not the key.** The six characters " today"
are six `Edit::SetField` commands, each carrying everything the field now says
(`typing.rs::spliced` in `quorra`; each toolkit's changed signal in the others), because the core
decides how much of a value a widget accepts (stage 3) and a key would leave that to the host.
What the field says is read back from the core before each key in `quorra`, with one exception: a
password field answers with bullets (Table 231 bit 14), so `quorra` holds the characters itself while
that field has the keyboard, as the toolkits' password controls do
(`crates/viewer-ui/src/bin/quorra/typing/obscured.rs::Obscured`, ADR 9520).
A check box or a radio button is not typed into: a toolkit's control sends the click and the value it
brings as one `Edit::Turn`, so that one undo takes both back (ADR 10147). Drawn on the page, it is the same
edit in `quorra-confined`, and in `quorra` a value, a press and a release, which the core counts as one step
(ADR 10319).
A file-select field's pathname is ordinary text while it is typed, and
`crates/viewer-host/src/form.rs::commit_of` reads the file it names once, at the commit (ADRs 1216,
3041) — in `quorra` at Enter and at the Tab, the press elsewhere or the page turn that takes the
keyboard out of the field
(`crates/viewer-ui/src/bin/quorra/typing/aiming.rs::leave_field`, ADR 7939). **The end of the typing is its own message**,
`Command::CommitField`: Enter in a single-line field, a toolkit control losing the keyboard, and —
for object 6, whose Enter is a line break — the Tab that moves §12.5.1's focus on (ADR 1592).
Escape ends it the other way, with `Command::CancelField`, which puts back what the field showed
and commits nothing (ADR 2756). Tab
is not a field's key in any window: `quorra`'s field declines it
(`crates/viewer-ui/src/bin/quorra/typing/keys.rs` has no arm for it, and lets Ctrl + S go past in the
same way, whose save takes in what is typed so far), so it reaches
`crates/viewer-host/src/keys.rs::meaning`, whose answer is `Command::Focused`; the confined window
sends `Command::Focused` for Tab itself, whatever has the keyboard
(`crates/viewer-ui/src/bin/quorra-confined/typing.rs::field_key`); and
`crates/viewer-core/src/viewer/editing.rs`'s `move_focus` commits the field it leaves as the focus
moves on. §12.5.1 states the order "on a page" and nothing about a document, so what follows a
page's last stop is a choice (ADR 9440): the walk goes on to the next page that has a stop, turning
the page, and a form that spans pages is filled by Tab alone. The search reads the page tree once
for all the pages it passes (`editing.rs::next_page_with_a_stop`, ADR 9606). The stops are the annotations
`crates/pdf-model/src/tab_order.rs::takes_focus` admits — one a person may interact with that the
page shows, a closed popup being none.

**What is typed belongs to the document it was typed in.** A window shows several documents, and two
of them can hold a field of the same name and the same object number — two copies of one form do. So
what a window holds for a field is kept with the tab: `quorra`'s typing and its hidden characters
(`crates/viewer-ui/src/bin/quorra/app.rs::Showing`), and the native windows' fields changed and not yet committed, a pathname with the ones that take a
file (`crates/viewer-host/src/native_window.rs::Showing`'s `typed_paths`). A person who brings another
document to the front has left those fields, so each is committed first, while its document is still
the one in front (`crates/viewer-host/src/form.rs::commit_all`, ADR 9752). A page that leaves the window under
the person's typing is left the same way, whatever turned it (`commit_gone` beside it, ADR 9986). What a person does
while a page is read may wait for it, and then carries the file, the page and the control it was meant for: where
one of those has gone when its turn comes, nothing is done and the window says so
(`crates/viewer-host/src/in_order.rs::Behind`, ADRs 10262 and 10374). A native
window's placed controls carry the `Sitting` they were built for, and controls of another sitting
are built again rather than updated, even where every name and object matches (ADR 9603). Within one
sitting a control stays, so that the keyboard stays in it, until a script changes what it was made
from — its options, a flag, its limit — and then that control alone is made again, with the
characters and the caret the old one had (`crates/viewer-host/src/form/built.rs::remake`, ADR 9750).

```mermaid
flowchart TD
    PRESS["a key press"]
    QUO["quorra: the field takes the key first<br/>viewer-ui/src/bin/quorra/window.rs, typing.rs<br/>ADR 0526"]
    TK["GTK and Qt: a toolkit control has the keyboard<br/>viewer-gtk/src/controls.rs, crates/viewer-qt/cpp/window.cpp<br/>ADR 0244, ADR 0245"]
    KIND["which control a field is<br/>viewer-host/src/form.rs::control_kind<br/>clause 12.7.5"]
    EDIT["the whole value as an edit<br/>viewer-host/src/form.rs::TypedPaths<br/>ADR 1216, ADR 3041"]
    SET["Command::Edit, Edit::SetField"]
    TAB["Tab: Command::Focused<br/>viewer-core/src/viewer/editing.rs::move_focus<br/>clause 12.5.1"]
    COMMIT["Enter in one line, or the control left: Command::CommitField<br/>Table 231 bit 13, ADR 1592"]
    CANCEL["Escape: Command::CancelField, nothing committed<br/>ADR 2756"]
    QUO --> CANCEL
    TK --> CANCEL
    PAGEKEY["any other key reaches the page<br/>viewer-host/src/keys.rs::decide, then ::meaning<br/>ADR 2092"]

    PRESS --> QUO
    PRESS --> TK
    TK --> KIND
    QUO --> EDIT
    KIND --> EDIT
    EDIT --> SET
    QUO --> COMMIT
    TK --> COMMIT
    QUO -->|"not the field's key, Tab included"| PAGEKEY
    PAGEKEY -->|"Tab"| TAB
    TAB -->|"move_focus commits the field it leaves"| COMMIT
```

**Maintenance note.** Depends on: `crates/viewer-host/src/keys.rs`, `crates/viewer-host/src/form.rs`,
`crates/viewer-host/src/native_window.rs`, `crates/viewer-host/src/ribbon.rs`, `crates/viewer-ui/src/bin/quorra/typing.rs`, `crates/viewer-ui/src/bin/quorra/typing/aiming.rs`,
`crates/viewer-ui/src/bin/quorra/window.rs`, `crates/viewer-ui/src/bin/quorra/commands.rs`, `crates/viewer-ui/src/bin/quorra/context_menu.rs`, `crates/viewer-ui/src/winit_input.rs`,
`crates/viewer-ui/src/bin/quorra-confined/typing.rs`, `crates/viewer-gtk/src/controls.rs`, `crates/viewer-qt/src/host/forms.rs`,
`crates/viewer-qt/cpp/window.cpp`, `crates/viewer-core/src/command.rs`, ADR 0244, ADR 0245,
ADR 0526, ADR 0713, ADR 1216, ADR 1592, ADR 2092, ADR 2756, ADR 3041, ADR 9086, ADR 9326, ADR 9440, ADR 9520, ADR 9603, ADR 9606, ADR 9750, ADR 9752, ADR 10053, ADR 10262, ADR 10370, ADR 10371, ADR 10374, ADR 11148, ADR 11166, ADR 11188, ADR 11212, ADR 11213, ADR 11250, ADR 11251, ADR 11282, ADR 11293, ADR 11297, ADR 11314, ADR 11354, ADR 11355, ADR 11379, ADR 11410, ADR 11427, ADR 11481, ADR 11509, ADR 11571, ADR 11573, ADR 11574, ADR 11586, ADR 11602, ADR 11641, ADR 11667, ADR 11695 and ADR 11724, `crates/viewer-host/src/native_window/hearing.rs`, `crates/viewer-host/src/before_the_document.rs`, `crates/viewer-ui/src/bin/quorra/noting.rs`, `crates/viewer-ui/src/bin/quorra/blackout.rs`, `crates/viewer-ui/src/bin/quorra/signatures.rs`, `crates/viewer-seat/src/kept_edits.rs`, `crates/viewer-ui/src/bin/quorra/message_line.rs`, `crates/viewer-ui/src/bin/quorra/tools.rs`, `crates/viewer-host/src/card_keys.rs`, `crates/viewer-host/src/in_order.rs`, `crates/viewer-ui/src/bin/quorra/app.rs`, and `crates/viewer-ui/src/bin/quorra/typing/keys.rs`,
`crates/viewer-ui/src/bin/quorra/typing/obscured.rs`, `crates/pdf-model/src/tab_order.rs` and
`crates/viewer-core/src/viewer/editing.rs`. Redraw it when a host stops sending whole values, when
`quorra` places a toolkit control, when a field starts taking Tab, when Tab stops crossing pages, when a new host joins — the .NET host of
`doc/rfc/0010-a-windows-native-host-in-dotnet-on-the-c-abi.md` will — or when the commit stops
being a message of its own.

## Stage 3 — the value into the log (`viewer-core`, `pdf-model`)

**Question answered:** may the person change this field, how much of what they typed does it take,
and where is it kept?

`viewer_core::Viewer::handle` receives `Command::Edit(Edit::SetField { field, value })`
(`crates/viewer-core/src/command.rs`) and hands it to
`crates/viewer-core/src/viewer/editing.rs::edit`, which does three things in order.

1. **It asks whether the edit may happen.** First, a tab that shows a signature's signed revision,
   or the file as it was before a save (ADR 11332), is read-only, and `crates/viewer-core/src/viewer/signed_revision.rs::read_only` refuses an edit
   there before anything else: it is not a restriction the document asserts, so no level lifts it
   — the view is the file as it was then (ADR 3992). A document that is only looked at as it was signed, while V is
   held, is put back to its present state first and takes the edit there (`crates/viewer-core/src/viewer/looking.rs`, ADR 11509). The same view declines a form reset or
   an import out loud, refuses a submission's answer and runs no script, so no path changes a value
   there (`crates/viewer-core/src/interact.rs::unchanging`, ADR 8183). Then the reader's policy, which is
   asked of three restrictions. A document can restrict filling in a form — Table 22's bit 9,
   "[f]ill in existing interactive form fields (including signature fields), even if bit 6 is
   clear" — and it can mark the field itself read-only, Table 227's bit 1. `CLAUDE.md` makes how
   much of each is obeyed the *reader's* choice, at four levels, so all are questions asked in a
   place a host can reach: `editing.rs::standing` asks the edit's own operation,
   `Operation::FillInForm`, through `crates/pdf-model/src/restriction.rs::decide`, and
   `editing.rs::read_only_standing` asks `Operation::ChangeReadOnly` at its own level wherever
   `restriction::read_only` finds the field or the annotation marked read-only. The third is a certifying
   signature's: where Table 257's `/P`, or Table 236's of a signature field's lock, does not allow the edit,
   `editing.rs::certified_standing` asks `Operation::BreakCertification` at a level of its own, *ask* as delivered, until
   the person has gone on once in the document (ADR 11520). The strictest of the
   verdicts is the one carried out (`editing.rs::stricter`, ADR 4007): proceed, refuse with a
   sentence, warn, or ask (ADR 0212). An ask holds the edit for `Command::Answer` through
   `editing.rs::ask`, one question a document at a time: a second while one waits is refused out
   loud, so the reader's answer always releases what it was asked about (ADR 8416), and a `yes` that
finds nothing left to release says so rather than doing nothing (ADR 9199). None is a
   refusal hard-coded at the field. An import's values
   are asked `Operation::FillInForm` the same way, once for the whole file and before any of it is
   applied, the file held for a `Command::Answer` under *ask*
   (`crates/viewer-core/src/viewer/outcomes.rs`'s `import`, ADR 8357).
2. **It resolves the edit and logs it.** `crates/viewer-core/src/open.rs::Done` is what was *done*,
   as opposed to what was asked; `Open::commit` (`crates/viewer-core/src/open/edits.rs`) applies the entry to the view state and pushes it, so
   that an undo and a redo replay the log (ADR 1787), and drops what the pages showing the field were read as (`Open::stale`, ADR 11264). What the document did to
   its fields itself — its opening's scripts, a reset, an import, a timer — is no entry a person made
   and is kept beside the entry it followed, so the replay puts it back where it stood
   (`crates/pdf-model/src/view/beside_the_log.rs`, ADR 10051), and with it how its scripts made a field look, where the
   act that ran them is in the log (`crates/pdf-model/src/view/looks.rs`, ADR 11284). What a person's answer lets a script do
   goes with the act that asked while that is the last one, and is a step of its own after it
   (ADRs 10106, 10146), and a press in the command after a button's value goes with that value (ADR 10319). An undo stops only where `crates/viewer-core/src/open/edits.rs::steps_at`
   allows: a field's typing and the commit that ended it are one step, so no undo leaves a field typed
   and uncommitted after the focus has left it (ADR 7933).
   Beside each entry stands what it was in terms of the page — the field's name, what it said before, where it is
   (`crates/viewer-core/src/open/past.rs::noted`) — of which a window makes *Undo: "30 May" to "3 June" on
   page 1* (`crates/viewer-host/src/past.rs::sentence`, ADR 11256), and of the place a small picture beside that line (ADR 11535); and an entry may take an earlier one out,
   which the replay then passes over (ADR 11257).
3. **The view state takes the value.** `crates/pdf-model/src/view/fields.rs::set_field` first asks
   `fields.rs::takes` whether a field of this type can take a value of this shape from a person at
   all: a push button takes nothing, a list box takes only its own options, and a radio set with
   Table 229's `NoToggleToOff` takes only the on-state name of one of its buttons — not `Off`, a
   clear, or a name no button answers to — because "exactly one radio button
   shall be selected at all times" (the hosts' `crates/viewer-host/src/form.rs::toggling` refuses the click first;
   this is the core's own refusal, which a host sending the value directly meets too). It then
   finds every widget of the field by name (stage 1), drops the ones Table 227's bit 1 (or a script's
   `readonly`) makes read-only — unless the reader's level for `ChangeReadOnly` is below `on`, in
   which case the host has lifted the flag through `ViewState::reach_read_only` and those widgets
   take the value too (`viewer.rs::reach_read_only`, ADR 4007) — asks the
   keystroke script (stage 4), encodes the text once as §7.9.2.2's text string, and stores it in the
   view state as an `Entry` beside the document. Where Table 231's bit 24, DoNotScroll, is set, the
   text entered is cut at its end until the value fits its rectangle, and what stood after it stays
   (ADRs 0197, 10052) — the place where
   §12.7.5.3's "no further text shall be accepted" binds, which is why a host sends whole values.
   Table 232's `/MaxLen`, or the `charLimit` a script set on the widget, cuts the same run
   (`fields.rs::char_limit`, ADR 2816, ADR 2980). Typed text is held for its commit and calculates nothing yet: Table 199 runs `/C`
   "when that of another field changes", the same words as `/V`'s, and that change is the commit
   (stage 4, ADR 7654). A clear or a button's state is whole when it is made, so that edit is
   followed at once by one walk of Table 224's `/CO`, each entry's `/C` — one call of the library
   or a script — run once in the array's order
   (`crates/pdf-model/src/view/scripts/calculation.rs::recalculate_scripts`, ADR 1579), a calculated
   value standing once the field's own `/V` takes it (`set_calculated`, ADR 7590).

The view state, `crates/pdf-model/src/view.rs::ViewState`, holds four statements about a value — the
file's `/V`, a reset's `/DV`, an import's value and a person's edit — and the latest wins
(`FieldValue`). One exception: a value an import states of a field *above* a widget's own does not
replace one typed, set by a script, reset to a default or imported nearer the widget (ADR 9861). That is what lets the document stay immutable: drawing asks the view state which of
the four holds for a widget.

**The commit is a second command.** `Command::CommitField { field, by }` reaches
`editing.rs::form_selection`, which calls `editing.rs::commit_typed` (and raises an XFA form's
selection events around it), then `Open::commit_field`, then
`crates/pdf-model/src/view/scripts/commit.rs::commit_field`, which runs the commit's scripts (stage 4) and
answers `Committed::Accepted`, `Committed::Refused` with a sentence the host shows, or
`Committed::Nothing` where nobody was typing. A Tab reaches the same commit without the message: it
is `Command::Focused`, which raises Table 197's `/Bl` on the widget it leaves, and the field is
committed first (`crates/viewer-core/src/viewer/pointer.rs::raise`, ADR 1592); a press on another
annotation raises that `/Bl` before the new annotation's `/D` (ADR 7936). The host hears
`Event::Dirty`, which says whether a save would now write something the file does not hold — a
comparison of the edits themselves and never of a position in the log
(`crates/pdf-model/src/view/work.rs::Work`, ADR 9527), and by which a window tells the first change to a
signed document (ADR 11339) — and, where a script refused, `Event::Reported`. **Escape is a third command**:
`Command::CancelField` reaches `editing.rs::cancel_field`, and `Open::abandon_field` logs
`Done::AbandonField`, which puts back what the field showed before the typing began; no commit
script runs (ADR 2756), and nothing is recalculated, since the typing calculated nothing (ADR 7654).

```mermaid
sequenceDiagram
    participant H as host<br/>viewer-ui, viewer-gtk, viewer-qt
    participant E as Viewer::edit<br/>viewer-core/src/viewer/editing.rs
    participant R as signed_revision::read_only<br/>viewer-core/src/viewer/signed_revision.rs, ADR 3992
    participant P as restriction::decide<br/>pdf-model/src/restriction.rs, ADRs 0212, 4007
    participant O as Open::commit<br/>viewer-core/src/open/edits.rs, ADR 1787
    participant V as ViewState::set_field<br/>pdf-model/src/view/fields.rs

    H->>E: Command::Edit(Edit::SetField)
    E->>R: a signed revision's tab?
    R-->>E: refused there, whatever the level
    E->>P: FillInForm (Table 22 bit 9) at the reader's level
    E->>P: ChangeReadOnly (Table 227 bit 1) at its own level
    E->>P: BreakCertification (Table 257) at its own level, ADR 11520
    P-->>E: the strictest verdict: proceed, warn, ask or refuse
    E->>O: Done::SetField
    O->>V: apply: type takes it, read-only unless lifted, keystroke script, fits
    V-->>O: widgets that took it
    O-->>H: Event::Dirty, the pages showing the field stale
    H->>E: Command::CommitField (or Tab: Command::Focused)
    E->>V: commit_field via Open::commit_field
    V-->>H: Accepted, or Event::Reported with the refusal
```

**Maintenance note.** Depends on: `crates/viewer-core/src/command.rs`, `crates/viewer-core/src/viewer.rs`,
`crates/viewer-core/src/viewer/editing.rs`, `crates/viewer-core/src/viewer/pointer.rs`,
`crates/viewer-core/src/viewer/signed_revision.rs`,
`crates/viewer-core/src/open.rs`, `crates/pdf-model/src/restriction.rs`,
`crates/pdf-model/src/view.rs`, `crates/pdf-model/src/view/fields.rs`,
`crates/viewer-core/src/open/edits.rs`, `crates/pdf-model/src/view/annotations.rs`,
`crates/pdf-model/src/view/scripts.rs`, `crates/pdf-model/src/view/scripts/commit.rs`,
`crates/pdf-model/src/view/scripts/calculation.rs`, ADR 0065, ADR 0197, ADR 0212, ADR 1579,
ADR 1592, ADR 1787, ADR 2756, ADR 2816, ADR 2980, ADR 3992, ADR 4007, ADR 7590, ADR 7654, ADR 9199, ADR 9527, ADR 10051, ADR 10052, ADR 11256, ADR 11257, ADR 11284, ADR 11509, ADR 11520 and ADR 11535, `crates/viewer-core/src/viewer/looking.rs`, `crates/pdf-model/src/view/looks.rs` and `crates/viewer-core/src/open/past.rs`. Redraw it when `Edit::SetField` gains or loses a field, when the restriction
question moves, when the log stops being replayed by an undo, or when the commit stops being an entry
of its own.

## Stage 4 — the field's scripts (`pdf-model`, `pdf-script`, `pdf-script-worker`)

**Question answered:** may the document's own scripts accept, rewrite or refuse what was typed?

A field may carry an additional-actions dictionary, `/AA`, whose entries are §12.6.3's Table 199
triggers. Object 6 has none, so for it this stage is a lookup that finds nothing. Had it one, the
keystroke trigger is the one that runs first — Table 199's `/K`:

> (Optional; PDF 1.3) An ECMAScript action that shall be performed when the user modifies a
> character in a text field or combo box or modifies the selection in a scrollable list box. This
> action may check the added text for validity and reject or modify it.

**When each trigger runs is two sources, and the module says which.** The standard names the
triggers; Adobe's *JavaScript for Acrobat API Reference* ("Form event processing") orders them, and
this tree follows it as evidence, not as the specification: each keystroke runs `/K` in its typing
form, inside `set_field`, *before* any widget takes the value, handed the edit between the field's
text and the new one — `event.change` the characters inserted, `selStart` and `selEnd` the range
they replace (`crates/pdf-model/src/view/scripts.rs::Typed`, ADR 7591); the commit runs `/K` in its
commit form, then `/V` (validate), then Table 224's `/CO` calculation order with each entry's
`/C`, one call or script alike (ADR 7654), each calculated value judged by its own field's `/V`
before it stands (ADR 7590), then `/F` (format) wherever a runner formats
(`crates/pdf-model/src/view/scripts/commit.rs` and
`crates/pdf-model/src/view/scripts/calculation.rs`, ADR 1579 and ADR 1603). A refusal leaves the
field as it was before the typing began, and the sentence reaches the person.

**Two tiers, and only one of them is an engine** (RFC 0008, accepted by the owner).

- **Tier 0** is no engine at all. Nearly every field script in the world is one call of Adobe's
  `AF*` library — `AFNumber_Format(2, 0, 0, 0, "$", true)` — and
  `crates/pdf-model/src/aform/site.rs::of_widget` recognises a script that is textually one such call
  with literal arguments and runs it natively from `crates/pdf-model/src/aform` (ADR 1579).
- **Tier 1** is every other script, handed as data — a `ScriptEvent` out, a `ScriptResult` back — to
  a `ScriptRunner` a host supplies (ADR 1591). The host's runner is
  `crates/pdf-script-worker/src/client.rs::ScriptWorker`, which starts a confined process on the
  first trigger and never at open (ADR 1608 and ADR 1609); in it `crates/pdf-script` evaluates the
  script with the Boa engine under a budget, and one realm per document keeps what the document's
  scripts defined (ADR 1602). Its `event.value` is the field's text at every event, while
  `Field.value` reads a number where the text is one — the choice producers' own scripts show
  (`crates/pdf-script/src/engine/bridge.rs::begin`, ADR 7653). A script's `app.alert` comes back as
  a question, held in the worker, which `quorra` puts on its card and the toolkits in a dialogue
  (ADR 1627). A script a budget stopped changes nothing; one that throws keeps what it did before
  the throw, its `event.rc` included, because the language undoes nothing a throw leaves behind
  (`crates/pdf-script/src/engine/mod.rs::run`, ADR 7589).
- **A worker can be lost, and the next trigger replaces it** (ADR 1609). The engine's budgets stop
  every script they can see, and what they cannot see the host bounds from outside: a run that has
  not answered by `DEADLINE`, a quarter of a second, has its worker killed. That is one of the three
  `crates/pdf-script-worker/src/client.rs::Cause`s — `Deadline`, `Died` for a worker that ended
  without answering, `Garbled` for one that answered with bytes that are not a reply — and `lose`
  records it: the trigger that was running changed nothing, the field keeps its value, and the
  report carries `Death::sentence`, naming the script and why, then that the next trigger starts
  another worker. Nothing is started at once. The next trigger finds no worker, starts one, and
  `ScriptWorker::restore` brings its realm back to where the last one was: it is told every field
  the runner has heard of that the document still names (`State::fields`; one that went with an added page an undo took is forgotten there and in the
  realm, ADR 10229), and every document-level script run so far
  (`State::library`) is run in it again, in the order first run, its edits set aside because they
  were made the first time. Only that is rebuilt — whatever a field's own script left in the old
  realm is gone with it. A script that kills its worker kills it every time it runs, so after
  `MAX_DEATHS`, four, no worker is started for the document again and every later trigger is
  answered with the sentence saying scripts stopped running for it, which is RFC 0008 section 6.8's
  row for a crashed engine.

**And the level is the reader's.** No runner is supplied at the level `off`, which is the default:
then Tier 0 still runs and every other script is reported as not run, never silently skipped.
`crates/viewer-host/src/policy.rs` makes the runner at the levels that run scripts — at `ask`
one question per document comes before the first run, at `warn` each run is said, at `on` it runs. The confined
window runs them at the same levels: the level crosses to its view worker as a command, whose viewer
is handed a relay per document, and each run comes back over the pipe to the runner the window made
(`crates/viewer-confined/src/window_runners.rs`, ADRs 5382, 5397), which lets that runner go when
the document closes (ADR 9571), a form's script asking the
worker's form its questions inside that run (ADR 5501). What a script may reach is this document and
this viewer and nothing beyond (ADR 1904), with two calls that reach past it only as requests:
`app.launchURL` (and `this.getURL`) and `this.submitForm` leave the worker as data, and the viewer
raises them as the very `Event::OpenUri` and `Event::Submit` a link and a submit-form action raise, so
the host's levels for links and for submissions decide them — "a script raising the question a link
raises and never more" (`doc/questions/A193-does-the-owner-accept-rfc-0008-and-how-does-it-answer-its-eleven-questions.md` answer 4, ADR 7253).

```mermaid
flowchart TD
    TRIG["a trigger: /K per keystroke, /K commit, /V, /CO, /F<br/>pdf-model/src/view/scripts/commit.rs<br/>clause 12.6.3, Table 199, Table 224, ADR 1603"]
    SITE["what the script is<br/>pdf-model/src/aform/site.rs::of_widget"]
    T0["Tier 0: one AF call, run natively<br/>pdf-model/src/aform<br/>ADR 1579"]
    RUN["Tier 1: a ScriptRunner the host supplied<br/>viewer-host/src/policy.rs<br/>ADR 1591, ADR 1616"]
    WORK["the confined worker<br/>pdf-script-worker/src/client.rs, worker.rs<br/>ADR 1608, ADR 1609"]
    LOST["a worker lost: Cause::Deadline, Died, Garbled<br/>Death::sentence; the next trigger starts another, restored<br/>at MAX_DEATHS, no more"]
    ENG["the engine and one realm per document<br/>pdf-script/src/engine<br/>ADR 1602, ADR 1904"]
    NONE["level off: not run, and reported"]
    VERDICT["stands, rewritten, or refused<br/>back into ViewState"]

    TRIG --> SITE
    SITE -->|"one library call"| T0
    SITE -->|"any other script"| RUN
    RUN --> WORK
    WORK --> ENG
    WORK -->|"deadline, death, garbage"| LOST
    LOST -->|"the next trigger: State::fields, State::library"| WORK
    SITE -->|"no runner"| NONE
    T0 --> VERDICT
    ENG --> VERDICT
```

**Maintenance note.** Depends on: `crates/pdf-model/src/view/scripts.rs`,
`crates/pdf-model/src/view/scripts/commit.rs`, `crates/pdf-model/src/view/scripts/calculation.rs`,
`crates/pdf-model/src/view/scripts/keystroke.rs`, `crates/pdf-model/src/view/fields.rs`,
`crates/pdf-model/src/aform/site.rs`, `crates/pdf-model/src/aform/mod.rs`,
`crates/pdf-script/src/lib.rs`, `crates/pdf-script/src/engine/mod.rs`,
`crates/pdf-script/src/engine/bridge.rs`, `crates/pdf-script-worker/src/client.rs`, `crates/pdf-script-worker/src/worker.rs`,
`crates/viewer-host/src/policy.rs`, `crates/viewer-confined/src/window_runners.rs`,
`doc/rfc/0008-a-script-is-a-document-acting-on-its-reader.md`, ADR 1579, ADR 1591, ADR 1602,
ADR 1603, ADR 1608, ADR 1609, ADR 1616, ADR 1627, ADR 1904, ADR 5382, ADR 5397, ADR 5501,
ADR 7253, ADR 7589, ADR 7590, ADR 7591, ADR 7653, ADR 7654, ADR 9571 and ADR 10229.
Redraw it when the order of the commit's triggers changes, when a third tier appears, when the
worker stops being a process of its own, when a lost worker's realm is rebuilt from anything but the
fields and the document-level scripts, or when the default level changes.

## Stage 5 — the appearance is constructed (`pdf-model`)

**Question answered:** what does the field look like now that it says something its stored stream
does not?

The edit made stale every page that shows one of the field's widgets, and no other: what a page's
content reads of the view state did not move, and each annotation reads only what is said of itself
(`crates/pdf-model/src/view/drawn.rs`, ADR 11264). Only where pages changed places are the annotations
of them all read again, since those at a number are then another page's. The first edit on a page interprets it again whole
and keeps its content half; every later one runs only the annotations again over that half
(`crates/pdf-model/src/content.rs::replace`). Either way the page walk's stage 3 draws the page's
annotations after its content
(`crates/pdf-model/src/content/annotations.rs::draw_annotations`, §12.5.5). For object 6,
`draw_annotations` asks the view state about the widget (`ViewState::annotation_on`, which gathers
`ViewState::annotation`'s `AnnotationView`, whose `value` is now `FieldValue::Edited`) and hands it
to `crates/pdf-model/src/annotation.rs::decide`, which finds a stored appearance, stream 5, that shows the *old* value. §12.7.2 forbids drawing it:

> If such an object defines an appearance stream, the appearance shall be consistent with the
> object's current value as a field.

So `crates/pdf-model/src/appearance.rs::regenerates` answers yes — a value this program replaced
makes the stored stream stale whatever `/NeedAppearances` says — and `appearance.rs::regenerate`
does what §12.7.4.3 states for an existing stream: it copies the needed resources from `/DR` in,
and replaces what lies between `/Tx BMC` and its `EMC`, so the producer's own background and border
survive. A stream with no such pair has the text appended after its marks, a rich-text value is
built whole, and a value that cannot be laid out leaves the stored marks as they were. A widget with no `/AP` at all is built whole by `appearance.rs::construct`.

The text inside the pair is `crates/pdf-model/src/variable_text.rs::lay_out`, reached through
`appearance.rs`'s `field_text`:

1. **The `/DA` string is read** (`variable_text.rs::DefaultAppearance`): `0 0 1 rg` is the colour,
   and `/Ti 12 Tf` the font and size, where the name "shall match a resource name in the Font
   entry of the default resource dictionary". A size of zero would be auto-sized: the largest size
   at which the text fits, and for a list box never below six points for the number of its rows,
   so a long list shows fewer options rather than smaller ones (`variable_text.rs::auto_size`, ADR 8757).
2. **The font is loaded once**, not once per field. `variable_text.rs::LayoutFonts` holds what one
   interpretation loaded (ADR 1956), at most `LayoutFonts::KEPT` of them, a font past those loaded
   and not kept. A font an earlier layout loaded is found first; one `/DR` names by reference is
   then asked of the open document's `crates/pdf-model/src/content/font.rs::FontCache`
   (`LayoutFonts::sharing`), so the appearance's own `Tf` later finds the same font (ADR 1974). The loaded font carries the
   classes of repair its load logged (`LoadedFont::repaired`), and the page that draws the
   appearance says them in its `repaired` when that `Tf` selects the font, as for any font its
   content selects (ADR 6261). A `/DA` font `/DR` does not define gets a stand-in and a report
   (ADR 0112), and the stand-in goes into the spliced stream's `/Resources` under that name. A
   value a person typed whose `/DA` names no face that can set it — no `Tf`, a font that will not
   load, a vertical writing mode — is set in `variable_text.rs::FALLBACK_FONT`, the compiled-in
   Helvetica, under a name the resources do not hold, and reported (ADR 6093); the file's own
   value keeps the refusal and its stored marks. A letter the document's own font has no code for is
   left out and reported; only a PDF/A conversion, which may not hold part of a value, sets the value
   in another face (ADR 11156).
3. **The value is formatted**, where the field has a `/F` script: `appearance.rs`'s `Formatting`
   runs a Tier 0 call, or shows what a runner displayed — except for the value a person is still
   typing, which shows as typed until it is committed (ADR 1579).
4. **The text is laid out**: Table 228's `/Q` places it, Multiline wraps it at the rectangle, and
   where a baseline sits and how far apart two lines are is a documented choice, because §12.7.4.3
   leaves "positioning values it determines to be appropriate" to the processor.

The result is a form XObject in the display list like any other appearance, and from there the page
walk's stages 4 to 7 draw it. **In the toolkit hosts this picture is not drawn** — the page was
delegated (stage 2), but for a field whose words lie turned — and the control shows the value instead, the field's formatted text once it is
committed (ADR 1604).

```mermaid
flowchart TD
    STALE["the pages showing the field are stale<br/>viewer-core/src/open/interpretation.rs::stale"]
    ANN["draw_annotations<br/>pdf-model/src/content/annotations.rs<br/>clause 12.5.5"]
    DEC["annotation::decide is handed the view state's answer<br/>pdf-model/src/annotation.rs, pdf-model/src/view/annotations.rs<br/>FieldValue::Edited"]
    REGEN["the stored stream is stale: splice /Tx BMC to EMC<br/>appearance.rs::regenerates, regenerate<br/>clause 12.7.2, 12.7.4.3"]
    BUILD["no /AP: built whole<br/>appearance.rs::construct"]
    FMT["/F where a script formats<br/>appearance.rs Formatting<br/>ADR 1579"]
    LAY["/DA, /Q, the font, the lines<br/>pdf-model/src/variable_text.rs::lay_out<br/>clause 12.7.4.3, ADR 0112"]
    FONT["the font loaded once<br/>LayoutFonts, pdf-model/src/content/font.rs FontCache<br/>ADR 1956, ADR 1974"]
    XOBJ["a form XObject in the display list<br/>page walk, stage 3 onward"]

    STALE --> ANN
    ANN --> DEC
    DEC -->|"a stored /AP"| REGEN
    DEC -->|"none"| BUILD
    REGEN --> FMT
    BUILD --> FMT
    FMT --> LAY
    FONT --> LAY
    LAY --> XOBJ
```

**Maintenance note.** Depends on: `crates/pdf-model/src/content/annotations.rs`,
`crates/pdf-model/src/annotation.rs`, `crates/pdf-model/src/view/annotations.rs`,
`crates/pdf-model/src/appearance.rs`, `crates/pdf-model/src/variable_text.rs`,
`crates/pdf-model/src/content/font.rs`, `crates/viewer-core/src/open/interpretation.rs`,
`crates/pdf-model/src/view.rs`, `crates/pdf-model/src/view/drawn.rs`, `crates/pdf-model/src/content.rs`,
`crates/pdf-font/src/loading/findings.rs`, ADR 0112, ADR 1579, ADR 1604, ADR 1956, ADR 1974,
ADR 6093, ADR 6261, ADR 8757 and ADR 11264. Redraw it when an edited value stops making the stored stream stale,
when the splice gives way to a whole reconstruction, when the layout's font cache moves, or when a
toolkit host starts drawing the widget's appearance under its control.

## Stage 6 — the save appends an update (`pdf-model`, `pdf-syntax`)

**Question answered:** how does the edit leave the program without touching a byte the producer
wrote?

`Command::Save` reaches `crates/viewer-core/src/viewer/editing.rs::save`, and where a worker has the document it is
kept in the window until what the window asks or says before a save is known
(`crates/viewer-host/src/native_window/hearing.rs::keeps_a_save`, ADR 11641). A tab showing a
signature's signed revision, or the file as it was before a save, refuses the save first, as it refused
the edit in stage 3, whatever the level (ADRs 3992, 11332); *Save a Copy…* there writes the bytes shown, exactly and
with nothing appended (`crates/viewer-host/src/saving.rs::copied_whole`, ADR 11506). Then every field still holding typing is committed, the focus staying where
it is, so that what the save's scripts read and what it writes is the committed value
(`editing.rs::commit_every_typing`, ADR 7935). Then `before_save` runs Table 200's `/WS` document script and an XFA form's
`preSave`, so that whatever they write into a field is in the update; a `preSave` that declines the
save is the document's restriction on its reader, asked at the reader's level for
`Operation::Save` (ADR 2763): the level judges only that declining — proceed writes, warn writes
and says so in `Event::Warned`, ask holds the save in `Held::Save` and says so in `Event::Asking`
until a `Command::Answer`, refuse writes nothing and says so in `Event::Refused` — and a save no
`preSave` declined is written at every level (`crates/pdf-model/src/restriction.rs::verdict`). A
save not written still fires the `postSave` its `preSave` pushed, but not `/DS`. A written save goes
to `crates/pdf-model/src/view/writing.rs::save`, then `/DS`.

An update is written where each value is held, so a dictionary named through a chain of references
is written at the chain's end and every other way to it finds the new one (ADR 10362). A save that
would leave out something the person did is refused whole and nothing is written
(`SaveError::Unheld`, `crates/pdf-model/src/view/writing/unheld.rs`, ADR 10338).

1. **One replacement object per field typed into.** `ViewState::save` walks the view state's
   edited values — the log replayed into them — and, for
   object 6, writes a copy of the field dictionary with the new `/V`. §12.7.4.1's `/V` is
   inheritable, so the value goes on the dictionary that already holds one — here the widget itself,
   since field and widget are merged.
2. **The appearance goes with it**: `writing.rs`'s `Update::write_appearance` asks
   `crates/pdf-model/src/appearance.rs::for_saving` for the bytes this program would draw (stage 5)
   and writes them as a **new object**, under a number the update allocates, carrying stream 5's
   dictionary (`/Matrix` and whatever else its producer stated) but not its number. The widget's
   own copy — object 6 again, since field and widget are merged — gets an `/AP` dictionary of its
   own whose `/N` points at the new stream (§12.7.4.3: "[t]he new appearance stream becomes the
   normal appearance ( N ) in the appearance dictionary associated with the field's widget
   annotation"), and a stored `/R` or `/D` is rewritten beside it or removed (ADR 3954). Stream 5
   is left exactly as it was, unreferenced. That is deliberate (ADR 3953): §7.5.6's update replaces
   an object for every reader of the file, and a generated form often gives every blank field the
   same `/Tx BMC EMC` stream, so writing under stream 5's number would draw this value in every
   widget that names it. The cost is one object nothing points at, which a reader ignores.
3. **What could not be written is said.** A widget whose appearance could not be laid out, or only
   in part, or only in a face its `/DA` did not name (ADR 6093), is named
   and Table 224's `/NeedAppearances` is set for exactly that case (ADR 1159); a Table 231 bit 14
   password field's value is not written at all, and the person is told (`Written::withheld`).
   The walk follows the one field typed into; the same update also carries, through their own
   writers in `writing.rs`, every annotation a person or an import added (`write_additions`, the
   host's `/M` only on what a person made or retyped, ADR 7989, and on what a person made a
   `/CreationDate` at the same instant and an `/NM` of its own, ADR 9376), a free text note
   of the file's own that a person retyped (`write_retypings`), every annotation a person moved,
   resized, gave another colour (ADR 11380) or deleted, or an import replaced under its Table 166 `/NM` (ADR 8357)
   (`write_rearrangements`: the annotation again under its own number, or the
   page's `/Annots` without it, its objects marked free and its §14.7.5.3 object reference taken out
   of its structure element — found through its `/StructParent`, or searched for from the root where
   no key leads to it, a reference held by an element written inline taken out by writing the
   nearest numbered object again, and `Written::structure_unsearched` naming one the search's budget
   did not reach — ADRs 8125, 8126, 8165, 8166, 8245, 8325), every field an import replaced
   (`write_imported_values`), every field a reset set back (`write_resets`, a sibling that inherited
   the value a reset took from their parent given it on itself unless a later pass writes one, ADR
   8181) and every §12.7.8.3.3
   template page an import added, written after the document's last page through the page-tree
   splice (`write_appended_pages`, ADR 6110) with copies of its annotations and its widgets'
   fields under the names Table 252's `/Rename` decides
   (`crates/pdf-model/src/view/writing/template_widgets.rs`, ADR 6157), the values a renaming
   template's `/Fields` stated written onto those copies with appearances built from them (ADR
   6205); such a page of another file is written as the objects the document already stands with, its
   widgets and fields among them (ADR 10082). What such pages, and the values and appearances of an import, may make the save write is
   counted where they are taken in and refused there past its bound (ADR 10226): `Written::appended_without` names what each was written without, and
   `Written::unwritten_pages` counts a page the tree gave no place to. Where the form is a
   hybrid one, §K.2's "[t]he XFA field values shall be consistent with the corresponding V entries
   of the PDF field objects" makes the save replace the `datasets` packet's stream too, with each
   changed field's data value holding its new `/V` and every other byte the producer's
   (`ViewState::write_xfa_data`, ADR 2396); `Written::xfa_unkept` names a field it could not
   follow. A title, an author, a subject or keywords a person gave are written in both places a file
   says them (`crates/pdf-model/src/view/information.rs`, ADR 11314). Pages a person deleted, moved, turned or duplicated are
   written last of these: the tree, and the labels and the outline where they change (`crates/pdf-model/src/view/writing/page_order.rs`); what was done
   on a page taken out goes with it, but a field whose every widget was there stays in the form with its value (ADR 11675). An attached file taken out of the document leaves its
   objects in use where anything else names them, and the person is told what does (ADR 10396).
   A save with nothing to write appends nothing (`Written::unchanged`, ADR 4021).
4. **The bytes are §7.5.6's.** `crates/pdf-syntax/src/write.rs::update_section` returns what is
   appended: the new objects, a cross-reference section for them and for any object the update
   frees, and a trailer whose `/Prev` points at the old one. It returns with them the length and the
   digest of the file they follow, and nothing of the file itself, because the window holds that file open: a save
   costs what was typed and not what the document weighs (ADR 10158). On `Event::Appended` every window
   copies the document's file and writes the section after it, into a new file that takes the document's name
   once the disk holds it (`crates/viewer-host/src/saving/into.rs::save_update`, ADR 11289), or beside the original
   through `crates/viewer-host/src/saving.rs::appended`. Which of the two the person says once, at their first save
   (ADR 11288); beside it is also where a save goes when the file has another name, may not be written, or is not the
   one that was opened any more. `quorra` calls it from
   `crates/viewer-ui/src/bin/quorra/files.rs::write_appended`, the toolkits from
   `crates/viewer-host/src/native_window/saves.rs::written`, and both writers sync the file and its directory
   before they answer, on Windows the file alone, which has no call for the other (ADR 11320). The document goes on being read through the file that was opened, so a second save writes one update
   over the same producer's bytes and not another behind the first. A window with a dialogue for *Save a Copy…* writes the same bytes at the place the person
   chose instead, never over a document open in it (`saving.rs::copied_with_an_update`, ADR 11172). The copy is refused where another program has written to the file since it was opened, or
   where its bytes are not the ones the digest was taken of (`write.rs::Prefix::copy`). A document held in memory has
   no file to copy: its save is `Event::Saved`, the file whole, and `saving.rs::saved` writes it. A worker that was
   handed the bytes of a file on disk, as on Windows, answers with the file whole too, and the window writes what follows its own file as it writes any update (ADR 11812). A
   confined window's worker is not believed: its bytes are written only in the
   answer to a save the person asked for, once (`crates/viewer-confined/src/asked.rs`, ADR 10442), and only
   after the file it was handed: bytes that do not begin with the whole document are written by no window
   (`crates/viewer-host/src/saving.rs::extends`, ADR 11720), and the C interface hands them to no caller (ADR 11807). Only then does the window send `Command::Written`, and only that takes the
   unsaved mark off: handing the bytes over is not writing them, and a write that fails leaves the
   reader's work marked unsaved (ADR 8415). Either way the line above the page says which it was
   (`crates/viewer-host/src/message_line/about.rs::landed` and `written`, ADR 11213), and after a value was replaced it says that
   the earlier one is still in the file (ADR 11290), with *Save a Clean Copy…* as its answer: the same bytes go to a confined worker instead,
   which writes the document whole and without its past, and the unsaved mark stays (`crates/viewer-host/src/clean.rs`, ADRs 11329, 11330). *Save a Copy with a Password…* and *Save a Copy without a Password…* go the same way (ADR 11375). So does *Save a Copy for Certain People…*, which only the holder of a key to one of the certificates chosen can open (ADRs 11543, 11547). *Make Smaller…* weighs the same bytes, so the file it writes holds the value too, and the unsaved mark stays (`crates/viewer-host/src/native_window/smaller.rs`, ADR 11586). An archive copy, made in three steps in the same dialogue, is made of the file as it was opened, and where something typed is not saved yet the dialogue says that it is not in it (`crates/viewer-host/src/archiving/steps.rs`, ADR 11667). The Windows window prints a document from the bytes a save would write, made in memory, so paper has what was typed and the unsaved mark stays (`crates/viewer-host/src/printing/standing.rs`, ADR 11757); what an action hid, which no file says, the print is told beside them (ADR 11802). The line that says a copy is written has what can be done with it: opened, shown in its folder, sent, or taken on to the next errand (`crates/viewer-host/src/errand/ending.rs`, ADR 11658). In every copy `clean.rs` makes
   a signed field is left out whole with its box, since the copy is not what was signed, and one that waits for a signature stays (ADR 11519). Where the person asks for it, a clean copy has no field left: the
   picture each widget shows is drawn by its page's own content, and one that cannot be is named and stays
   (`crates/pdf-transform/src/clean/joined.rs`, ADR 11524). The word goes to the file the bytes were made of, and not to
   one that has opened in its tab since (ADR 10374). What the mark is then measured against is the work those
   bytes were made of, so an edit made while they were being written stays unsaved (ADR 9527).
   Of a document somebody signed, the bytes written are compared with what was signed, as they were when it was opened, so what the person
   typed has its place beside the page too (`crates/viewer-host/src/native_window/changes_since.rs`, ADR 11463).
5. **Where nothing can be appended, a copy is offered.** A file whose table was rebuilt by searching has no section for `/Prev` to name, one whose key hashes
   an identifier it does not state would open for nobody after an update, and one whose page tree
   leads to no page has no place for a page an import added (ADR 10364). `write.rs` refuses the first two and `crates/pdf-model/src/view/writing.rs` the third, `crates/pdf-model/src/view.rs::offers_fresh_copy`
   knows them, and the window asks whether to write the document whole, with the edits, as a new file beside the
   original (`crates/viewer-host/src/saving.rs::fresh_copy_question`, ADRs 4219, 10241), or at the place chosen for a copy. On a yes the bytes are
   `crates/pdf-syntax/src/write.rs::fresh_copy`'s, encrypted afresh where the document is encrypted and
   not at all where it is not (ADR 10241); on a no the edits stay in the log, unsaved. A copy holds
   every page shown and every edit, or none is written (`SaveError::Lacking`, ADR 10327), and where the
   tree leads to no page it states one over the pages found by searching and the window says so
   (`crates/pdf-model/src/view/writing/found_pages.rs`, ADR 10326).
6. **Where places are marked to be blacked out, the window asks first.** A mark is an annotation in the same
   update and takes nothing out of the file, so the save is held until the person says that the words may stay in it
   (`crates/viewer-host/src/blackout.rs`, ADR 11411). *Take Them Out…* is the other way: the same bytes,
   the field's value among them, go to the confined worker of item 4, which makes a new file without what is
   marked; its pages are held against these in the dialogue before a place for it is asked for, and the unsaved mark stays
   (`crates/viewer-host/src/blackout/taking_out.rs`, ADRs 11451, 11741).

**And the loop closes when the file is opened again.** §7.5.6 binds the reader too: "it shall build
its cross-reference information in such a way that the most recent copy of each object shall be the
one accessed from the PDF file." `crates/pdf-syntax/src/xref.rs` reads sections newest first and the
first writer of an object wins (ADR 0100), so the next open reads object 6's new `/V` and its new
`/AP`, which leads to the new stream and never to stream 5, and the field says what the person typed — with the producer's bytes still in the
file beneath it.

```mermaid
flowchart TD
    CMD["Command::Save<br/>viewer-core/src/viewer/editing.rs::save<br/>a signed revision refused first, ADR 3992<br/>Table 200 /WS, XFA preSave"]
    LEVEL{"a preSave declined it?<br/>Operation::Save's level, restriction.rs::verdict<br/>ADR 2763"}
    HELD["ask: Held::Save, written on a yes<br/>refuse: Event::Refused, nothing written"]
    LOGW["ViewState::save over the edited map<br/>the log replayed into it<br/>pdf-model/src/view/writing.rs<br/>clause 12.7.4.1; /DS after"]
    VAL["the field dictionary with its new /V"]
    AP["the appearance as a new object, /AP /N on the widget<br/>Update::write_appearance, appearance.rs::for_saving<br/>ADRs 3953, 3954"]
    OWED["what could not be written, named<br/>/NeedAppearances, ADR 1159; Table 231 bit 14"]
    INC["after the original bytes: new objects, xref, trailer /Prev<br/>pdf-syntax/src/write.rs<br/>clause 7.5.6"]
    HOST["Event::Appended: the file copied, the section after it<br/>a new file that takes the name, or one beside it, synced<br/>then Command::Written takes the mark off<br/>viewer-host/src/saving.rs, viewer-host/src/saving/into.rs, ADRs 8415, 10158, 11289"]
    REOPEN["the next open: newest section first<br/>pdf-syntax/src/xref.rs<br/>clause 7.5.6, ADR 0100"]

    CMD --> LEVEL
    LEVEL -->|"no, or proceed, or warn"| LOGW
    LEVEL -->|"ask or refuse"| HELD
    LOGW --> VAL
    LOGW --> AP
    LOGW --> OWED
    VAL --> INC
    AP --> INC
    INC --> HOST
    HOST -.->|"opened again"| REOPEN
```

**Maintenance note.** Depends on: `crates/viewer-core/src/viewer/editing.rs`,
`crates/pdf-model/src/view/writing.rs`, `crates/pdf-model/src/appearance.rs`,
`crates/pdf-syntax/src/write.rs`, `crates/pdf-syntax/src/xref.rs`,
`crates/viewer-ui/src/bin/quorra/files.rs`, `crates/viewer-host/src/native_window.rs`,
`crates/viewer-host/src/saving.rs`, `crates/viewer-host/src/saving/into.rs`,
`crates/viewer-host/src/native_window/saves.rs`, `crates/viewer-core/src/viewer/signed_revision.rs`,
`crates/pdf-model/src/view/script_model.rs`, `crates/pdf-model/src/restriction.rs`,
`crates/pdf-model/src/view/writing/template_widgets.rs`, ADR 0100, ADR 1159, ADR 2396, ADR 2763, ADR 3953,
ADR 3954, ADR 3992, ADR 4021, ADR 4031, ADR 6110, ADR 6157, ADR 6205, ADR 8245, ADR 8325, ADR 8415, ADR 9527, ADR 9568, ADR 10082, ADR 10158, ADR 10226, ADR 4219, ADR 10241, ADR 10374, ADR 11172, ADR 11213, ADR 11288, ADR 11289, ADR 11290, ADR 11314, ADR 11320, ADR 11332, ADR 11411, ADR 11451, ADR 11506, ADR 11519, ADR 11524, ADR 11543, ADR 11547, ADR 11586, ADR 11641, ADR 11667, ADR 11675, ADR 11720, ADR 11757, ADR 11802, ADR 11807, ADR 11812, `crates/viewer-host/src/printing/standing.rs`, `crates/pdf-model/src/view/writing/page_order.rs`, `crates/viewer-host/src/native_window/hearing.rs`, `crates/viewer-host/src/archiving/steps.rs`, `crates/viewer-host/src/native_window/smaller.rs`, `crates/viewer-host/src/blackout.rs`, `crates/viewer-host/src/blackout/taking_out.rs`, `crates/pdf-model/src/view/information.rs`, `crates/viewer-host/src/message_line/about.rs` and `crates/pdf-model/src/view.rs`. Redraw it when a save stops being an incremental update, when the appearance stops being
written as a new object beside the value, when the document scripts around a save move, or when a host's writing of
`Event::Appended` changes.

## What the walk leaves out

The walk follows one text field. It does not follow: check boxes and radio buttons, whose value is
an appearance-state name (§12.7.5.2.3; `crates/viewer-host/src/form.rs::toggling`); choice fields,
whose value is chosen from `/Opt` (§12.7.5.4); rich text, which regenerates the whole appearance
(Table 231 bit 26, ADR 1635); a file-select field, whose contents a host reads (ADR 1216); importing
and submitting form data (§12.7.8, §12.7.6.2; `crates/pdf-model/src/forms_data.rs`,
`crates/pdf-model/src/submission.rs`); a reset (§12.7.6.3); signature fields (§12.8); free text
annotations, which share stage 5's variable text (§12.5.6.6); and deriving a new file rather than
updating one (`crates/pdf-syntax/src/serialize.rs`). Each has a row in `doc/crate-map.md`, which is
the next document to open.

## Keeping this document true

Written for the round that changes the code, not for the one that reads this.

1. **The test is the floor.** `tools/conformance/tests/teaching.rs` reads this file and holds
   every `crates/…`, `raster/…`, `doc/…` and `tools/…` path to a file or directory that exists, every
   `path::name` pair to a file that contains `name`, every pair of a type and a member to a
   member the type states, every `ADR NNNN` to a record in `doc/adr/`, every `§` to a clause of the standard
   and every blockquote to the words of the clause cited before it, every diagram to its
   **Maintenance note**, every stamped stage to its files (item 2), and `doc/HANDOVER.md` and
   `doc/crate-map.md` to a pointer to this file. Run it with `cargo test -p conformance --test teaching`.
2. **The test cannot read a sentence.** A round that moves a function between modules, splits a
   file, changes which tier runs a script or which host draws a field reads the Maintenance notes
   above for the files it touched, redraws the diagram and rewrites the sentence beside it **in the
   present tense, as what is** (ADR 1023), not as what changed.

   **The stamp holds the re-read** (A2193, ADR 5966). Every stage of this walk is stamped in
   `doc/teaching/stamps.tsv`, and a change to any file a stage's Maintenance note names fails `cargo test -p conformance --test teaching` until that whole stage, not the
   sentences near the diff, is read again, corrected and stamped with
   `TEACHING_STAMP='how-a-form-field-is-filled.md#Stage n'`.
3. **A new stage or a new host shape is a new section** with a diagram and a Maintenance note, in
   the order the walk takes it.
4. **A claim that stops being true is deleted or corrected, not annotated.** The record of why is
   `doc/adr/` and `doc/history/`.
5. **A bug found while drawing a diagram is reported, not fixed in the same change**: the diagram
   says what the code does, and a bug is a gap between that and what the standard says.

## Run it

The walk's acts — a field typed into, a Tab that commits it, its scripts, the appearance and the
save — run through `viewer_core::Viewer` with no window in

```sh
cargo test -p viewer-core --test field_commit
```

over a form of its own in `crates/viewer-core/tests/field_commit.rs`: three priced text fields with
`AFNumber_Keystroke` and `AFNumber_Format` (stage 4's Tier 0) and a read-only total that Table 224's
`/CO` calculates. `a_tab_out_of_a_field_commits_it` sends stage 2's `Command::Focused`, sees a refused
value go back with its sentence, and reads the saved appearance streams of stage 5 and 6 as
`($12.50) Tj`; the other six follow a commit through an undo, an abandoned typing, a refusal at the
keystroke and at the commit, and the value a host and assistive technology are answered with. All
seven pass.
