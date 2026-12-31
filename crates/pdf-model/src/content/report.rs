//! What interpreting a page hands back: the display list, the readback, and the reports.
//!
//! The types here are the crate's public answer to "what did this page contain" — the
//! resolved [`Interpretation`] and every statement about what could not be drawn. They are
//! defined together because they are read together: a caller that takes the display list
//! without [`Unsupported`] is exactly the silent-drop failure the module doc of
//! [`super`] forbids.

use pdf_render::DisplayList;
use pdf_syntax::ObjectId;

/// A page refused because it entered more nested content streams than a host allowed it.
///
/// k forms each placing the next twice are 2^k placements, and where the forms leave nothing that
/// ADR 4075 admits deciding once, every placement is read — in a few kilobytes of file, time
/// exponential in k, and memory flat (ADR 6109). ADR 1809 leaves such a page to the person watching
/// its progress; a host with no person to stop it — a redaction, a render to files, a mounted file
/// system — states an allowance through [`crate::view::ViewState::set_form_entry_allowance`], and a
/// page past it is refused under this name rather than run for as long as its author chose (the
/// owner's `doc/questions/A2239`, ADR 6709). No document can set one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FormEntryRefusal {
    /// The entries the host allowed one page.
    pub allowance: u64,
    /// The entries the page had asked for when it was refused: the one past the allowance.
    pub entries: u64,
}

impl std::fmt::Display for FormEntryRefusal {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "the page entered {} nested content streams, past this host's allowance of {} per page \
             (forms, glyph descriptions, tiling cells, soft masks and appearances, each placement \
             counted), so it is refused",
            self.entries, self.allowance
        )
    }
}

/// Something the interpreter met but could not draw.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Unsupported {
    /// Text-showing operators were present.
    Text {
        /// How many show operations were skipped.
        operations: usize,
    },
    /// An image `XObject` was drawn.
    Image {
        /// The resource name, for diagnosis.
        name: String,
    },
    /// A shading or pattern was used as paint.
    Shading {
        /// The resource name.
        name: String,
    },
    /// A colour space named by a `CS` or `cs` operator was not read as the file stated it.
    ///
    /// `refusal` is the colour layer's reason where it gave one: what it refused — an `ICCBased`
    /// profile or a tint transform — the bound of this reader's that refused it, whose cut is on
    /// the document's channel, or none where the file states what this reader does not read, and
    /// what stood in, §8.6.5.5's Table 65 `/Alternate` or `/N`'s device space. A space refused
    /// whole is drawn as `DeviceGray`. One entry per resource and reason (review 2495's L08, ADR
    /// 5958).
    ColourSpace {
        /// The resource name.
        name: String,
        /// The colour layer's reason, where it gave one.
        refusal: Option<crate::refusal::Refusal>,
    },
    /// A shading pattern stated §8.7.4.3 Table 77's `/Background` and it was not painted.
    ///
    /// The shading itself is drawn; what is missing is the fill *around* it. Table 77 makes
    /// that a `shall` — "this colour shall be used, before any painting operation involving
    /// the shading, to fill those portions of the area to be painted that lie outside the
    /// bounds of the shading object" — and confines it to a shading used as a pattern, "not
    /// when painted directly with the `sh` operator", which is why this is raised where a
    /// pattern is resolved and never on `sh`.
    ShadingBackground {
        /// The pattern resource name, and how many components the entry states.
        detail: String,
    },
    /// A mesh shading's stream is not the whole number of triangles, rows or patches its clause
    /// asks for, so the mesh is drawn as far as the last whole one before the fault and no
    /// further.
    ///
    /// ISO 32000-2 §8.7.4.5.5: "The stream shall provide vertex data for a whole number of
    /// triangles with appropriate edge flags; otherwise, an error occurs." What precedes the
    /// fault is the producer's own geometry, placed where it put it; what follows cannot be
    /// placed, since a misread flag or a missing value leaves every later vertex without its
    /// triangle. Drawing the prefix is what a damaged content stream gets for the same reason,
    /// and saying so is what keeps a mesh that lost its second half from reading as a finished
    /// picture. A fault before the first whole triangle leaves no mesh at all, which is
    /// [`Self::Shading`].
    MalformedMesh {
        /// The shading's resource name, or which pattern's shading.
        name: String,
        /// What the reading met, and where.
        fault: crate::mesh::MeshFault,
    },
    /// An operator this interpreter does not implement.
    Operator {
        /// The operator, as written.
        operator: String,
    },
    /// A font could not be loaded, so its text was not drawn.
    Font {
        /// Why, from `pdf-font`.
        detail: String,
    },
    /// A page's content stream could not be decoded, so its drawing is missing.
    ///
    /// The page still renders — just without whatever that stream described. Without this
    /// report a page compressed with a filter we do not implement is indistinguishable from
    /// a page the producer meant to leave sparse.
    Content {
        /// What went wrong with which part of `/Contents`.
        issue: crate::page::ContentIssue,
    },
    /// An annotation carried something that could not be drawn.
    ///
    /// Almost always an annotation with no appearance stream, which would have to be
    /// synthesised from its type-specific entries — see `crate::annotation`.
    Annotation {
        /// The annotation's object number, where the page's `/Annots` names it by reference or a
        /// person added it; `None` for a direct dictionary, which has none (ADR 4337: a printed
        /// loss names the page and the object).
        object: Option<ObjectId>,
        /// The subtype and what was wrong with it.
        detail: String,
    },
    /// A widget's stored appearance showed none of its field's `/V`, and was constructed from
    /// `/V` as Table 224's `NeedAppearances` would have had it (`crate::appearance::repairs`); or a
    /// button states no `/AS`, and the field's `/V` selected its appearance (ADR 9798).
    ///
    /// The page is drawn with the value; this says that what drew it is not what the widget's own
    /// entries select, because a repair of a malformed file is never silent (ADR 4338 point 3).
    AppearanceRepaired {
        /// The widget annotation's object, or `None` for a direct dictionary.
        object: Option<ObjectId>,
        /// The subtype and what was repaired.
        detail: String,
    },
    /// §14.11.2.2's guidelines, asked for by a person, drawn otherwise than the page states.
    ///
    /// Raised only while the guidelines are shown, which no document turns on: a value in
    /// `/BoxColorInfo` that Table 397 does not admit and was drawn at its default, or a page
    /// whose compositing route is not the one a `DeviceRGB` guideline can be drawn over. ADR 2440.
    Guidelines {
        /// What was drawn otherwise, and why.
        detail: String,
    },
    /// A bound was reached and interpretation stopped early.
    LimitReached {
        /// Which bound.
        limit: &'static str,
    },
    /// The page entered more nested content streams than the host's allowance, and every stream
    /// it asked for after that was refused; see [`FormEntryRefusal`].
    FormEntryAllowance(FormEntryRefusal),
    /// A content stream was not run inside itself: it was begun as it had been before, or it came
    /// back in a new state until the nesting bound or the page's count of rounds was reached, so no
    /// value of either would have finished it (ADR 10506).
    ///
    /// §9.6.4, as Errata Collection 3 inserts it, says of the Type 3 case that "\[t]he result in
    /// all such cases is implementation-dependent", and §C.2's Table C.1 says as much of nested
    /// `XObject`s; this is that result, said by name: which stream
    /// the chain came back to (ADR 1411).
    NestingCycle {
        /// The stream the chain re-entered, as the interpreter names it.
        stream: String,
    },
    /// The display list reached the bytes one interpretation may build, and the run stopped.
    ///
    /// The memory half of principle 3's budgets: a count of operators does not bound what one
    /// operator allocates, and a tiling's replication of a cell that holds a Type 3 glyph showing
    /// another is a few kilobytes of file and gibibytes of list (ADR 1507). Both numbers are
    /// carried so the sentence a host words can say how far past the bound the page reached.
    ListBytes {
        /// The bytes charged when the run stopped — the list's and the presses the page named
        /// (ADR 2532) — with the tiling copy it was refused where that is what stopped it, so it
        /// is past `bound` either way.
        charged: usize,
        /// The bound, `MAX_LIST_BYTES`.
        bound: usize,
    },
    /// What the page kept alive at once — its list, its rasters, its fonts, its colour tables and
    /// its saved states — passed the resident account's total, and the run stopped (ADR 4485).
    ///
    /// The worker that interprets a page has one ceiling, so the page's residents are asked against
    /// one account taken from it (the project owner's `doc/questions/A1745`). Every line is
    /// carried, so the sentence a host words can say which of them filled it.
    ResidentBytes {
        /// Each line's charge when the run stopped, the refused charge included.
        lines: super::resident::ResidentLines,
        /// The account's total, `RESIDENT_BYTES`.
        total: u64,
    },
    /// A text object whose glyphs should have knocked one another out (§9.3.8).
    ///
    /// `Tk`'s initial value is true, which makes a text object a non-isolated knockout
    /// transparency group, so a later glyph overwrites an earlier one where they overlap.
    /// This renderer composites each glyph against what is already there — the `Tk` false
    /// model — which differs only where two glyphs of one object overlap under a constant
    /// alpha below one or a blend mode other than Normal. Reported for exactly those
    /// objects; see `Interpreter::end_text_object`.
    TextKnockout {
        /// How many glyphs the object marked the page with under such a paint.
        glyphs: usize,
    },
    /// One object painted in more than one part, which §11.6.2 says is one element.
    ///
    /// > Portions of an object shall not be composited with one another, even if they are
    /// > described in a way that would seem to cause overlaps (such as a self-intersecting
    /// > path, combined fill and stroke of a path, or a shading pattern containing an overlap
    /// > or fold-over).
    ///
    /// `B` and its three relatives fill *and* stroke one path, and a centred stroke always
    /// covers the edge of what the fill painted. This renderer emits two commands, so under a
    /// paint that composites the overlap is painted twice where the clause asks for once.
    /// Reported for exactly those paths; see `Interpreter::end_path`. §9.3.8's text knockout
    /// is the same sentence's exception for a text object, reported separately because its
    /// condition is different.
    CompositedInParts {
        /// What painted the object in parts.
        detail: &'static str,
    },
    /// A construction §11.7.4 asks for while overprinting is enabled that this tree does not
    /// build.
    ///
    /// The special overprinting blend mode itself **is** built, in the one case Table 146 gives
    /// a value other than the source colour: a page or isolated group compositing in four
    /// components, an overprint mode of 1, and a `DeviceCMYK` colour the content stream stated
    /// directly with a component at zero (`Interpreter::overprint_blend`, ADR 1157). What
    /// reaches this are the two constructions built around that mode rather than the mode
    /// itself — §11.7.4.3's implicit non-isolated, non-knockout group for an object painted
    /// under a blend mode other than Normal, and §11.7.4.4's first bullet for a combined fill
    /// and stroke whose own alpha or mode is not the identity. In both the marks are painted,
    /// in the right place and under the document's own mode; what is short is the *grouping*,
    /// which decides whether one part's kept components see the other part or the backdrop.
    Overprint {
        /// Which construction, and what was painted instead.
        detail: String,
    },
    /// A graphics state's `/SMask` that could not be evaluated (§11.6.5.1).
    ///
    /// A soft mask *is* implemented — a transparency group evaluated for its alpha (§11.5.2)
    /// or its luminosity (§11.5.3) — so what reaches this is a dictionary the clause does
    /// not describe: no `/G`, a subtype that is neither of the two Table 142 names, or a
    /// `/TR` that is not a readable function. The object is then painted *unmasked*, which
    /// is more ink than the document asked for and never less, and saying so is what keeps
    /// that from passing as a page we drew.
    SoftMask {
        /// What was wrong, and with which resource.
        detail: String,
    },
    /// A transparency group asking for something §11.4 defines and this does not do.
    ///
    /// A `/Group` is composited onto the backdrop Table 145's `/I` names — §11.4.5's
    /// transparency for an isolated one, the page for a non-isolated one — and the result
    /// painted once, under the constant alpha and blend mode in force at `Do`. `/K` reaches
    /// the display list too, for the elements whose shape a backend can draw or state. What
    /// is reported is the residue of each, plus a group blending colour space that is not
    /// the device's, and each only where it can change a pixel. See
    /// `Interpreter::note_group_departures` for each condition and the clause it is from.
    TransparencyGroup {
        /// What the group asked for.
        detail: String,
    },
    /// A name a content stream used that §7.8.3's current resource dictionary does not define.
    ///
    /// > A content stream's named resources shall be defined by a resource dictionary, which
    /// > shall enumerate the named resources needed by the operators in the content stream and
    /// > the names by which they can be referred to.
    ///
    /// So this is a **malformed file** rather than an unimplemented clause, and it is here for
    /// the reason trap 5 gives: the page draws less than the producer asked for, and nothing
    /// about the result says which. It is reported by *category* rather than by what the
    /// resource would have been, because a name the file never defines has no subtype, no
    /// dictionary and no size — all that can be said is which of Table 34's subdictionaries was
    /// asked and what it answered.
    ///
    /// A resource whose *definition* is unusable is a different report and stays where it is:
    /// `Font` names a font program that would not parse, `Image` an image whose samples are
    /// malformed, `Shading` a shading that could not be built. This is the case one step
    /// earlier, where there is nothing to try.
    MissingResource {
        /// Table 34's resource category the name was looked up in.
        ///
        /// `XObject`, `Pattern`, `ExtGState` or `Shading` — the four of Table 34's eight a
        /// painting or state operator selects by name alone (ADR 2759). The other four already
        /// say it in their own words: `Font` reports "no /Font resource named /F1",
        /// `ColorSpace` reports the space by name, `ProcSet` is deprecated in
        /// PDF 2.0 and names nothing that can be drawn, and a `Properties` list that is missing
        /// costs no mark at all — ISO 32000-2 §8.11.3.2 makes a section optional content "only if
        /// the tag is OC and the dictionary operand is a valid optional content group", so a name
        /// nobody defined leaves ordinary content, and the section's own operators still draw.
        ///
        /// What it does leave behind is silent and is not a mark: §14.9's `/ActualText`, `/Alt`,
        /// `/E` and `/Lang`, §14.7.5.2's `/MCID`, Table 363's artifact entries and §14.13.5's
        /// associated files all arrive through `Interpreter::property_list`, and a `BDC` naming
        /// a list the resource dictionary does not define loses every one of them. §14.6.2's
        /// ledger row carries that as half of what it owes; this comment named only the two
        /// accessibility entries and the group for as long as the readers for the rest existed,
        /// which is what a list of what is read does when nobody maintains it.
        category: &'static str,
        /// The name, as the content stream wrote it, and what the lookup found instead.
        detail: String,
    },
    /// One of §7.8.2's *other* content streams, drawn as far as its damage.
    ///
    /// §7.8.2 defines what a content stream is, and the definition is the whole argument:
    ///
    /// > A content stream is a PDF stream object whose data consists of a sequence of
    /// > instructions describing the graphical elements to be painted on a page.
    ///
    /// and then names the objects that are one without being a page's `/Contents`:
    ///
    /// > Content streams shall also be used to package sequences of instructions as
    /// > self-contained graphical elements, such as forms (see 8.10, "Form XObjects"), patterns
    /// > (8.7, "Patterns"), certain fonts (9.6.4, "Type 3 fonts"), and annotation appearances
    /// > (12.5.5, "Appearance streams").
    ///
    /// So ADR 0343's reading of a damaged `/Contents` transfers to all five word for word: a
    /// prefix of a sequence of instructions is a shorter sequence of the same kind, made of
    /// bytes the producer's own encoder emitted, and the marks it does not make are simply
    /// absent rather than standing in place of the producer's. That is the opposite of a
    /// damaged *font program*, whose prefix is a table directory pointing at bytes that are not
    /// there — trap 5's substitutive test, which these five pass and that one fails.
    ///
    /// **The tenth place this program reports while drawing**, and trap 5's test is met in both
    /// directions: draw nothing and a form, a pattern cell, a glyph or an annotation vanishes
    /// whole where the file carries most of it; say nothing and the page is
    /// indistinguishable from one whose producer drew less. [`crate::page::ContentIssue::Damaged`]
    /// is the same sentence for the stream Table 31 names — a separate variant because that one
    /// is indexed by its position in `/Contents` and these are reached by resource name.
    /// ADR 0359.
    DamagedContentStream {
        /// Which stream, why it stopped, and how much of it is on the page.
        stream: DamagedStream,
    },
    /// Optional content whose visibility could not be decided, so it was drawn.
    ///
    /// ISO 32000-2 §8.11. Only a visibility expression nested past the interpreter's bound
    /// reaches this: everything else the clause defines has an answer. Drawing is the
    /// deliberate choice of the two ways to be wrong — content that should be hidden is
    /// visible on the page, where content that should be visible would be missing without a
    /// trace — and saying so is what keeps it from being the second kind of failure.
    OptionalContent {
        /// What could not be decided.
        detail: String,
    },
    /// The page's ancestry states no usable `/MediaBox`, so its geometry is this program's.
    ///
    /// ISO 32000-2 §7.7.3.3 Table 31 makes the entry "( Required; inheritable )" and §7.7.3.4
    /// says where a required inheritable entry may be written instead:
    ///
    /// > If such an attribute is omitted from a page object, its value shall be inherited from
    /// > an ancestor node in the page tree. If the attribute is a required one, a value shall be
    /// > supplied in an ancestor node.
    ///
    /// So this is a **malformed file**, like [`Self::MissingResource`], and the standard states
    /// no recovery. [`crate::Page::DEFAULT_MEDIA_BOX`] is substituted, which is a choice this
    /// project made rather than a reading it took.
    ///
    /// **The eleventh place this program reports while drawing** (trap 5), and it meets that
    /// test in both directions. Refusing the page would throw away marks nothing else in the
    /// file can supply — the crawl's one witness is a 22-page worksheet that draws perfectly
    /// well — while saying nothing makes a page whose size, and therefore whose every mark's
    /// place on the raster, is a guess indistinguishable from one the producer stated. It is
    /// **not** the additive-or-substitutive question ADR 0106 asks, because what is substituted
    /// is not a mark but the frame every mark is measured in: the same content stream drawn
    /// against a guessed box lands somewhere else, and `1407606.pdf` is 50 points down and
    /// 16 short of its width for exactly this reason.
    ///
    /// One page of the 974, one of `pdfbox`'s 64, three of `format-corpus`' 167 — two of them
    /// built to carry this defect and nothing else — and **one document of the 65 703 crawled
    /// pages that open**. `examples/media_box_census` prints today's. ADR 0389.
    MediaBox {
        /// Which of [`crate::page::MediaBoxSubstitution`]'s three it was, and what stood in.
        detail: String,
    },
    /// The page's own dictionary is only the part of it the file states readably (§7.3.7).
    ///
    /// The fifth report whose subject is the file, and the second about the page as a whole.
    /// §7.3.7 makes a dictionary "a sequence of key-value pairs enclosed in double angle
    /// brackets" and adds:
    ///
    /// > The entries in a dictionary represent an associative table and as such shall be
    /// > unordered even though an arbitrary order may be imposed upon them when written in a
    /// > file. That ordering shall be ignored.
    ///
    /// So the entries this page was built from are a *subset* of the ones its producer wrote —
    /// every member of it the producer's own, selected by the order the clause says to ignore,
    /// and with no way to know what the rest were. Table 31 then hands each absent entry a
    /// default: no `/Contents` is a page with no marks, no `/Rotate` is upright, no `/Group` is
    /// a page composited without one. Every one of those is this reader's value standing where
    /// the producer's is missing, which is exactly what a report is owed for
    /// (`doc/traps/parsers-and-streams.md` trap 5).
    ///
    /// Raised only for a page `crate::Pages`' recovery scan built from such a prefix, which
    /// runs only where the page tree yields no page at all — so this never appears beside a
    /// page that would have been drawn anyway. ADR 0784.
    PageDictionary {
        /// How much was read, where it stopped and what stopped it.
        detail: String,
    },
    /// Marks stated under a matrix with no inverse (§8.3.4), which paint nothing.
    ///
    /// §8.3.4's third NOTE is the whole of what the standard says about one:
    ///
    /// > Not all transformations are invertible, however. For example, if a matrix contains a,
    /// > b, c, and d elements that are all zero, all user coordinates map to the same device
    /// > coordinates and there is no unique inverse transformation. Such noninvertible
    /// > transformations are not very useful and generally arise from unintended operations,
    /// > such as scaling by 0. Use of a noninvertible matrix when painting graphics objects can
    /// > result in unpredictable behaviour.
    ///
    /// It says the *mark* is undefined and says nothing at all about the page it is on. A page
    /// transform is invertible, so a command under such a matrix has its whole path carried
    /// onto a line or a point: it covers no area at any scale on any device, and all three
    /// backends refuse it by the one rule `pdf_render::paint_space` states.
    ///
    /// **The twelfth place this program reports while drawing** (trap 5), and it is here rather
    /// than in a rasteriser because the condition is a property of the file: it is decidable
    /// from the display list, before any target exists, and every other per-mark refusal in this
    /// tree is named on this enum. Until ADR 0482 each backend answered it fatally and
    /// differently — `render-cpu` and `render-gpu` with an `UnsupportedPaint` raised while
    /// inverting the transform to place a paint, `render-raster` with an `InvalidStroke` raised
    /// on a width multiplied by a stretch of zero — and any of the three cost the reader the
    /// **whole page**. 293 commands of `4605705.pdf`'s went that way for one `cm` in a damaged
    /// stream.
    ///
    /// What it counts is what is still refused. A solid fill or stroke its matrix carries onto a
    /// line is §10.7.4's line and is drawn — `pdf_render::DisplayList::restate_collapsed_marks`
    /// restates it as the fill of its image before this count, ADRs 1348 and 1360, and one carried
    /// onto a point as the pixel under it, ADR 2330 — so the count is a paint no space positions.
    NoninvertibleMatrix {
        /// How many marking commands the page states under one.
        commands: usize,
    },
    /// Path segments the stream issued with no current point, which state no geometry (§8.5.2.1).
    ///
    /// ISO 32000-2 §8.5.2.1 defines the current point and then makes this an error outright:
    ///
    /// > The trailing endpoint of the segment most recently added to the current path is referred
    /// > to as the current point. If the current path is empty, the current point shall be
    /// > undefined. Most operators that add a segment to the current path start at the current
    /// > point; if the current point is undefined, an error shall be generated.
    ///
    /// The clause states the error and no recovery, and it names no substitute first point — the
    /// paragraph above it says "the first one invoked shall be m or re to begin a new subpath",
    /// so `l`, `c`, `v` and `y` cannot begin one. What this program does is therefore a
    /// **documented choice** and not a reading: the operator adds nothing, and since the current
    /// point is "\[t]he trailing endpoint of the segment most recently added", it stays undefined
    /// and the segments after it are refused for the same reason, until an `m` or an `re`. So a
    /// run of segments after the error vanishes whole rather than hanging off a point the file
    /// never stated. See `Interpreter::extend_subpath` for the other two candidates
    /// and why the clause rejects them.
    ///
    /// **The thirteenth place this program reports while drawing** (trap 5), and it is the *error*
    /// the clause asks for: §7.8.2's neighbouring "an error shall occur", for an operator a reader
    /// does not recognise, is raised on this same enum as [`Self::Operator`]. The page keeps every
    /// mark the file did state, and what it loses is named rather than drawn from the corner of
    /// user space, which is where `tiny_skia::PathBuilder` used to begin it.
    ///
    /// **Table 58's `h` is deliberately not counted here, and that asymmetry is the finding.** One
    /// sentence, two costs: `h` on an empty path has no "starting point of the subpath" to close
    /// to either, so it adds no segment on that invocation and
    /// `crate::content::path::close_subpath` already pushes nothing — the page is complete, and
    /// saying otherwise would take it out of the oracle's judgement for a mark nobody lost
    /// (trap 11). ADR 0563.
    UndefinedCurrentPoint {
        /// How many `l`, `c`, `v` and `y` operators the page's content streams issued with none.
        segments: usize,
    },
    /// An operator given fewer operands than its table states, ISO 32000-2 §7.8.2.
    ///
    /// > In PDF, all of the operands needed by an operator shall immediately precede that
    /// > operator.
    ///
    /// The operator is dispatched with what is there and each arm declines what it cannot read,
    /// which is what this interpreter always did; what changed is that the page says so. Before
    /// it did, `issue2391-1.pdf`'s `undefined 10 Tf` reported the unrecognised keyword and was
    /// silent about the `Tf` behind it — the one of the two `poppler` blanks the whole page on —
    /// and a `cm` short of a number would have left every later mark where the previous matrix
    /// put it and said nothing, which is the plausible-looking silence trap 5 is about. What the
    /// operator *does* with a short list stays each arm's: `Tf` given only a name still sets the
    /// font, because the size it keeps is the one in force and the name is the one stated.
    OperandShortfall {
        /// The operator, as written.
        operator: String,
        /// How many operands preceded it.
        given: usize,
        /// How many its table states.
        takes: usize,
    },
    /// A colour operator given a number of operands the current colour space does not take, which
    /// left the colour in force.
    ///
    /// ISO 32000-2 §8.6.8, Table 73, of `SC`:
    ///
    /// > The number of operands required and their interpretation depends on the current stroking
    /// > colour space
    ///
    /// and `sc`, `SCN` and `scn` say the same of theirs. Where the count matches a device family
    /// the interpreter reads the operands in that family (`Interpreter::set_colour`); this is the
    /// count that matches none, so no colour can be read from it. The operands are the stream's
    /// own and the space is the one its `CS` or `cs` selected, so the fault is the file's, the
    /// same class as [`Self::OperandShortfall`] — a colour space this reader could not build is
    /// reported where it was selected, not here. ADR 2759.
    ColourOperands {
        /// Whether the operator was `SC` or `SCN` rather than `sc` or `scn`.
        stroking: bool,
        /// How many numeric operands preceded it.
        given: usize,
        /// How many the current colour space takes.
        takes: usize,
    },
    /// A colour operator in a `Pattern` space given numbers and no pattern name, which left the
    /// colour in force.
    ///
    /// ISO 32000-2 §8.6.8, of `SCN` and `scn`: "If the current colour space is a Pattern space,
    /// name shall be the name of an entry in the Pattern subdictionary of the current resource
    /// dictionary". §8.7.1 says such a space uses "pattern objects as the equivalent of colour
    /// values instead of the numeric component values used with other spaces", so the numbers
    /// alone name no colour in it — and not the underlying space's either, whose components are
    /// the colour an uncoloured pattern is poured through only beside the name. The fault is the
    /// stream's, the same class as [`Self::ColourOperands`]. ADR 3450.
    PatternOperands {
        /// Whether the operator was `SCN` rather than `scn`.
        stroking: bool,
        /// How many numeric operands preceded it.
        given: usize,
    },
    /// An inline image the content stream does not write in ISO 32000-2 §8.9.7's shape, so
    /// nothing was drawn for it.
    ///
    /// > BI and ID shall bracket a series of key-value pairs specifying the characteristics of the
    /// > image, such as its dimensions and colour space; the image data shall follow between the
    /// > ID and EI operators.
    ///
    /// Raised where a token between `BI` and `ID` is not a key, a value does not parse as an
    /// object, the stream ends before `ID` or `EI`, or the pairs state no `/W` or `/H`, which
    /// Table 91 marks required: a fault of the content stream's own syntax, like the sentences
    /// [`StreamSyntaxFault`] names. An image whose pairs read and whose data this reader cannot
    /// decode, or whose end it cannot find, is [`Self::Image`]. ADR 2759.
    MalformedInlineImage {
        /// What was met instead of the bracketed pairs.
        detail: String,
    },
    /// ISO 32000-2 §8.10.4's reference `XObject` drew something other than the page it names.
    ///
    /// **Never raised for a reader that was given no target documents**, which is every reader
    /// until a host supplies some: §8.10.4.1 states drawing the proxy as the answer for content
    /// that "is unavailable", so a processor in that position has no gap to name and a report
    /// there would take every page holding a proxy out of the oracle's comparison for a
    /// requirement the standard says is met (trap 11).
    ///
    /// What it *is* raised for is a reference a supply could not honour and the reader can only
    /// learn about here: a `/Ref` with no `/ID` for §14.4's match to run on, an `/ID` no supplied
    /// file carries, a `/Page` the named file does not have — and the one case where the page
    /// **is** drawn, Table 95's own warning that the file "has changed since the reference was
    /// created".
    ReferenceXObject {
        /// Which reference, which file, and which of those four this is.
        detail: String,
    },
    /// Spot colourants a mark painted under §10.8.3's simulation that the simulated device has no
    /// plane for, which were drawn in their alternate colour space instead.
    ///
    /// Raised only where a reader asked for the simulation and the page names more spot
    /// colourants than `crate::colourants::MAX_SPOT_PLANES` carry, and only for a colourant a
    /// painting operator actually painted (trap 11): its mark reverted to its alternate, which
    /// §11.7.3's second bullet allows — "The spot colour shall be converted to its alternate colour
    /// space" — and which is a different press from the one the rest of the page was printed on.
    /// ADRs 1311, 1317.
    SpotColourantsWithoutAPlane {
        /// The colourants, by name, as the file wrote them.
        colourants: String,
    },
    /// §10.8.3's separation of a page naming a spot colourant, given up under a reader's request
    /// for the simulation: the page is drawn with each painting operation simulated on its own
    /// (ADR 1229) rather than as the press would print it.
    ///
    /// Raised only where a reader asked for the simulation and the page names a spot colourant,
    /// and never for a page the separation is made for — so it counts the pages the simulation
    /// is not the press on, each with the plane or the colourant that stopped it (trap 5,
    /// ADR 1329).
    SeparationGivenUp {
        /// Which plane could not be made, or which colourant has no curve, and why.
        reason: String,
    },
    /// A graphics state parameter dictionary's `/BG`, `/BG2`, `/UCR` or `/UCR2` that is not a
    /// function, so the pair already in force stayed.
    ///
    /// A **malformed file**, like [`Self::MissingResource`]: Table 57 gives `/BG` and `/UCR` the
    /// type "function", the `2` variants that or the name `Default`, and §10.4.2.4 makes both
    /// functions "defined as PDF function dictionaries (see 7.10, "Functions")". An entry that is
    /// none of those sets nothing, and a `DeviceRGB` paint into a `DeviceCMYK` group is then
    /// separated with functions the file did not state there (§11.7.5.3) — which nothing on the
    /// page shows, so it is said (trap 5).
    UnreadableBlackGeneration {
        /// Which graphics state, which entry, and what it held instead of a function.
        detail: String,
    },
    /// A graphics state's `/BM` names a blend mode neither Table 134 nor Table 135 lists.
    ///
    /// ISO 32000-2 §11.6.3 makes the value "either a name object, designating one of the
    /// standard blend modes" of those two tables, or an array of such names; only the array
    /// form has a fallback, `Normal` where none of its names is recognised. A single unknown
    /// name is a value the clause does not admit: it is drawn as `Normal`, which may differ
    /// from what its producer meant, and so it is said (ADR 3392).
    UnknownBlendMode {
        /// Which graphics state, and the name it stated.
        detail: String,
    },
    /// A type 4 function the page evaluated met one of ISO 32000-2 §7.10.5.3's errors for some of
    /// the inputs it was given, so a colour drawn from it is the evaluator's stand-in rather than
    /// the program's answer.
    ///
    /// > It shall be an error for the number of remaining operands to differ from the number of
    /// > output variables specified by Range or for any of them to be objects other than numbers.
    ///
    /// > … it shall be an error to overflow the stack.
    ///
    /// A program that meets one of these on every run is refused when it is parsed and reported by
    /// whichever resource it belonged to; this is the program whose error depends on its inputs,
    /// asked of every type 4 function the page parsed — tint transforms, transfer, black-generation
    /// and undercolour-removal functions, every shading's — once the page has been drawn. Raised
    /// only on a recorded fault, which only the clause's three errors set (trap 11), and once per
    /// error rather than once per function or per evaluation. ADRs 2833, 2848.
    FunctionEvaluation {
        /// Which of the three errors.
        fault: crate::function::EvaluationFault,
    },
}

/// The sentence an [`Unsupported::Operator`] carries for a text object its stream ended inside.
pub(super) const TEXT_OBJECT_LEFT_OPEN: &str = "BT without ET";

/// What precedes the name in the sentence an [`Unsupported::Operator`] carries for a content stream
/// that does not decode at all.
pub(super) const UNDECODABLE: &str = "undecodable ";

/// What precedes the resource name in the sentence an [`Unsupported::Operator`] carries for a `Do` on
/// an external object of a subtype this reader does not draw.
pub(super) const DO_ON: &str = "Do on /";

/// The sentence an [`Unsupported::Operator`] carries for a stream that ended inside marked content
/// that hides.
pub(super) const HIDING_LEFT_OPEN: &str = "BDC without EMC";

/// Whether `operator`, what an [`Unsupported::Operator`] carries, says that content the file names or
/// states is not in the drawing, rather than that a keyword or an operand asks for nothing.
///
/// Beside the sentences it reads, so that one changed here is changed for its reader too.
#[must_use]
pub fn leaves_content_out(operator: &str) -> bool {
    operator.starts_with(UNDECODABLE) || operator.starts_with(DO_ON) || operator == HIDING_LEFT_OPEN
}

/// The sentence an [`Unsupported::Operator`] carries for a `Do` whose operand is not a name.
pub(super) const DO_WITHOUT_A_NAME: &str = "Do with no name operand";

/// What follows `d` or `/D` in the sentence an [`Unsupported::Operator`] carries for a dash
/// pattern whose array or phase holds something that is not a number.
pub(super) const DASH_NOT_NUMBERS: &str =
    " with a dash array or phase that is not a number, which §8.4.3.6 states as numbers";

/// What follows `W` or `W*` in the sentence an [`Unsupported::Operator`] carries for a clip the
/// stream ended before painting.
pub(super) const CLIP_LEFT_PENDING: &str = " without a path-painting operator after it";

/// What follows `ID` or `EI` in the sentence an [`Unsupported::Operator`] carries for one met
/// outside an inline image.
pub(super) const OUTSIDE_AN_INLINE_IMAGE: &str =
    " outside an inline image, which §8.9.7 admits it only inside";

/// The sentence an [`Unsupported::Operator`] carries for a `BT` met inside an open text object.
pub(super) const TEXT_OBJECT_NESTED: &str = "BT inside a text object, which Table 105 ends first";

/// What follows a text-positioning or text-showing operator, or `ET`, in the sentence an
/// [`Unsupported::Operator`] carries for one met outside a text object.
pub(super) const OUTSIDE_A_TEXT_OBJECT: &str =
    " outside a text object, which §9.4.1 admits it only inside";

/// What follows `d` or `TJ` in the sentence an [`Unsupported::Operator`] carries for operands
/// standing outside the one array the operator takes.
pub(super) const OUTSIDE_ITS_ARRAY: &str =
    " with operands outside its array, which §7.8.2 does not let an operator leave over";

/// What follows `TJ` in the sentence an [`Unsupported::Operator`] carries for an element of its
/// array that is neither a string nor a number.
pub(super) const ELEMENT_NEITHER_STRING_NOR_NUMBER: &str =
    " with an element that is neither a string nor a number, which Table 107 requires";

/// What follows a text state operator in the sentence an [`Unsupported::Operator`] carries for an
/// operand of a type Table 103 does not give it.
pub(super) const TEXT_STATE_OPERAND_TYPE: &str =
    " with an operand of a type Table 103 does not give it";

/// What follows `Td`, `TD` or `Tm` in the sentence an [`Unsupported::Operator`] carries for an
/// operand that is not one of the numbers Table 106 gives it.
pub(super) const POSITIONING_OPERAND_NOT_A_NUMBER: &str =
    " with an operand that is not a number, which Table 106 requires";

/// What follows `"` in the sentence an [`Unsupported::Operator`] carries for an `aw` or `ac` that
/// is not the number Table 107 gives it.
pub(super) const SPACING_OPERAND_NOT_A_NUMBER: &str =
    " with a spacing operand that is not a number, which Table 107 requires";

/// What follows `Tj`, `'` or `"` in the sentence an [`Unsupported::Operator`] carries for a
/// `string` operand that is not the string Table 107 gives it.
pub(super) const SHOWN_OPERAND_NOT_A_STRING: &str =
    " with a string operand that is not a string, which Table 107 requires";

/// What follows the keyword in the sentence an [`Unsupported::Operator`] carries for a keyword
/// inside an array.
pub(super) const INSIDE_AN_ARRAY: &str = " inside an array, which §7.3.6 admits only objects into";

/// A fault of a content stream's own syntax that an [`Unsupported::Operator`] report states in
/// place of an operator's spelling.
///
/// Each is a sentence about a keyword, which is why it shares the variant with an operator this
/// interpreter does not run; ISO 32000-2 §7.2.3 makes white space separate syntactic constructs,
/// so a keyword holds none and no such sentence can be the spelling of an operator a stream wrote.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StreamSyntaxFault {
    /// The stream ended inside a text object: a `BT` that no `ET` followed (ISO 32000-2 §9.4.1,
    /// Table 105).
    TextObjectLeftOpen,
    /// A keyword between two elements of an array, which ISO 32000-2 §7.3.6 admits only objects
    /// into; the interpreter steps over it and keeps the array.
    KeywordInsideAnArray,
    /// A stream that ended after `W` or `W*` and before the path-painting operator ISO 32000-2
    /// §8.5.4 has the clip "modify the effect of": the clip is never made (ADR 2759).
    ClipLeftPending,
    /// `ID` or `EI` with no `BI` open: ISO 32000-2 §8.9.7 has "an ID operator shall only appear
    /// between a BI and its balancing EI", and the keyword draws nothing (ADR 2759).
    ImageOperatorOutsideAnImage,
    /// A `Do` with no name before it: ISO 32000-2 §8.8's Table 86 gives `Do` one operand, `name`,
    /// so there is no `XObject` it can be said to name and nothing is drawn (ADR 2759).
    DoWithoutAName,
    /// A dash pattern, set by `d` or by an `ExtGState`'s `/D`, whose array or phase holds
    /// something that is not a number: ISO 32000-2 §8.4.3.6 states both as numbers, so the
    /// pattern in force is kept (ADR 3335).
    DashNotNumbers,
    /// A `BT` inside an open text object: ISO 32000-2 Table 105 has "a second BT shall not appear
    /// before an ET", and the open object is ended as `ET` would end it before the new one begins
    /// (ADR 3353).
    TextObjectNested,
    /// A text-positioning or text-showing operator, or an `ET`, with no text object open: §9.4.2
    /// and §9.4.3 have each family "only appear within text objects". The operator acts on the
    /// identity matrices `BT` would set, since `ET` discarded the last object's (ADR 3353).
    TextOperatorOutsideATextObject,
    /// A `d` or `TJ` with operands outside the one array it takes, which ISO 32000-2 §7.8.2 does
    /// not let an operator leave over; only the array is read (ADR 3354).
    OperandOutsideItsArray,
    /// A `TJ` array element that is neither a string nor a number, which ISO 32000-2 Table 107
    /// requires each to be; the element is not shown (ADR 3354).
    TextArrayElementOfTheWrongType,
    /// A text state operator's operand of a type ISO 32000-2 Table 103 does not give it; the
    /// parameter is kept, except `Tf`'s, which are left unset (ADR 3355).
    TextStateOperandOfTheWrongType,
    /// A `Td`, `TD` or `Tm` operand, or a `"`'s `aw` or `ac`, that is not the number ISO 32000-2
    /// Table 106 or Table 107 states. What the operator's stated equivalent can still do is done:
    /// `TD` sets the leading from a numeric `ty`, `"` sets whichever spacing is a number and shows
    /// its string; the position does not move (ADR 3379).
    TextOperandNotANumber,
    /// A `Tj`, `'` or `"` whose `string` operand is not the string ISO 32000-2 Table 107 states:
    /// nothing is shown, and what the operator's stated equivalent does before the showing — `'`'s
    /// and `"`'s move to the next line, `"`'s spacings — is still done (ADR 3419).
    TextOperandNotAString,
}

impl Unsupported {
    /// Whether this is an [`Unsupported::Image`] report whose cause is the image stream's own
    /// bytes rather than this reader: a filter this reader runs found them not in its format
    /// ([`crate::image::NOT_WHAT_ITS_FILTER_ADMITS`]), or they stop short of the grid ISO 32000-2
    /// §7.3.8.2 infers from the dictionary, the samples carried drawn
    /// ([`crate::image::short_of_its_grid`]). Every other image report — a filter or codec this
    /// reader does not run, a bound it sets, a colour space it does not read — is this reader's
    /// own and answers `false` (ADR 3325).
    #[must_use]
    pub fn is_a_fault_of_the_images_own_bytes(&self) -> bool {
        let Self::Image { name } = self else {
            return false;
        };
        name.ends_with(crate::image::NOT_WHAT_ITS_FILTER_ADMITS)
            || name.ends_with(crate::image::DRAWN_SHORT_OF_ITS_GRID)
    }

    /// The fault of the stream's own syntax this report states, where it is an
    /// [`Unsupported::Operator`] naming one rather than an operator this interpreter does not run.
    #[must_use]
    pub fn stream_syntax_fault(&self) -> Option<StreamSyntaxFault> {
        let Self::Operator { operator } = self else {
            return None;
        };
        if operator == TEXT_OBJECT_LEFT_OPEN {
            Some(StreamSyntaxFault::TextObjectLeftOpen)
        } else if operator.ends_with(INSIDE_AN_ARRAY) {
            Some(StreamSyntaxFault::KeywordInsideAnArray)
        } else if operator == DO_WITHOUT_A_NAME {
            Some(StreamSyntaxFault::DoWithoutAName)
        } else if matches!(operator.strip_suffix(DASH_NOT_NUMBERS), Some("d" | "/D")) {
            Some(StreamSyntaxFault::DashNotNumbers)
        } else if matches!(operator.strip_suffix(CLIP_LEFT_PENDING), Some("W" | "W*")) {
            Some(StreamSyntaxFault::ClipLeftPending)
        } else if matches!(
            operator.strip_suffix(OUTSIDE_AN_INLINE_IMAGE),
            Some("ID" | "EI")
        ) {
            Some(StreamSyntaxFault::ImageOperatorOutsideAnImage)
        } else if operator == TEXT_OBJECT_NESTED {
            Some(StreamSyntaxFault::TextObjectNested)
        } else if matches!(
            operator.strip_suffix(OUTSIDE_A_TEXT_OBJECT),
            Some("ET" | "Td" | "TD" | "Tm" | "T*" | "Tj" | "TJ" | "'" | "\"")
        ) {
            Some(StreamSyntaxFault::TextOperatorOutsideATextObject)
        } else if matches!(operator.strip_suffix(OUTSIDE_ITS_ARRAY), Some("d" | "TJ")) {
            Some(StreamSyntaxFault::OperandOutsideItsArray)
        } else if operator.strip_suffix(ELEMENT_NEITHER_STRING_NOR_NUMBER) == Some("TJ") {
            Some(StreamSyntaxFault::TextArrayElementOfTheWrongType)
        } else if matches!(
            operator.strip_suffix(TEXT_STATE_OPERAND_TYPE),
            Some("Tc" | "Tw" | "Tz" | "TL" | "Tf" | "Tr" | "Ts")
        ) {
            Some(StreamSyntaxFault::TextStateOperandOfTheWrongType)
        } else if matches!(
            operator.strip_suffix(POSITIONING_OPERAND_NOT_A_NUMBER),
            Some("Td" | "TD" | "Tm")
        ) || operator.strip_suffix(SPACING_OPERAND_NOT_A_NUMBER) == Some("\"")
        {
            Some(StreamSyntaxFault::TextOperandNotANumber)
        } else if matches!(
            operator.strip_suffix(SHOWN_OPERAND_NOT_A_STRING),
            Some("Tj" | "'" | "\"")
        ) {
            Some(StreamSyntaxFault::TextOperandNotAString)
        } else {
            None
        }
    }
}

/// A content stream that decoded only as far as its damage, on its way to being drawn.
///
/// [`Unsupported::DamagedContentStream`]'s payload as a value of its own, because one of the five
/// places that report it cannot report where it reads: §12.7.4.3's regeneration reads an
/// annotation's appearance stream and hands back a *spliced copy* of those bytes, so what the
/// decode found has to travel from the read to the draw. ADR 0359.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct DamagedStream {
    /// Which of §7.8.2's kinds it was, and how the page reached it.
    pub detail: String,
    /// Why the decode stopped short.
    pub damage: pdf_syntax::Damage,
    /// How many bytes did decode, which is what was drawn.
    pub kept: usize,
}

/// The result of interpreting a page.
#[derive(Debug, Clone)]
pub struct Interpretation {
    /// The drawing commands, ready for any backend.
    pub display_list: DisplayList,
    /// Whether this page's marks depend on the magnification it is drawn at.
    ///
    /// True where an annotation sets §12.5.3's `NoZoom`, and only then: everything else in a
    /// display list is resolution-independent by construction, which is what lets a zoom
    /// re-rasterise without re-interpreting. A host that zooms should re-interpret a page this
    /// is set on — `ViewState::set_magnification` is what it would say — and 923 of the corpus's
    /// 974 documents never set it, so the cost falls only where the clause asks for it.
    pub view_dependent: bool,
    /// What could not be drawn. Empty means the page is complete.
    pub unsupported: Vec<Unsupported>,
    /// The departures from a clause the interpreter read past, each the class of repair ADR
    /// 3477's channel logs: everything was drawn, read in a way its producer did not write.
    ///
    /// Review 2194's T05 found these tolerances logged for the validator and silent to the person
    /// reading — operands left over in front of an operator (§7.8.2), an `EMC`, `EX` or `BX`
    /// balancing nothing (§7.8.2, Table 352), a `BDC` naming a property list the resources do not
    /// hold (§14.6.2), an `ExtGState` entry of the wrong type or an unreadable transfer function
    /// (§8.4.5), a form's `/Matrix` or `/BBox` not as Table 93 states them. **Kept apart from
    /// [`Self::unsupported`]** because that list means a mark is missing — `is_complete` and every
    /// consumer that refuses a page with something undrawn read it so — and a repair leaves
    /// nothing undrawn (ADR 6213). Each class once, in order.
    pub repaired: Vec<&'static pdf_syntax::RepairClass>,
    /// How many *distinct* presses this interpretation named, each charged
    /// [`crate::colour::PRESS_BYTES`] and what the profile it keeps can hold to the page's memory bound.
    ///
    /// ISO 32000-2 §11.7.2 gives a page's four-component blending space a conversion of its
    /// own, and this counts how many such conversions one page asked for. It is here because
    /// the budget that refuses the next one is per interpretation (ADR 0417, ADR 2532), so the only
    /// instrument that can say whether a population reaches it is one that asks a page rather
    /// than a process — `examples/press_depth` is that instrument, and ADR 1254 is what it
    /// measured. Zero for a page that composites on the device's own components, which is
    /// almost every page. A poisoned table answers [`crate::colour::NoPress::Poisoned`]
    /// rather than a count the table cannot establish.
    pub presses_named: Result<usize, crate::colour::NoPress>,
    /// ISO 32000-2 §10.8.3 step a)'s separations of this page, where a reader asked for the
    /// simulation and the page names a spot colourant — `None` on every other page, and on a
    /// page the model could not separate. Where it is `Some` the [`Self::display_list`] is the
    /// separated page, every plane of it; see [`crate::colourants::Separation`] and ADRs 1311,
    /// 1317.
    pub separation: Option<crate::colourants::Separation>,
    /// The page's text, in the order the content stream showed it.
    ///
    /// Produced by the same pass that draws the glyphs, and from the same code-to-glyph
    /// decisions, which is what makes it worth comparing against another extractor: a
    /// difference is evidence about the *rendering*, not about a separate text pipeline
    /// that might be wrong in its own way.
    ///
    /// This is reading order as the producer wrote it, which is not always visual order.
    /// It carries no layout analysis and does not try to reconstruct columns.
    pub text: String,
    /// How many glyphs *marked the page*.
    ///
    /// Deliberately not the length of [`Self::text`], which is a different question with a
    /// different answer: a font with no `/ToUnicode` and no glyph names the Adobe Glyph
    /// List knows draws perfectly good glyphs that nothing can name, so the readback is
    /// empty for a page that is nothing but text. The reference comparison chooses a page's
    /// tolerance from this, because what decides whether a difference is glyph hinting or a
    /// misplaced shape is whether glyphs were drawn — not whether we could say which ones.
    ///
    /// Counts a glyph that was filled, stroked or run as a Type 3 description, so text in
    /// rendering mode 3 or 7 (invisible, and clip-only) contributes nothing, and neither
    /// does a glyph on a hidden optional-content layer. It is a count rather than a flag
    /// because "a page with three glyphs on it" and "a page of text" are different pages.
    pub glyphs: usize,
    /// The bytes this interpretation charged to its display list, the quantity
    /// [`Unsupported::ListBytes`]'s bound is asked against (ADR 1507).
    ///
    /// A cost rather than a statement about the page, and a function of the document like every
    /// other field: a page rebuilt from a checkpoint charges what the whole interpretation did
    /// (`tests/replacement.rs` holds the two equal).
    pub list_bytes: usize,
    /// What this interpretation charged to each line of its resident account (ADR 4485): the
    /// figures [`Unsupported::ResidentBytes`]'s total is asked against, the state stacks' at the
    /// most they held. A function of the document, as [`Self::list_bytes`] is.
    pub resident: super::resident::ResidentLines,
    /// How many operators the run dispatched, over every content stream it read — the page's,
    /// and each form, glyph description, tiling cell and soft-mask group as often as it was read.
    ///
    /// **A figure, never a bound** (ADR 1809): no count refuses a page. It is what tells a stream
    /// read once from one read once per use — a tiling's cell is read once and copied (ADR 0430)
    /// — and what a census of what pages cost counts; a function of the document like every other
    /// field.
    pub operators: usize,
    /// How many nested content streams the run entered: each form, glyph description, tiling
    /// cell, soft-mask group and appearance stream, once per placement that read it.
    ///
    /// A form ADR 4075 decides once is not read at its placements, so it is not counted at them.
    /// **A figure unless a host stated an allowance** (ADR 6709): the interactive viewer states
    /// none, and ADR 1809 holds there; a host that did refuses the page past it, by
    /// [`Unsupported::FormEntryAllowance`].
    pub form_entries: u64,
    /// Codes this page showed that reached no glyph at all, over every font it used.
    ///
    /// The complement of [`Self::glyphs`] for a `Font::Program`: a code whose font resolved it
    /// to nothing, excluding the two cases that are not marks missed — a code that reads back
    /// as whitespace, which is *meant* to have no outline, and a code §9.10.2 gave a character
    /// that the substitute face lacks, which `Unsupported::Font` names on its own.
    ///
    /// **A count rather than a report, and that is the whole point of it.** ADR 0152 measured
    /// the alternative: naming every uncovered code named 13 documents that mostly draw fine,
    /// and every report costs the oracle a judged page (trap 11), so the tree reports a font
    /// that drew *nothing* and stays quiet about one that drew most of its codes.
    /// `doc/todo/21-font-substitution.md` asks whether that trade still holds, and the input to
    /// that question is a number rather than an opinion — which is this field, summed over the
    /// corpus by `pdf-model/tests/corpus.rs`.
    ///
    /// **It counts a mark missed and not a mark absent**, which are different things: a code
    /// that reached a glyph the program *contains* and that program describes as empty is in
    /// [`Self::codes_reaching_a_blank_glyph`] instead. ADR 0270 has the split.
    ///
    /// **A code §9.10.2 could not *name* is counted too**: whether the program answered is
    /// decided by the glyph, and needs no character. Excluding it would leave a route that ended
    /// at no glyph at all uncounted whenever the readback happened to be empty, and
    /// `issue17333.pdf` is that page: one `Tj`, one code, an embedded subset, §9.6.5.4's
    /// algorithm terminating with nothing, a wholly blank sheet, and every counter that measures
    /// the picture reading zero. ADR 0520.
    pub codes_without_a_glyph: usize,
    /// Codes this page showed that reached a glyph the font program describes as empty, and
    /// that §9.10.2 gave a character.
    ///
    /// The other half of the branch [`Self::codes_without_a_glyph`] counts, separated because
    /// only one of the two is a mark the reader loses. §9.6.5.4's and §9.7.4.2's routes ended
    /// at a glyph the program contains, and that glyph has no contours — which is how every
    /// sfnt stores a space, and how a subset stores a character it was asked to carry and had
    /// nothing to draw for. Drawing nothing is what the font says to do.
    ///
    /// It is a separate count rather than nothing at all because the whitespace exemption in
    /// front of it is blind to a font whose `/ToUnicode` reads its own space back as something
    /// else — `pr12564.pdf`'s 26 codes read back as `#`, and the web's largest single
    /// contributor reads its space back as U+0007 — so this is where such a code lands, and
    /// leaving it uncounted would have made the correction unmeasurable.
    ///
    /// **The named-character condition is this half's and not the other's** (ADR 0520). Here the
    /// program has answered — it contains the glyph and describes it as empty — so the only thing
    /// left to lose is the *reading*, and §9.10.2's silence about a code is not evidence that one
    /// was lost. [`Self::codes_without_a_glyph`] asks the opposite question and therefore does not
    /// wait for a character.
    pub codes_reaching_a_blank_glyph: usize,
    /// Codes this page drew whose *vertical form* the substituted face did not have.
    ///
    /// ISO 32000-2 §9.7.5.1's NOTE is what makes this a loss:
    ///
    /// > Writing mode is specified as part of the CMap because, in some cases, different shapes
    /// > are used when writing horizontally and vertically. In such cases, the horizontal and
    /// > vertical variants of a CMap specify different CIDs for a given character code.
    ///
    /// So a producer writing a vertical CID has chosen a *shape*, and §9.7.4.2 leaves a
    /// substitute reachable only by character — which is where the choice is thrown away unless
    /// the face states the form. `pdf_font::vertical` puts it back where it can; this counts
    /// where it cannot.
    ///
    /// **A mark made and not a mark missed**, which is why it is neither of the two counts above:
    /// the character is drawn, in the producer's place, in whatever shape the substitute had. A
    /// bracket lies on its side and a full stop sits in the middle of the column instead of at
    /// its top right.
    ///
    /// **Counted apart from [`Self::codes_without_a_glyph`]** (ADR 0764). ADR 0763 decided not
    /// to *report* it, on ADR 0152's arithmetic — a report costs the oracle a judged page and
    /// this is a statement about a face rather than about a file — so this count is its only
    /// instrument. The
    /// two populations are disjoint by construction: this is asked of a glyph the face reached,
    /// and a character it has no glyph for never gets here.
    pub codes_without_a_vertical_form: usize,
    /// Codes this page showed that §9.10.2 could not name, whether or not a glyph was drawn.
    ///
    /// The reading half of what the two counts above measure for the drawing half, and the one
    /// the tree had no channel for at all: §9.10.2 ends "there is no way to determine what the
    /// character code represents", and a page whose fonts are in that position drew its text
    /// perfectly and handed back nothing, with nothing anywhere saying which of the two had
    /// happened. `french_diacritics.pdf` is the sharpest case — a pdfTeX Type 3 font whose
    /// `/Differences` names the Latin-1 accented letters `/a192`, `/a224` … , which is the
    /// producer's own label and not a name the clause's second method can resolve. This is that
    /// refusal saying what it is. `doc/todo/21` §5 has the reading and ADR 0311 the argument.
    ///
    /// **Not a report**, for ADR 0152's reason: every report costs the oracle a judged page
    /// (trap 11), and this is a shortfall in the readback rather than in the picture. A host
    /// that searches or selects can read it and say so; the oracle never sees it.
    ///
    /// Counts a code the *page* showed. A code shown inside a Type 3 glyph description is how
    /// that glyph is painted rather than text of the page (§9.6.4), and is not counted here.
    ///
    /// **Split by cause**, because the total on its own cannot say whether a reader lost a code
    /// to a question the standard leaves unanswerable or to a route this program does not walk
    /// (ADR 0318). [`UnnamedCodes::total`] is the total.
    pub codes_without_a_character: UnnamedCodes,
    /// ISO 32000-2 §14.9's accessibility spans over [`Self::text`], in the order they closed.
    ///
    /// One entry per marked-content sequence stating an `/Alt`, an `/E` or a `/Lang`, in
    /// either of the two places §14.9 puts them — the sequence's own property list or the
    /// structure element a `/MCID` names. Empty for every page whose producer tagged nothing,
    /// which is most of them.
    ///
    /// Kept as spans rather than as a second string because they answer a different question
    /// from [`Self::text`]: that is what a person copying the page gets, and this is what a
    /// text-to-speech engine gets. [`Self::speech`] combines the two.
    pub described: Vec<crate::accessibility::Described>,
    /// Whether this reading's readback is provisional: a marked-content sequence named a §14.7
    /// structure element whose §14.9 statements were left unread, or a form §8.11 skipped was left
    /// unread for what it names, because the state it ran under asked for its marks first
    /// ([`crate::view::ViewState::set_structure_deferred`]).
    ///
    /// Where it is true, [`Self::text`], [`Self::text_layer`], [`Self::described`],
    /// [`Self::artifacts`], [`Self::marked`], [`Self::objects`] and [`Self::language`] are what
    /// the page reads back *without* §14.9.4's `/ActualText` and §14.9.2–§14.9.5's descriptions
    /// from its elements, [`Self::hidden_objects`] and [`Self::hidden_identifiers`] say nothing of
    /// what a skipped form would have invoked, and the page interpreted again with the setting off
    /// is the readback. Always false where the setting is off (ADR 3285, ADR 7286).
    pub structure_deferred: bool,
    /// §14.8.2.2's artifact spans over [`Self::text`], in the order they closed.
    ///
    /// One entry per marked-content sequence tagged `/Artifact`, with whatever Table 363's
    /// property list stated about it. **Nothing is removed from the text**: the clause leaves
    /// what to do with an artifact to the consumer — "\[a] text-to-speech engine, for instance,
    /// may decide not to speak running heads or page numbers" — so this says which ranges a
    /// consumer *may* drop and drops none of them itself.
    ///
    /// 30 of the 953 corpus first pages mark at least one.
    pub artifacts: Vec<ArtifactSpan>,
    /// How many word or line separators in [`Self::text`] were inferred from glyph positions.
    ///
    /// §14.8.2.6.2 requires a *tagged* document to state them: "any white-space characters that
    /// would be present to separate words in a pure text representation shall be present in the
    /// tagged PDF representation of the text", and its NOTE 1 draws the consequence — "the PDF
    /// processor can determine word breaks without having to rely on heuristics based on
    /// information such as glyph positioning on the page".
    ///
    /// This reader infers them anyway, because the clause binds documents and most documents are
    /// not tagged. The count is what makes that a measurement rather than an assumption: a
    /// conforming tagged page should need none, and `tests/logical_order.rs` says how many
    /// actually do.
    pub inferred_separators: usize,
    /// §14.7.5.2's marked-content sequences over [`Self::text`], in the order they closed.
    ///
    /// One entry per `BDC` … `EMC` whose property list stated an `/MCID`, which is the
    /// identifier §14.7.5.2 uses to tie page content to a structure element: "\[t]he marked-content
    /// sequence … shall be identified by an integer marked-content identifier". Recorded because
    /// §14.8.2.5.1 defines a *second* order over the same content — the logical one, which is a
    /// depth-first walk of the structure tree — and turning one into the other needs to know
    /// which bytes of the readback belong to which sequence.
    ///
    /// Nothing is reordered here. [`crate::structure::Tree::logical_text`] is what puts the
    /// spans in the structure's order, and it is a *different* string from [`Self::text`] on
    /// exactly the pages where the two orders do not coincide.
    pub marked: Vec<MarkedSpan>,
    /// §14.7.5.3's object content items over [`Self::text`]: each annotation and each form or
    /// image `XObject` the structure tree claims, with the range it read back.
    ///
    /// The other half of [`Self::marked`]. An appearance stream, or a form drawn as an object,
    /// carries no `/MCID` of its own, so its text reaches the structure only as a whole object, by
    /// §14.7.5.3's object reference and Table 359's `/StructParent`;
    /// [`crate::structure::Tree::logical_range`] places it where the tree's `OBJR` names it, which
    /// for an annotation is §14.8.2.5.2's rule — "\[t]he position of an annotation in the logical
    /// content order is determined from the document's logical structure" (ADR 1970). One entry
    /// per `Do` of a claimed `XObject`, in drawing order, then one per annotation whose
    /// appearance read back anything, in `/Annots` order.
    ///
    /// Empty on a document whose `/MarkInfo` does not state `/Marked true`, because the claim is
    /// asked of the tree the interpreter keeps for §14.8.2.2.2's artifacts by absence, and that is
    /// held only for a document making §14.8.1's claim. A copy off such a page whose fields the
    /// tree names stays in page order, which is the complete answer rather than a short one.
    pub objects: Vec<ObjectSpan>,
    /// The form and image `XObject`s, appearance streams and annotations that §8.11's optional
    /// content hid as a whole every time this page met them, each by the object it is.
    ///
    /// Table 93 says of a form's `/OC` that "\[i]f it is determined to be invisible, the entire
    /// form shall be skipped, as if there were no Do operator to invoke it", and §8.11.3.3 hides an
    /// annotation whose group is off; a `Do` inside a hidden section is skipped the same way
    /// (§8.11.3.1). Nothing such an object holds is interpreted, so neither [`Self::marked`] nor
    /// [`Self::objects`] can say anything about it — and a structure element whose content is
    /// there would otherwise be indistinguishable from one whose content is on another page.
    /// This is that statement: a §14.7.5.3 object reference to one of these, or a §14.7.5.2
    /// sequence whose Table 357 `/Stm` names one, is content this page hid (ADR 7213).
    ///
    /// Only an object an indirect reference can name is recorded, because only such an object can
    /// be a content item's `/Obj` or `/Stm`. An object drawn once and hidden once is not here: the
    /// page showed it, and what it drew is in the other two lists. Empty, as [`Self::objects`] is,
    /// on a document whose `/MarkInfo` does not state `/Marked true`.
    ///
    /// A form nested inside a skipped form is here too: the skipped form's bytes are read for the
    /// objects its `Do`s name through its own resources (§7.8.3), which draws nothing, and Table 93
    /// hid the whole of what it would have invoked (ADR 7286).
    pub hidden_objects: std::collections::BTreeSet<ObjectId>,
    /// The §14.7.5.2 identifiers each form in [`Self::hidden_objects`] carries in its `BDC`s, by
    /// form, for a structure element whose `/K` breaks §14.7.5.2 by stating no `/Stm` for a
    /// sequence that lives in a form (ADR 7286).
    ///
    /// [`named_sequences`] recovers from that broken `shall` only where one stream carries the
    /// identifier, and a skipped form is a stream too: counted here, it is a candidate beside the
    /// interpreted ones, so one candidate is still a reading and two still answer nothing. Kept
    /// apart from [`Self::marked`] because nothing in these forms was interpreted, and every reader
    /// of that list reads it as what was. A form that marks nothing is not listed. Empty, as
    /// [`Self::hidden_objects`] is, on a document whose `/MarkInfo` does not state `/Marked true`.
    pub hidden_identifiers: std::collections::BTreeMap<ObjectId, std::collections::BTreeSet<i64>>,
    /// §14.13.5's associated files, each with the range of [`Self::text`] its section covered.
    ///
    /// One entry per file per `/AF`-tagged marked-content sequence. The clause's own example is
    /// a `MathML` version of an equation associated with the form `XObject` that draws it, which
    /// is a statement about *this* content and not about the document — the document-wide ones
    /// are `attachment::associated` on the catalog, and the page's on the page.
    pub associated_files: Vec<(std::ops::Range<usize>, crate::attachment::Attachment)>,
    /// Every image or form `XObject` the page drew with its own `/Measure` — Table 87's "the
    /// scale and units which shall apply to the image", Table 95's to the form — with where its
    /// `Do` drew its bounds, in drawing order.
    ///
    /// Kept here because the CTM is a fact of the content stream and nowhere else:
    /// `measurement::Viewports::on_page` reads it beside the page's `/VP` (ADR 3030). Empty on
    /// every page whose objects state no measure, which is nearly all of them.
    pub measured_xobjects: Vec<crate::measurement::MeasuredXObject>,
    /// The document catalog's `/Lang`, §14.9.2.3's default for everything in the file.
    pub language: Option<String>,
    /// Where each code's readback sits on the page, in the order it was shown.
    ///
    /// The geometry [`Self::text`] does not have. One entry per character code the page showed,
    /// carrying the range of [`Self::text`] that code produced and the quadrilateral its glyph
    /// occupies — so a point on the page finds a position in the text, and a range of the text
    /// finds the shapes to draw over.
    ///
    /// **Nothing in ISO 32000-2 asks for this.** Selecting text is not a thing the standard
    /// describes; what it describes is where a glyph is drawn (§9.4.4's text rendering matrix)
    /// and how tall the font's glyphs are (Table 120's `/Ascent` and `/Descent`), and this is
    /// those two, per code, kept rather than discarded.
    ///
    /// Includes text in rendering modes 3 and 7 — the invisible ones — because that is exactly
    /// the OCR layer under a scanned page, and it is the text a person most wants to select.
    /// Includes text on an optional-content layer that is switched off as well: ISO 32000-2
    /// §8.11.3.1 hides a section's marks and not its codes, and `pdf-transform`'s redaction holds
    /// its own walk of the content to one entry here per code shown, so it can remove hidden text
    /// too (ADR 5557).
    pub text_layer: Vec<Placed>,
    /// Which of [`Self::text_layer`]'s entries each drawn annotation's appearance placed, in the
    /// order §12.5.5 painted them.
    ///
    /// What ADR 4340's first check reads: a field's value is on a printed page only if the
    /// widget's own appearance placed glyphs reading back as that value, and nothing in the
    /// display list says which annotation a mark came from or which character it is. A span over
    /// the text layer rather than a field on every [`Placed`], because one entry per annotation
    /// costs nothing on a page of text and one per glyph would (ADR 4341).
    ///
    /// Recorded under `Purpose::Print` alone, and empty on a page interpreted for the screen or
    /// for an export: the check is a print job's, and a first frame pays nothing for it.
    pub annotations: Vec<AnnotationMarks>,
    /// Every glyph of an outline font this interpretation filled, its font, its code and its
    /// readback, in the order it filled them (ADR 4422 point 2; `pdf_render::provenance`).
    ///
    /// What a print job reads to write text as glyph runs over a font it rebuilds from these
    /// outlines, so that the paper keeps its text. Recorded under `Purpose::Print` alone, like
    /// [`Self::annotations`], and empty on a page interpreted for the screen.
    pub glyph_marks: Vec<pdf_render::GlyphMark>,
    /// Every image this interpretation drew from a `DCTDecode` codestream, with that codestream
    /// (ADR 4493; `pdf_render::provenance`): what a print job asked to pass a JPEG through reads.
    /// Recorded under `Purpose::Print` alone, like [`Self::glyph_marks`].
    pub image_marks: Vec<pdf_render::ImageMark>,
    /// Every path, not a glyph, whose fill this interpretation painted with a tiling pattern
    /// outside any tiling's cell, with what the tiling expanded (ADR 5031;
    /// `pdf_render::TiledFill`): what a print job reads to state the region as the path filled with
    /// a tiled brush. Recorded under `Purpose::Print` alone, like [`Self::glyph_marks`].
    pub tiled_fills: Vec<pdf_render::TiledFill>,
    /// How many glyphs this interpretation painted without a mark in [`Self::glyph_marks`], by
    /// why (ADR 4495): Type 3 glyphs, stroked glyphs and clip-only glyphs. Counted under
    /// `Purpose::Print` alone, and zero on a page interpreted for the screen.
    pub unmarked_glyphs: pdf_render::UnmarkedGlyphs,
    /// Every solid fill and stroke this interpretation painted in an `ICCBased` colour under ADR
    /// 4618 point 2's conditions, with the colour's own components and the profile's bytes (ADR
    /// 4619; `pdf_render::provenance`): what a print job asked for the document's own colours
    /// reads. Recorded under `Purpose::Print` alone, like [`Self::glyph_marks`].
    pub colour_marks: Vec<pdf_render::ColourMark>,
    /// How many solid `ICCBased` colours this interpretation painted without a mark in
    /// [`Self::colour_marks`], by why (ADR 4618 point 5). Counted under `Purpose::Print` alone.
    pub colours_in_srgb: pdf_render::ColoursInSrgb,
    /// Every type 4 function the interpretation parsed, still watched after it returned
    /// ([`Self::function_faults_after_drawing`]).
    pub functions: crate::function::Watched,
}

/// ISO 32000-2 §7.10.5.3's errors the type 4 functions of one page meet once the page's
/// interpretation is over, asked of the page's functions after each draw
/// ([`Interpretation::after_drawing`]).
///
/// §8.7.4.5.2's type 1 shading is evaluated where a backend draws its grid, so a program that
/// errs for some inputs errs there, after [`Interpretation::unsupported`] was written; and a page
/// is drawn many times, at every magnification a person stops at. What this answers is each fault
/// once: the faults the interpretation already said are the first it has said. ADR 2946.
#[derive(Debug, Clone, Default)]
pub struct AfterDrawing {
    functions: crate::function::Watched,
    said: Vec<crate::function::EvaluationFault>,
}

impl AfterDrawing {
    /// The faults met since this was last asked, and not said by the interpretation, each as the
    /// report [`Interpretation::unsupported`] would have carried; an empty answer is a draw whose
    /// programs ran as §7.10.5.3 allows, or whose faults are said already.
    pub fn news(&mut self) -> Vec<Unsupported> {
        let mut news = Vec::new();
        for fault in self.functions.faults() {
            if !self.said.contains(&fault) {
                self.said.push(fault);
                news.push(Unsupported::FunctionEvaluation { fault });
            }
        }
        news
    }
}

/// What one annotation's appearance placed in [`Interpretation::text_layer`], and where it is
/// clipped to.
///
/// ISO 32000-2 §12.5.5 makes the appearance stream what is drawn for an annotation, so a field's
/// value reaches the page as the glyphs of its widget's appearance and as nothing else. Recorded
/// for every annotation the pass drew under the print intent, because which of them is a field
/// with a value is `crate::printed`'s question and not the interpreter's (ADR 4341).
#[derive(Debug, Clone, PartialEq)]
pub struct AnnotationMarks {
    /// The annotation's object, or `None` for a direct dictionary in `/Annots`.
    pub object: Option<ObjectId>,
    /// The range of [`Interpretation::text_layer`] its appearance placed.
    pub glyphs: std::ops::Range<usize>,
    /// The entries of [`Self::glyphs`] whose code painted nothing: §9.3.6's rendering modes 3
    /// and 7, or a size of zero. Placed for selection and invisible on paper.
    pub unpainted: Vec<usize>,
    /// The box §8.10.2 clips the appearance to, as the smallest axis-aligned rectangle holding
    /// its four corners in the display list's space, or `None` for a construction stated in
    /// default user space with no box (`crate::appearance::Constructed::bounded`).
    pub clip: Option<[f32; 4]>,
    /// The appearance state whose stream was drawn, where Table 170's subdictionary chose one by
    /// `/AS`: what a toggling button's value is on paper, since it holds no text (ADR 4340
    /// point 1). `None` for a stream that is the whole of `/N` and for a construction.
    pub state: Option<String>,
}

/// One character code's readback, and where its glyph sits on the page.
#[derive(Debug, Clone, PartialEq)]
pub struct Placed {
    /// The range of [`Interpretation::text`] this code produced.
    ///
    /// May be empty: a code whose glyph is drawn but that no `/ToUnicode`, glyph name or
    /// `cmap` can name reads back as nothing, and it still occupies space on the page.
    pub span: std::ops::Range<usize>,
    /// The glyph's box, in the display list's own coordinates.
    ///
    /// `[x0, y0, x1, y1, x2, y2, x3, y3]`, going round the quadrilateral: the corners are
    /// (0, descent), (advance, descent), (advance, ascent) and (0, ascent) in glyph space,
    /// mapped through §9.4.4's text rendering matrix and the page's own transform. A
    /// quadrilateral rather than a rectangle because the text matrix may rotate, shear or
    /// mirror, and a rectangle could only describe the cases where it does not.
    ///
    /// The same space the display list is in, so a consumer that knows what scale a page was
    /// rasterised at knows where these are on the screen.
    pub quad: [f32; 8],
    /// Whether ISO 32000-2 §8.11 left the code's content on the page.
    ///
    /// Every code shown is placed, a hidden one included (ADR 5557: a redaction reads this layer
    /// by index and must reach text a reader has switched off), so a consumer that offers a
    /// pointer only what is on the screen tells the two apart here (ADR 7125).
    pub presence: Presence,
    /// Whether the code was shown in vertical writing, whose glyphs stand one under another:
    /// ISO 32000-2 §9.7.4.3's writing mode 1, which the font's `CMap` states and no box shows.
    /// What finds the lines of a page asks it, because two boxes one under the other are one line
    /// in this mode and two in the other (ADR 9764).
    pub vertical: bool,
    /// How much of the box's height stands under the baseline: from (0, descent) this share of the
    /// way to (0, ascent) is ISO 32000-2 §9.2.4's glyph origin.
    ///
    /// The box is the font's own reach, so its foot is as far under the baseline as the font reaches,
    /// and the feet of two fonts on one line stand apart. What asks whether two glyphs stand on one
    /// line asks for the baseline (ADR 11418).
    pub baseline: f32,
    /// Whether the code was shown in a rendering mode that paints nothing, ISO 32000-2 §9.3.6's 3 and
    /// 7: the text layer of a scanned page, whose words a person sees in the picture under it. A mark
    /// for removal over such a word has to take the picture's part too (ADR 11449).
    pub unpainted: bool,
}

/// Whether a code's content is on the page as far as ISO 32000-2 §8.11's optional content
/// decides.
///
/// §8.11.3.1 hides a section's marks and nothing else, so a hidden code still has a readback and
/// a place: what it lacks is a mark. Rendering mode 3 is **not** this — §9.3.6's "neither fill
/// nor stroke" text is content the page shows, which makes no mark and which a person selects
/// under a scanned page, and it stays [`Presence::Shown`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Presence {
    /// No optional content hides the code: it is drawn under whatever its rendering mode says.
    #[default]
    Shown,
    /// The code was shown inside content §8.11 hides — a marked-content sequence whose `/OC`
    /// names a group or membership dictionary that is off under the configuration in force.
    HiddenByOptionalContent,
}

impl Presence {
    /// The presence of content interpreted while `hidden` says whether §8.11 hides it.
    #[must_use]
    pub fn of(hidden: bool) -> Self {
        if hidden {
            Self::HiddenByOptionalContent
        } else {
            Self::Shown
        }
    }
}

/// One §14.8.2.2 artifact, and the range of [`Interpretation::text`] it covers.
#[derive(Debug, Clone, PartialEq)]
pub struct ArtifactSpan {
    /// Where the artifact's own readback sits in [`Interpretation::text`].
    ///
    /// Empty for the common artifact, which is a rule or a background block and reads back
    /// nothing at all — the span is still recorded, because "this page has a decorative
    /// artifact" is a different statement from "this page has none".
    pub range: std::ops::Range<usize>,
    /// What Table 363 said about it.
    pub artifact: crate::structure::Artifact,
    /// Which of §14.8.2.2.2's two sentences made this an artifact.
    pub found: ArtifactSource,
}

/// How a span came to be an artifact: the producer said so, or nothing claimed it.
///
/// §14.8.2.2.2 states both. The first is a *method* a producer uses — "an artifact should be
/// explicitly distinguished from real content through either of the following methods" — and the
/// second is a rule about everything else: "\[a]ny content that is not included in the structure
/// tree is an artifact", whether or not a marked-content sequence tagged `/Artifact` encloses it.
///
/// A consumer subtracting artifacts wants both and needs no distinction. One reporting on a
/// document's tagging wants the difference, because a page whose running head is
/// [`Self::Declared`] was tagged by a producer that knew the clause and one whose is
/// [`Self::Absence`] was not — and this reader must not present its own inference as the file's
/// statement.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ArtifactSource {
    /// One of §14.8.2.2.2's two explicit methods: an `/Artifact` marked-content sequence, or
    /// §14.8.4.8.7's `Artifact` structure element.
    #[default]
    Declared,
    /// The clause's other sentence: content no structure element reaches.
    ///
    /// Only ever produced for a document whose `/MarkInfo` states `/Marked true` — §14.8.1 makes
    /// that the claim to follow §14.8's rules, and a document that never made it has not put its
    /// content outside a tree it never promised.
    Absence,
}

/// Codes a page showed that ISO 32000-2 §9.10.2 could not name, by which method could have.
///
/// [`Interpretation::codes_without_a_character`] was one number when ADR 0311 added it, and a
/// number is where this question stops being answerable: a code no method named can be the
/// unanswerable question the clause states in its own words — "there is no way to determine what
/// the character code represents" — or a route this program does not walk, and the two have
/// different consequences. Each field is a [`pdf_font::NamingGap`] variant, which carries the
/// reading behind it; the sum is [`Self::total`], and `examples/unnamed_code_census` is what reads
/// the split over a corpus. ADR 0318, which used it to close one of the six.
///
/// **A count and never a report**, on ADR 0152's trade, exactly as the single number was: a
/// shortfall in the readback is not a shortfall in the picture, and a report on each of the
/// documents behind it would cost the oracle that many judged pages — most of which draw
/// perfectly.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct UnnamedCodes {
    /// [`pdf_font::NamingGap::EmptyMapping`]: a mapping whose answer is no characters.
    pub empty_mapping: usize,
    /// [`pdf_font::NamingGap::IncompleteToUnicode`]: a `/ToUnicode` that omits the code.
    pub incomplete_to_unicode: usize,
    /// [`pdf_font::NamingGap::UnlistedName`]: a glyph name neither published list holds.
    pub unlisted_name: usize,
    /// [`pdf_font::NamingGap::UnnamedCid`]: a registered collection with nothing for the CID.
    pub unnamed_cid: usize,
    /// [`pdf_font::NamingGap::UnaddressableCid`]: an `Identity` ordering and no `/ToUnicode`.
    pub unaddressable_cid: usize,
    /// [`pdf_font::NamingGap::UnnamedGlyph`]: a glyph selected by code that nothing names.
    pub unnamed_glyph: usize,
}

impl UnnamedCodes {
    /// Every code counted here, which is what [`Interpretation::codes_without_a_character`] was
    /// before the split.
    #[must_use]
    pub const fn total(&self) -> usize {
        self.empty_mapping
            .saturating_add(self.incomplete_to_unicode)
            .saturating_add(self.unlisted_name)
            .saturating_add(self.unnamed_cid)
            .saturating_add(self.unaddressable_cid)
            .saturating_add(self.unnamed_glyph)
    }

    /// Adds another tally to this one, cause by cause.
    ///
    /// Destructured rather than summed field by field from `self` so that a variant added to
    /// [`pdf_font::NamingGap`] — and therefore a field added here — fails to compile instead of
    /// being dropped from every total that uses this.
    #[must_use]
    pub const fn merge(self, other: Self) -> Self {
        let Self {
            empty_mapping,
            incomplete_to_unicode,
            unlisted_name,
            unnamed_cid,
            unaddressable_cid,
            unnamed_glyph,
        } = other;
        Self {
            empty_mapping: self.empty_mapping.saturating_add(empty_mapping),
            incomplete_to_unicode: self
                .incomplete_to_unicode
                .saturating_add(incomplete_to_unicode),
            unlisted_name: self.unlisted_name.saturating_add(unlisted_name),
            unnamed_cid: self.unnamed_cid.saturating_add(unnamed_cid),
            unaddressable_cid: self.unaddressable_cid.saturating_add(unaddressable_cid),
            unnamed_glyph: self.unnamed_glyph.saturating_add(unnamed_glyph),
        }
    }

    /// Counts one code against the method that could have named it.
    pub(super) fn count(&mut self, gap: &pdf_font::NamingGap) {
        let slot = match gap {
            pdf_font::NamingGap::EmptyMapping => &mut self.empty_mapping,
            pdf_font::NamingGap::IncompleteToUnicode => &mut self.incomplete_to_unicode,
            pdf_font::NamingGap::UnlistedName(_) => &mut self.unlisted_name,
            pdf_font::NamingGap::UnnamedCid => &mut self.unnamed_cid,
            pdf_font::NamingGap::UnaddressableCid => &mut self.unaddressable_cid,
            pdf_font::NamingGap::UnnamedGlyph => &mut self.unnamed_glyph,
        };
        *slot = slot.saturating_add(1);
    }
}

/// Which content stream a §14.7.5.2 marked-content sequence was read out of.
///
/// ISO 32000-2 §14.7.5.2 makes the identifier unique in one stream and no wider:
///
/// > The marked-content sequence shall contain a property list (see 14.6.2, "Property lists")
/// > containing an MCID entry, which shall be an integer marked-content identifier that
/// > uniquely identifies the marked-content sequence within its content stream
///
/// and Errata Collection 3's Issue #308 (`/State` `Review`/`Completed`) adds §14.7.5.4 a NOTE 2
/// saying the consequence outright: identifiers are scoped by content stream and must start at
/// zero, so the same one may reappear across pages or form `XObject`s. In prose rather than as a
/// blockquote because the sentence is an *addition* and `doc/md/` is a conversion of the base text
/// — the same rule `run.rs` follows for Issue #368, and `spec-errata emit` is where it is read.
///
/// So an identifier alone does not name a sequence, and a page whose `/Contents` and whose form
/// `XObject` both number from zero has two different sequences called `/MCID 0`.
///
/// This is the other half of the key, on the same division Table 357's `/Stm` makes: the page's
/// own content stream, or a stream that entry can name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum ContentStream {
    /// The page's own `/Contents` (§7.7.3.3 Table 31).
    ///
    /// One stream however many parts it has: §7.8.2 makes the parts of an array "a single
    /// stream", and §14.7.5.4 keys the whole of it by the *page object's* `/StructParents`.
    #[default]
    Page,
    /// A stream Table 357's `/Stm` names — a form `XObject` (§8.10) or an appearance stream
    /// (§12.5.5) — by the object it is.
    Object(ObjectId),
    /// A stream nothing can name: one written as a direct object, or one this program
    /// constructed for an annotation that stated no appearance (§12.7.4.3).
    ///
    /// Table 357 requires `/Stm` to be an indirect reference, so no marked-content reference can
    /// point at such a stream and no structure element can claim a sequence inside it. A sequence
    /// here therefore matches nothing, which is the honest answer rather than a gap: the file has
    /// no way to say the sequence is its.
    Unnameable,
}

impl ContentStream {
    /// Whether Table 357's `/Stm` — absent, or naming an object — names this stream.
    ///
    /// ISO 32000-2 §14.7.5.2, of that entry:
    ///
    /// > This entry should be present only if the marked-content sequence resides in a content
    /// > stream other than the content stream for the page (see 8.10, "Form XObjects" and 12.5.5,
    /// > "Appearance streams"). If this entry is absent, the marked-content sequence shall be
    /// > contained in the content stream of the page identified by Pg
    ///
    /// so an absent `/Stm` names [`Self::Page`] and nothing else.
    #[must_use]
    pub fn named_by(self, stm: Option<ObjectId>) -> bool {
        match (self, stm) {
            (Self::Page, None) => true,
            (Self::Object(is), Some(named)) => is == named,
            _ => false,
        }
    }
}

/// The sequences of `spans` that a structure element's content item names.
///
/// The whole of §14.7.5.2's rule, in one place, because three answers rest on it — the text range
/// a structure element covers, §14.8.3.3's content rectangle, and §14.8.2.5's logical order — and
/// two of them used to key on the identifier alone.
///
/// `mcid` and `stm` are what Table 355's `/K` states: the identifier, and Table 357's `/Stm` where
/// the item is a marked-content reference that names a stream. Both halves are needed, because the
/// identifier "uniquely identifies the marked-content sequence within its content stream" and no
/// further.
///
/// # The one recovery, and what it is for
///
/// An absent `/Stm` is not silence. §14.7.5.2 makes it a statement about the file:
///
/// > If this entry is absent, the marked-content sequence shall be contained in the content stream
/// > of the page identified by Pg
///
/// A file whose sequence is in a form `XObject` and whose `/K` states a bare integer has broken
/// that `shall`. Two of the corpus's 153 tagged documents do exactly that — every sequence inside
/// one form, every content item a bare integer, no `/Stm` and no `/StructParents` anywhere — and
/// read strictly they say nothing at all to a screen reader.
///
/// So where the page's own content stream holds **no** sequence with that identifier, and exactly
/// one other stream does, that one is answered instead. The condition is what makes this a reading
/// rather than a guess: there is one sequence on the page the file could mean, the clause it broke
/// leaves no other candidate, and the moment two streams carry the identifier the answer is empty
/// again rather than both.
///
/// **What it costs is written down**: a file that both breaks the `shall` and repeats an identifier
/// across two streams gets nothing where it used to get something wrong, and a file that breaks it
/// once gets an attribution this crate inferred rather than one the document stated. Neither is
/// visible to a caller, which is the honest limit — there is no channel here for a shortfall, for
/// [`Interpretation::codes_without_a_character`]'s reason (ADR 0152).
///
/// A caller asking after more than one content item of a page builds the [`super::ContentIndex`]
/// this asks, once, and asks it.
#[must_use]
pub fn named_sequences(spans: &[MarkedSpan], mcid: i64, stm: Option<ObjectId>) -> Vec<&MarkedSpan> {
    super::ContentIndex::of(spans, &[])
        .named(mcid, stm)
        .to_vec()
}

/// One §14.7.5.3 object content item's extent in a page's readback: an annotation or an
/// `XObject` the structure tree claims through its own `/StructParent`, and what it read back.
///
/// [`MarkedSpan`]'s counterpart for the other kind of content item §14.7.5.1.1 names — "complete
/// PDF objects such as annotations and `XObjects`". §14.7.5.3 gives the object route to "an
/// `XObject` directly or indirectly referenced by a page description or an annotation", and
/// §14.7.5.4 its key back: "content items that are entire PDF objects, such as `XObjects`, shall
/// also use the parent tree to refer to their parent structure elements". So a form or image
/// drawn by `Do` whose own `/StructParent` names an element is one of these, as §14.7.5.4's
/// EXAMPLE 1 draws it; a form stating none is part of whatever sequence its `Do` stood in, which
/// is §14.7.5.2's first arrangement.
#[derive(Debug, Clone, PartialEq)]
pub struct ObjectSpan {
    /// The object, which is what Table 358's `/Obj` names.
    ///
    /// `None` for an annotation dictionary written directly in `/Annots`, or a form or image
    /// written directly in `/XObject`: Table 358 makes `/Obj` "an indirect reference", so no
    /// object reference can name it, and its range is kept only so that §14.8.2.2.2's artifact by
    /// absence does not take it.
    pub object: Option<ObjectId>,
    /// Where its text sits in [`Interpretation::text`], in bytes. Empty for an image, and for a
    /// form that showed no text.
    pub range: std::ops::Range<usize>,
    /// Which kind of object it is, and what that kind records.
    pub item: ObjectItem,
}

/// Which of §14.7.5.3's two kinds of object an [`ObjectSpan`] is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ObjectItem {
    /// An annotation, recorded only where its appearance stream read back text.
    ///
    /// Its text follows the page's content in [`Interpretation::text`], because §14.8.2.5.2 says
    /// an annotation "is not interleaved within the page's content stream"; where it is on the
    /// page is §12.5.2's `/Rect`, so no extent is derived here.
    Annotation,
    /// A form or image `XObject`, drawn by `Do` where the page's content stream drew it.
    XObject {
        /// §14.8.3.3's content rectangle of what it drew, as [`MarkedSpan::drawn`] states one.
        drawn: Option<[f32; 4]>,
        /// Whether any of what it drew produced an [`Unsupported`], as
        /// [`MarkedSpan::enclosed_a_refusal`] states it.
        enclosed_a_refusal: bool,
    },
}

/// One §14.7.5.2 marked-content sequence's extent in a page's readback, and on the page.
#[derive(Debug, Clone, PartialEq)]
pub struct MarkedSpan {
    /// The `/MCID` the sequence's property list stated.
    ///
    /// **Not a key on its own** — see [`Self::stream`], which is the rest of it.
    pub mcid: i64,
    /// The content stream the sequence was read out of, which [`Self::mcid`] is only unique
    /// within (§14.7.5.2).
    pub stream: ContentStream,
    /// Where its text sits in [`Interpretation::text`], in bytes.
    ///
    /// Empty for a sequence that showed no text, which is most of them on a page of graphics —
    /// and an empty range is still recorded, because "this element's content drew nothing
    /// readable" and "this element has no content" are different statements.
    pub range: std::ops::Range<usize>,
    /// Where the sequence's marks are, in the display list's own coordinates: `[x0, y0, x1, y1]`.
    ///
    /// §14.8.3.3 gives every block- and inline-level structure element a content rectangle
    /// "derived from the shape of the enclosed content", and §14.8.5.4.5 states that derivation
    /// for the cases that are marks rather than layout — a table cell's rectangle is "determined
    /// from the bounding box of all graphics objects in the cell's content". This is that union,
    /// taken as the sequence's commands were emitted; `crate::content::Interpreter::draw` has
    /// the argument and what it costs.
    ///
    /// **A derived extent and never a stated one.** Table 379's `/BBox` is what a *producer* says
    /// about an element, and it reaches an assistive technology by a route of its own
    /// (`viewer_core::AccessibilityNode::bounds`); this is what the page turned out to draw, which
    /// is the same kind of fact as [`Interpretation::text_layer`]'s quadrilaterals and is carried
    /// beside rather than merged with the other.
    ///
    /// `None` for a sequence whose content marked nothing — an empty `BDC` … `EMC`, or one whose
    /// every command was clipped away — which is an answer rather than a failure: the page has
    /// drawn nothing there, and inventing a rectangle would turn that into a place.
    ///
    /// The same space [`Placed::quad`] is in, so a consumer that maps one maps the other.
    pub drawn: Option<[f32; 4]>,
    /// Whether any content this sequence enclosed produced an [`Unsupported`] report.
    ///
    /// **[`Self::drawn`]'s `None` has three causes and this separates one of them out.** A
    /// sequence with no rectangle drew nothing, and it can have drawn nothing because the
    /// producer opened it around no operator, because a clip excluded every command it held, or
    /// because this program *declined* to draw what it held. §14.8.3.3 derives a structure
    /// element's content rectangle "from the shape of the enclosed content", so only the first
    /// two are the page saying something; the third is this program's own shortfall arriving as
    /// an absence, and it reads exactly like the other two.
    ///
    /// The measured instance is the one that made this field: with `pdf-sandbox-worker` absent,
    /// `issue5481.pdf`'s `JPXDecode` image is refused, and nine of its structure elements lose
    /// the only place they had. The census counted the loss and could name no cause; four rounds
    /// then diagnosed the moved count as a build directory, as staleness and as feature
    /// unification (ADR 0557, `doc/traps/instruments-and-reports.md` trap 16).
    ///
    /// **Enclosure is what it claims and nothing more.** It says a refusal happened between this
    /// sequence's `BDC` and its `EMC` — including inside a sequence nested within it, which is
    /// the same enclosure [`Self::drawn`] takes — and it does **not** say the refusal is why this
    /// sequence drew nothing. A page that refuses an image and also draws text inside the same
    /// sequence has a rectangle and this flag both; that is a true statement about the sequence
    /// and a consumer that wants the narrower one asks for [`Self::drawn`] as well. ADR 0573.
    pub enclosed_a_refusal: bool,
    /// Whether §8.11's optional content hid the sequence as a whole: it opened inside a section
    /// whose `/OC` is off under the configuration in force, so every code and mark it encloses is
    /// hidden with it (§8.11.3.1).
    ///
    /// **Only the whole is stated.** A sequence that opened shown and holds a hidden section
    /// inside it is [`Presence::Shown`], and its codes say which of them are hidden
    /// ([`Placed::presence`]). What a screen reader leaves out of the structure on this answer is
    /// ADR 7189's.
    pub presence: Presence,
}

impl Interpretation {
    /// The host's allowance of nested content streams, where this page went past it.
    ///
    /// `None` for every page interpreted under a state with no allowance, which is every page the
    /// interactive viewer draws. A host that stated one refuses the page on `Some`, because what
    /// was drawn stops at the refused placement (ADR 6709).
    #[must_use]
    pub fn past_form_entry_allowance(&self) -> Option<FormEntryRefusal> {
        self.unsupported.iter().find_map(|report| match report {
            Unsupported::FormEntryAllowance(refusal) => Some(*refusal),
            _ => None,
        })
    }

    /// ISO 32000-2 §7.10.5.3's errors a type 4 function of this page met **after** the
    /// interpretation returned, as the reports [`Self::unsupported`] would have carried.
    ///
    /// Every evaluation the interpreter makes is asked before it returns. One kind is not made
    /// there: §8.7.4.5.2's type 1 shading states a colour at "every point in the domain", so the
    /// display list carries its function and a backend asks for the grid its device needs
    /// (`pdf_render::ColoursAtDeviceScale`), on the same function and so on the same fault cell.
    /// A caller that has drawn the page asks this afterwards; an empty answer is a page whose
    /// programs all ran as the clause allows, or whose faults [`Self::unsupported`] already says.
    /// ADR 2848.
    #[must_use]
    pub fn function_faults_after_drawing(&self) -> Vec<Unsupported> {
        self.after_drawing().news()
    }

    /// The same question as [`Self::function_faults_after_drawing`], kept apart from the
    /// interpretation, for a caller that hands the display list to whatever draws it and keeps
    /// the page's reports beside it: the functions' cells are shared, so a grid drawn from the
    /// list answers here however long after. ADRs 2848 and 2946.
    #[must_use]
    pub fn after_drawing(&self) -> AfterDrawing {
        AfterDrawing {
            functions: self.functions.clone(),
            said: self
                .unsupported
                .iter()
                .filter_map(|report| match report {
                    Unsupported::FunctionEvaluation { fault } => Some(*fault),
                    _ => None,
                })
                .collect(),
        }
    }

    /// The page as §14.9 says it should be vocalised: [`Self::text`] with the descriptions,
    /// expansions and languages applied.
    ///
    /// Built on demand rather than during interpretation, because nothing that draws a page
    /// needs it and the great majority of pages state nothing for it to do.
    #[must_use]
    pub fn speech(&self) -> Vec<crate::accessibility::Spoken> {
        crate::accessibility::speech(&self.text, &self.described, self.language.as_deref())
    }

    /// Returns `true` if everything on the page was drawn.
    ///
    /// The harness uses this to decide whether a page may be compared against a reference
    /// renderer at all: comparing a page we knowingly rendered incompletely would report a
    /// difference that is not a defect.
    #[must_use]
    pub fn is_complete(&self) -> bool {
        self.unsupported.is_empty()
    }

    /// The four per-code counts, as one value a consumer outside this crate can hold.
    ///
    /// See [`Shortfall`] for why they travel together.
    #[must_use]
    pub const fn shortfall(&self) -> Shortfall {
        Shortfall {
            unnamed: self.codes_without_a_character,
            without_a_glyph: self.codes_without_a_glyph,
            reaching_a_blank_glyph: self.codes_reaching_a_blank_glyph,
            without_a_vertical_form: self.codes_without_a_vertical_form,
        }
    }
}

/// What a page's codes cost the reader, in the four ways this tree can tell apart.
///
/// [`Interpretation`] carries the four as separate fields because they are counted at four
/// different places; they are one type here because a **consumer** of them cannot use one without
/// the others. Three of them are about the picture and one is about the readback, and the
/// distinction between the first two is the whole of ADR 0270 — a code that reached a glyph the
/// program describes as empty is a space and not a loss, so a host told only
/// [`Self::without_a_glyph`] would be reading a fraction of a fraction. `Answer::Field` and
/// `Answer::Fields` carry one type for the same reason: a host must not be able to learn an
/// exception from one question and miss it in the other.
///
/// **None of the four is an [`Unsupported`] report, and that is a decision rather than an
/// omission.** ADR 0152's arithmetic prices one: a page that reports leaves the oracle's judged
/// set, and these are shortfalls on pages that otherwise draw perfectly — 41 of the 892 corpus
/// page ones that report nothing show a code §9.10.2 could not name. So the number crosses to a
/// host and to `pdf-retrieve` instead, where a reader who searched, selected or extracted can be
/// told that what came back is short and by how much. ADR 0422.
///
/// **The fourth is the same decision made a second time** (ADR 0764): ADR 0763 declined to
/// report a substituted face with no vertical form, so it is counted apart from a face with no
/// glyph at all rather than sharing one number with it. [`Self::without_a_vertical_form`] is
/// that count.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Shortfall {
    /// Codes ISO 32000-2 §9.10.2 could not name, by which of its methods could have.
    ///
    /// [`Interpretation::codes_without_a_character`].
    pub unnamed: UnnamedCodes,
    /// Codes that reached no glyph at all, which is a mark the reader loses.
    ///
    /// [`Interpretation::codes_without_a_glyph`].
    pub without_a_glyph: usize,
    /// Codes that reached a glyph the font program describes as empty, which a space is.
    ///
    /// [`Interpretation::codes_reaching_a_blank_glyph`]. Carried beside the one above rather than
    /// folded into it because only the other is a loss; ADR 0270 measured what folding them cost.
    pub reaching_a_blank_glyph: usize,
    /// Codes drawn in the wrong shape: the producer's CID named a vertical form (§9.7.5.1's
    /// NOTE) and the substituted face states none.
    ///
    /// [`Interpretation::codes_without_a_vertical_form`].
    pub without_a_vertical_form: usize,
}

impl Shortfall {
    /// Whether every code this page showed was named and drawn.
    ///
    /// [`Self::reaching_a_blank_glyph`] does **not** make this false: a glyph the program
    /// describes as empty is the program saying the code makes no mark, which is what a space is.
    ///
    /// **Neither does [`Self::without_a_vertical_form`]**, and that is a reading rather than an
    /// oversight: that code *was* named and *was* drawn, in the producer's place, and what
    /// differs is the shape of the mark. Saying otherwise here would tell every consumer of this
    /// method — including `viewer-accessibility`'s status group, which speaks a sentence for a
    /// page that is not whole — that characters are missing from a page that has all of them.
    /// A reader who cannot see the page loses nothing to a bracket drawn upright, so the count
    /// crosses for the consumers that show a picture and is deliberately not spoken. ADR 0764.
    #[must_use]
    pub const fn is_whole(&self) -> bool {
        self.unnamed.total() == 0 && self.without_a_glyph == 0
    }

    /// Adds another page's counts to these, field by field.
    ///
    /// Written out rather than derived for the reason `examples/unnamed_code_census`'s own sum is:
    /// a field added later must fail to compile here rather than be dropped in silence.
    #[must_use]
    pub const fn merge(self, other: Self) -> Self {
        let Self {
            unnamed,
            without_a_glyph,
            reaching_a_blank_glyph,
            without_a_vertical_form,
        } = other;
        Self {
            unnamed: self.unnamed.merge(unnamed),
            without_a_glyph: self.without_a_glyph.saturating_add(without_a_glyph),
            reaching_a_blank_glyph: self
                .reaching_a_blank_glyph
                .saturating_add(reaching_a_blank_glyph),
            without_a_vertical_form: self
                .without_a_vertical_form
                .saturating_add(without_a_vertical_form),
        }
    }
}

/// What one page could not be drawn as, each item once, in the order a report prints them.
///
/// **A repeat costs a lookup and nothing else** (ADR 1521). A hostile stream raises the same few
/// hundred items millions of times: a form or a glyph description re-read once per invocation notes
/// every malformed keyword in it on every reading. One of the `page` fuzz target's slow units is
/// 4 000 001 operators and 3 794 874 notes of a few hundred distinct items, and building each
/// sentence and inserting it into the ordered set was 18% of the page's instructions (ADR 1521).
///
/// So the two costs are taken apart. [`Notes::insert`] asks the ordered set before copying, which
/// is what every item pays; and the three sentences a content stream's *keyword* produces — an
/// operator this interpreter does not run, a keyword inside an array, an operator short of its
/// operands — are first asked of [`Notes::keyword_is_new`] by the keyword's own bytes, so a repeat
/// is one hash of a few bytes and the sentence is never built. Both halves live in one value
/// because a checkpoint saves and restores them together: a memo that survived a rollback the set
/// did not would silence an item the rebuilt page owes.
#[derive(Debug, Clone, Default)]
pub(super) struct Notes {
    /// Every item, ordered so that the report is a function of the page and not of the order the
    /// interpreter met them.
    items: std::collections::BTreeSet<Unsupported>,
    /// The keywords already noted, each with the sentences it was noted under as
    /// [`KeywordNote::bit`]s — keyed by the bytes alone so that a lookup borrows them.
    keywords: std::collections::HashMap<Box<[u8]>, u8>,
    /// The classes of repair the page's own report says ([`Interpretation::repaired`], ADR 6213).
    repaired: std::collections::BTreeSet<&'static pdf_syntax::RepairClass>,
}

/// Which of a keyword's three sentences [`Notes::keyword_is_new`] is asked about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum KeywordNote {
    /// An operator this interpreter does not run (§7.8.2).
    Unknown,
    /// A keyword between two elements of an array, which §7.3.6 admits only objects into.
    InsideAnArray,
    /// An operator dispatched with fewer operands than its table states, and how many it had.
    Shortfall {
        /// How many operands preceded it.
        given: usize,
    },
}

impl KeywordNote {
    /// This sentence's place in a keyword's byte of sentences, or `None` for one too many
    /// operands short to have one.
    ///
    /// Six bits are enough for the shortfalls: `Operator::operand_count` states no operator past
    /// six operands, and a shortfall is fewer than the operator takes, so `given` is at most five.
    const fn bit(self) -> Option<u8> {
        match self {
            Self::Unknown => Some(1),
            Self::InsideAnArray => Some(1 << 1),
            Self::Shortfall { given } if given < 6 => Some(1 << given.saturating_add(2)),
            Self::Shortfall { .. } => None,
        }
    }
}

impl Notes {
    /// Adds `item` unless the page already holds it.
    pub(super) fn insert(&mut self, item: Unsupported) {
        if !self.items.contains(&item) {
            self.items.insert(item);
        }
    }

    /// Whether `keyword` has not yet been noted under `sentence` — and from now on, that it has.
    ///
    /// The caller builds and [`Notes::insert`]s the item only on `true`; the item is a function
    /// of the two arguments, so a later `false` names an item the set already holds.
    pub(super) fn keyword_is_new(&mut self, sentence: KeywordNote, keyword: &[u8]) -> bool {
        let Some(bit) = sentence.bit() else {
            return true;
        };
        // Looked up by the borrowed bytes, so that a repeat — the case this exists for —
        // allocates nothing: the boxed key is made only for a keyword met for the first time.
        if let Some(noted) = self.keywords.get_mut(keyword) {
            let new = *noted & bit == 0;
            *noted |= bit;
            return new;
        }
        self.keywords.insert(keyword.into(), bit);
        true
    }

    /// Takes in what another piece of the same page noted, as though this run had met it too
    /// (ADR 1880): the items are a set and the keywords' sentences a union, so the page's notes
    /// are the same whichever piece met each first.
    pub(super) fn absorb(&mut self, other: Self) {
        self.items.extend(other.items);
        self.repaired.extend(other.repaired);
        for (keyword, sentences) in other.keywords {
            *self.keywords.entry(keyword).or_insert(0) |= sentences;
        }
    }

    /// Says the repair `class` in the page's report, once a page.
    pub(super) fn repair(&mut self, class: &'static pdf_syntax::RepairClass) {
        self.repaired.insert(class);
    }

    /// The items and the classes of repair, each in order.
    pub(super) fn into_parts(self) -> (Vec<Unsupported>, Vec<&'static pdf_syntax::RepairClass>) {
        (
            self.items.into_iter().collect(),
            self.repaired.into_iter().collect(),
        )
    }
}
