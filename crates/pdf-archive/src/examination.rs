//! What a predicate is handed: the document, the target, and one shared survey.
//!
//! # Why this exists, with the number that made it necessary
//!
//! A requirement's predicate used to take `(&Document, &mut Findings)`, so a rule that needed
//! shared work had to redo it. A full PDF/A-4 report over ISO 32000-2's own 1023-page
//! specification took **19 s**, which `CLAUDE.md` principle 2 makes a defect rather than a
//! detail.
//!
//! **Two guesses about where that time went were both wrong, and the third was measured** —
//! which is why `examples/cost.rs` exists and why these numbers are here rather than a belief.
//! Sharing the content survey took it to 10.5 s; sharing the object population moved it by
//! almost nothing (that walk is 346 ms once); and the actual cost was fifteen annotation, form
//! and action requirements each re-walking `/Annots` over a thousand pages, at 250 to 500 ms
//! apiece. Sharing that took the predicates from 8.8 s to 5.9 s and the report to about 7 s.
//!
//! So a predicate is handed this instead, and each shared thing is computed **at most once per
//! report and only where something asks for it**: a document whose target binds no
//! content-dependent rule never walks its content.
//!
//! What is left is not shared and is written down rather than hidden: several predicates build
//! their own page-level index — `Pages::new` and a pass over every page — and the two dearest
//! rules remaining are both of that shape. A `pages()` field here is the next step, and it is
//! not taken on a guess: `examples/cost.rs` will say whether it is worth it.
//!
//! # Why the survey is not cached across documents
//!
//! It is deliberately owned by the examination and dies with it. A cache keyed on a `&Document`
//! would be keyed on a pointer, and a validator that answered about the wrong file because an
//! allocator reused an address is worse than a slow one by a margin no benchmark measures.
//!
//! # Why the target rides here rather than in a second `Check` variant
//!
//! Because the rules that need it are not rare enough to be an exception: the file header's
//! version digit, the `ToUnicode` exemption lists, and every device-colour licence that part 4
//! states and part 2 does not. One signature that carries everything a predicate could want is
//! simpler than four variants naming the combinations, and it costs a predicate that wants
//! neither exactly one field access it never makes.

use std::cell::{OnceCell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use pdf_model::content::reader::PartLexing;
use pdf_syntax::{Dictionary, Document, Object, ObjectId};

use crate::reach::{Exempt, Reach};
use crate::survey::Survey;
use crate::table::file_structure::{HexadecimalSpan, ObjectSyntax};
use crate::target::Target;

/// One document, held to one target, with the shared work computed on demand.
#[derive(Debug)]
pub struct Examination<'a> {
    /// The document being judged.
    pub document: &'a Document,
    /// The target it is being held to.
    ///
    /// Read by the rules whose *content* differs by part rather than only their citation.
    pub target: Target,
    /// The content survey, computed by the first predicate that asks and shared by the rest.
    survey: OnceCell<Survey>,
    /// Whether the document has been read whole; see [`Examination::read_whole`].
    read_whole: OnceCell<()>,
    /// Every object a cross-reference section names, fetched once.
    objects: OnceCell<Vec<(ObjectId, Object)>>,
    /// Every annotation of every page, in page order, resolved once.
    annotations: OnceCell<Vec<Annotation>>,
    /// Every page, with inheritance applied, walked once.
    pages: OnceCell<Vec<pdf_model::Page>>,
    /// Every span of the file that is PDF syntax, lexed once; see [`Self::hexadecimal_spans`].
    spans: OnceCell<Vec<HexadecimalSpan>>,
    /// Each cross-reference section the file states, newest first; see [`Self::sections`].
    sections: OnceCell<Vec<pdf_syntax::xref::SectionRecord>>,
    /// Each object the table places in the file itself, by offset; see [`Self::placed_objects`].
    placed: OnceCell<Vec<(usize, ObjectId)>>,
    /// Each placed object's own syntax; see [`Self::object_syntax`].
    object_syntax: OnceCell<Vec<ObjectSyntax>>,
    /// What the whole read decoded of the streams the hexadecimal walk lexes; see
    /// [`Self::take_syntax_data`].
    syntax_data: RefCell<BTreeMap<ObjectId, Arc<[u8]>>>,
    /// What the file reaches from its trailer, walked once; see [`Self::reaches`].
    reach: OnceCell<Reach>,
    /// Section 6.2.2's exempt population, computed once; see [`Self::exempt`].
    exempt: OnceCell<Exempt>,
    /// The font population's two halves the cross-reference table does not list, found once;
    /// see [`Self::direct_fonts`] and [`Self::fonts_by_position`].
    fonts: OnceCell<crate::table::fonts::FontPopulation>,
    /// Every metadata stream, by declaration or by position, found once; see
    /// [`Self::metadata_streams`].
    metadata: OnceCell<BTreeSet<ObjectId>>,
    /// What each graphics state table and annotation array's position names, found once; see
    /// [`Self::graphics_positions`].
    graphics_positions: OnceCell<BTreeMap<ObjectId, crate::table::graphics::Position>>,
    /// Every object a graphics state or a type 5 halftone names as a halftone, found once; see
    /// [`Self::named_halftones`].
    named_halftones: OnceCell<BTreeSet<ObjectId>>,
}

/// One annotation, with the page it is on and the object it was reached through.
///
/// The identity is kept because a report has to name where a fault is, and
/// `pdf_model::retrieval::annotations` throws it away — a viewer wants the dictionary, a
/// validator wants to be able to say *which* dictionary.
#[derive(Debug, Clone)]
pub struct Annotation {
    /// The zero-based page it is on.
    pub page: usize,
    /// The object it was reached through, where it is an indirect one.
    pub id: Option<ObjectId>,
    /// The annotation dictionary itself.
    pub dict: Dictionary,
}

impl<'a> Examination<'a> {
    /// Begins an examination. Nothing is walked until something asks for it.
    #[must_use]
    pub const fn new(document: &'a Document, target: Target) -> Self {
        Self {
            document,
            target,
            survey: OnceCell::new(),
            read_whole: OnceCell::new(),
            objects: OnceCell::new(),
            annotations: OnceCell::new(),
            pages: OnceCell::new(),
            spans: OnceCell::new(),
            sections: OnceCell::new(),
            placed: OnceCell::new(),
            object_syntax: OnceCell::new(),
            syntax_data: RefCell::new(BTreeMap::new()),
            reach: OnceCell::new(),
            exempt: OnceCell::new(),
            fonts: OnceCell::new(),
            metadata: OnceCell::new(),
            graphics_positions: OnceCell::new(),
            named_halftones: OnceCell::new(),
        }
    }

    /// What the file reaches from its trailer, and what nothing reaches, walked once.
    ///
    /// **The one shared answer here that is not an enumeration.** `survey`, `objects`,
    /// `annotations`, `pages` and `spans` are each a flat list a predicate filters; this is a
    /// *relationship* between objects, and a requirement about one — is anything using this
    /// resource, does any route reach this object — cannot be answered by a predicate holding one
    /// object at a time however carefully it is written. `doc/reviews/984` finding 5 is the
    /// argument, `crate::reach` the walk, and `doc/adr/1021` the decision.
    ///
    /// Nothing on a report's path asks for it: it is computed when the first caller needs it, for
    /// the reason every other field here is lazy.
    pub fn reaches(&self) -> &Reach {
        self.reach.get_or_init(|| Reach::of(self))
    }

    /// ISO 19005 section 6.2.2's exempt population: what only an unreferenced name reaches.
    ///
    /// Two walks rather than one — see [`Exempt`] — so it costs about twice [`Self::reaches`],
    /// plus a decode of every content stream that a resources dictionary is associated with. It
    /// is asked for only where a row the exemption narrows has already failed, which
    /// `crate::judge` states and is why the cost falls on the documents that need it.
    pub fn exempt(&self) -> &Exempt {
        self.exempt.get_or_init(|| Exempt::of(self, self.reaches()))
    }

    /// Reads every object, every content stream, every stream's data and every font once, so that
    /// the reader's log of repairs is the whole file's rather than whatever earlier rows looked
    /// at (ADR 3477, ADR 3565). Asked by every row that reads the log, and done once.
    ///
    /// **Whole means every read a row makes, made here first** (ADR 6133). The log is shared by
    /// every examination of one document and only grows, so a repair a later row's read logs is
    /// in a log-reading row's report when that read happened earlier — an earlier target's
    /// examination, or a row scheduled before it — and absent otherwise. A report is a function
    /// of the file only where nothing a row reads logs what this did not. So this also reads the
    /// objects a reference reaches that no cross-reference section lists, which a row following
    /// that reference finds by their own header (`unlisted`), and the outline, whose
    /// titles the action rows decode as text strings.
    pub fn read_whole(&self) {
        self.read_whole.get_or_init(|| {
            let _ = self.objects();
            let lexed = self.survey().lexed();
            let unlisted = self.unlisted();
            // Every stream decoded once, and what the hexadecimal walk lexes kept for it, so
            // that walk decodes none of them a second time (ADR 6085).
            //
            // **Less the content streams the survey read whole** (ADR 6325). Its reader hands a
            // part over only where it read to the end and raised no issue, so the decode that
            // fed it found no damage and no refusal; whichever route that decode took, it read
            // the chain through `stated_chain` as a whole decode does, so a second decode would
            // log nothing it did not. A part read with damage is never handed over and is
            // decoded here: the window logs the class its own report names, and where a whole
            // decode's report differs, as for an `ASCII85Decode` group the grammar refuses whose
            // prefix only a window draws, this decode logs the whole decode's (ADR 6357). And
            // the walk takes a part's lexing without its data, where the survey stepped over no
            // inline image.
            let wanted = crate::table::file_structure::syntax_stream_ids(self);
            let mut kept = BTreeMap::new();
            let every = self.objects().iter().chain(&unlisted).filter(|(id, _)| {
                crate::table::file_structure::lexed_whole(lexed.get(id)).is_none()
            });
            crate::repairs::decode_every_stream(self.document, every, |id, stream, data| {
                if wanted.contains(&id)
                    || crate::table::file_structure::states_object_stream(stream)
                {
                    kept.insert(id, Arc::clone(data));
                }
            });
            // `replace` and `take` are the only uses of this cell and neither lends a borrow
            // out, so no borrow is outstanding for either to panic on.
            drop(self.syntax_data.replace(kept));
            crate::table::fonts::load_every_font(self);
            let _ = pdf_model::outline::Outline::read(
                self.document,
                &pdf_model::Pages::new(self.document),
            );
        });
    }

    /// The objects a reference in the file reaches that no cross-reference section lists, each
    /// read once: what [`Self::objects`] leaves out and a row following a reference still reads.
    ///
    /// Not a population any requirement binds — ISO 19005-2 and ISO 19005-4 section 6.1.4 exempt
    /// an object no cross-reference section names, which is why [`Self::objects`] is the table's.
    /// It is what the whole read owes the log: an entry a section's header declared and this
    /// reader never read is resolved by the object's own header when it is asked for, and that
    /// resolution is a repair (`syntax/xref-offset-searched`). A reference the file writes to a
    /// number nothing defines reads as null and is not followed.
    ///
    /// The walk holds each identifier once, so it is bounded by the references the file writes.
    fn unlisted(&self) -> Vec<(ObjectId, Object)> {
        let listed: BTreeSet<u32> = self.objects().iter().map(|(id, _)| id.number).collect();
        let mut pending = Vec::new();
        let trailer = Object::Dictionary(self.document.trailer().clone());
        for (_, object) in self.objects() {
            references_in(object, &mut pending);
        }
        references_in(&trailer, &mut pending);
        let mut seen = BTreeSet::new();
        let mut found = Vec::new();
        while let Some(id) = pending.pop() {
            if listed.contains(&id.number) || !seen.insert(id) {
                continue;
            }
            let object = self.document.get(id);
            if !matches!(object, Object::Null) {
                references_in(&object, &mut pending);
                found.push((id, object));
            }
        }
        found.sort_by_key(|(id, _)| *id);
        found
    }

    /// The content survey, walked once however many requirements ask for it.
    pub fn survey(&self) -> &Survey {
        self.survey.get_or_init(|| Survey::of(self.document))
    }

    /// What the content survey found lexing each content stream, where this report has walked it
    /// already, and `None` where it has not (ADR 6221).
    ///
    /// Never walks it: the exemption that asks is judged where a row has failed, and the survey
    /// walked from there would read the file at a moment a report's log does not expect it (ADR
    /// 6085). A caller given `None` lexes the streams itself, as it would have anyway.
    pub(crate) fn lexed_streams(&self) -> Option<&BTreeMap<ObjectId, PartLexing>> {
        self.survey.get().map(Survey::lexed)
    }

    /// Every object a cross-reference section names, fetched once and lent to every rule.
    ///
    /// **The population the requirements bind**, and it is the cross-reference table's rather
    /// than a traversal's for the reason both parts give: ISO 19005-2 section 6.1.4 and ISO 19005-4
    /// Section 6.1.4 exempt an indirect object no cross-reference section names.
    ///
    /// Fetched once for the same reason the survey is. Twelve requirements walked this
    /// separately, at roughly 180 ms each on ISO 32000-2's 110 000 objects, and the repetition
    /// was most of what a report on that file cost after the survey was shared.
    pub fn objects(&self) -> &[(ObjectId, Object)] {
        self.objects.get_or_init(|| {
            self.document
                .xref()
                .object_numbers()
                .map(|number| {
                    // Each object under the identifier the file defines it at: ISO 32000-2
                    // §7.3.10 names an object by its number and generation together, so a
                    // finding, a holder a converter edits and a reference the reach walk follows
                    // all name the object the file wrote rather than its number at generation
                    // zero, which `pdf_syntax::Document::get` reads as undefined.
                    let id = self.document.defined_id(number);
                    (id, self.document.get(id))
                })
                .collect()
        })
    }

    /// Every page of the document, with §7.7.3.4's inheritance applied, walked once.
    ///
    /// **Added on a guess that measurement then refuted, and kept for a different reason.**
    /// `examples/cost.rs` put `implementation-limits/page-boundary-sizes` second dearest at
    /// 153 ms and the page tree looked like the cause; sharing the walk moved it to 146 ms. The
    /// cost is elsewhere — that rule follows §7.7.3.4's `/Parent` chain for five boundaries on
    /// every page, which is the inheritance rather than the enumeration.
    ///
    /// It stays because it is right for the other reason: half a dozen rules and
    /// [`Self::annotations`] all wanted the same enumeration, and one of them having it twice
    /// is worse than all of them having it once. It is the third guess about this crate's cost
    /// to be wrong, which is why `cost.rs` exists and why this comment records the refutation
    /// rather than the hypothesis.
    pub fn pages(&self) -> &[pdf_model::Page] {
        self.pages.get_or_init(|| {
            // One walk of the tree rather than one lookup per page (ADR 1953).
            pdf_model::Pages::new(self.document)
                .every()
                .into_iter()
                .flatten()
                .collect()
        })
    }

    /// Every span of this document that is PDF syntax, with its hexadecimal strings counted.
    ///
    /// **The measurement that put this here.** Two rows read this — ISO 19005-2 section 6.1.6's
    /// even digit count and the base standard's rule about what a digit is — and each walked the
    /// file, its object streams and its content streams for itself: 266 ms and 146 ms on
    /// ISO 32000-2's own specification, the two dearest predicates in the crate. One walk
    /// answers both questions, because the count the lexer keeps holds both.
    ///
    /// The walk itself is `crate::table::file_structure::hexadecimal_spans`, beside the clauses
    /// that read it, because that is where the reasoning about what counts as syntax belongs.
    pub(crate) fn hexadecimal_spans(&self) -> &[HexadecimalSpan] {
        self.spans
            .get_or_init(|| crate::table::file_structure::hexadecimal_spans(self))
    }

    /// Each cross-reference section `startxref` and the `/Prev` chain name, newest first: a second
    /// walk of the chain, made once for the rows about a section's own bytes and trailer.
    pub(crate) fn sections(&self) -> &[pdf_syntax::xref::SectionRecord] {
        self.sections.get_or_init(|| {
            pdf_syntax::xref::sections(self.document.bytes(), self.document.limits())
        })
    }

    /// Each object the cross-reference table places in the file itself, with its offset, in the
    /// file's order.
    pub(crate) fn placed_objects(&self) -> &[(usize, ObjectId)] {
        self.placed
            .get_or_init(|| crate::table::file_structure::placed_objects(self))
    }

    /// What each placed object's own syntax says, read from the bytes once for the hexadecimal
    /// rows and the one about `endobj`.
    pub(crate) fn object_syntax(&self) -> &[ObjectSyntax] {
        self.object_syntax
            .get_or_init(|| crate::table::file_structure::object_syntax(self))
    }

    /// The decoded data the whole read kept for [`Self::hexadecimal_spans`], handed over once.
    ///
    /// **Held between two rows, and only so long.** The whole read decodes every stream for the
    /// reader's log, and the hexadecimal walk lexes the object streams and content streams among
    /// them; keeping those decodes until the walk takes them is what spares it a second run of
    /// their filters, which a memo bounded at [`pdf_syntax::document::DECODED_BUDGET`] cannot
    /// spare for a stream larger than itself (ADR 6085). Empty where the whole read has not run,
    /// and the walk then decodes as it always did.
    pub(crate) fn take_syntax_data(&self) -> BTreeMap<ObjectId, Arc<[u8]>> {
        self.syntax_data.take()
    }

    /// Every font dictionary written directly inside another object, each with that object.
    ///
    /// Thirteen rows of the font tranche walk the font population, and the indirect half of it is
    /// [`Self::objects`] filtered; this is the other half, which only a walk into each object's
    /// own structure finds, so it is walked once rather than by every row (`doc/adr/2413`). The
    /// walk is `crate::table::fonts::font_population`, beside the rows that read it.
    pub(crate) fn direct_fonts(&self) -> &[(ObjectId, Dictionary)] {
        &self.font_population().direct
    }

    /// The numbers of the objects a font's position names a font, whatever their `/Type` says.
    ///
    /// A value of a resource dictionary's `/Font` subdictionary and an element of a Type 0
    /// font's `/DescendantFonts` are font dictionaries by where they stand (ISO 32000-2 §7.8.3's
    /// Table 34, §9.7.6.1's Table 119), so a font whose `/Type` is missing is still in the
    /// population the font rows judge (`doc/adr/2608`). Found by the same walk as
    /// [`Self::direct_fonts`].
    pub(crate) fn fonts_by_position(&self) -> &BTreeSet<u32> {
        &self.font_population().by_position
    }

    /// Every metadata stream the cross-referenced objects hold, found once
    /// (`crate::table::metadata::metadata_population`).
    pub(crate) fn metadata_streams(&self) -> &BTreeSet<ObjectId> {
        self.metadata.get_or_init(|| {
            crate::table::metadata::metadata_population(
                self.document,
                self.objects().iter().map(|(id, object)| (*id, object)),
            )
        })
    }

    /// Which cross-referenced objects a resource dictionary's `ExtGState` table or a page's
    /// `Annots` array names, found once (`crate::table::graphics::positions`).
    ///
    /// **The measurement that put this here.** The graphics rows that walk every dictionary with
    /// its position each used to find the positions again: on
    /// `doc/pdf.js/test/pdfs/bug1978317.pdf`'s 65 563 objects that was 130 to 245 ms a row and
    /// 1.3 s of a 2.9 s report, against 97 ms for the object population itself.
    /// `examples/cost.rs` prints the breakdown; ADR 6013 has the numbers before and after.
    pub(crate) fn graphics_positions(
        &self,
    ) -> &BTreeMap<ObjectId, crate::table::graphics::Position> {
        self.graphics_positions
            .get_or_init(|| crate::table::graphics::positions(self))
    }

    /// Every cross-referenced object a graphics state's `HT` entry or a type 5 halftone's
    /// colourant entry names, found once (`crate::table::graphics::named_as_halftones`) for the
    /// three halftone rows that read it, for the reason [`Self::graphics_positions`] gives.
    pub(crate) fn named_halftones(&self) -> &BTreeSet<ObjectId> {
        self.named_halftones
            .get_or_init(|| crate::table::graphics::named_as_halftones(self))
    }

    fn font_population(&self) -> &crate::table::fonts::FontPopulation {
        self.fonts
            .get_or_init(|| crate::table::fonts::font_population(self))
    }

    /// Every annotation of every page, resolved once.
    ///
    /// **The measurement that put this here.** Fifteen requirements of the annotation, form and
    /// action tranches each walked `/Annots` over every page: on ISO 32000-2's 1023 pages that
    /// was 250 to 500 ms apiece and 8.8 s of a 10 s report, while the object population was
    /// 338 ms and the content survey 824 ms. `examples/cost.rs` prints the breakdown, and it is
    /// the reason this is a field rather than a helper — two earlier guesses about where the
    /// time went were both wrong, and the third was measured.
    ///
    /// A duplicate reference within one page's array is visited once: a producer that lists the
    /// same annotation twice has stated one annotation, and reporting it twice would count a
    /// fault against a document that has one of them.
    pub fn annotations(&self) -> &[Annotation] {
        self.annotations.get_or_init(|| {
            let mut out = Vec::new();
            for (page, sheet) in self.pages().iter().enumerate() {
                let listed = pdf_model::page_annots(self.document, &sheet.dict);
                let Some(items) = listed.as_array() else {
                    continue;
                };
                let mut seen = BTreeSet::new();
                for item in items {
                    let id = item.as_reference();
                    if let Some(id) = id
                        && !seen.insert(id)
                    {
                        continue;
                    }
                    if let Some(dict) = self.document.resolve(item).as_dict() {
                        out.push(Annotation {
                            page,
                            id,
                            dict: dict.clone(),
                        });
                    }
                }
            }
            out
        })
    }
}

/// Pushes every indirect reference `object` holds, at any depth, onto `into`.
///
/// A stack rather than recursion: the nesting is the file's, and a stack's depth is the heap's.
fn references_in(object: &Object, into: &mut Vec<ObjectId>) {
    let mut stack = vec![object];
    while let Some(value) = stack.pop() {
        match value {
            Object::Reference(id) => into.push(*id),
            Object::Array(items) => stack.extend(items.iter()),
            Object::Dictionary(dict) => stack.extend(dict.iter().map(|(_, entry)| entry)),
            Object::Stream(stream) => stack.extend(stream.dict.iter().map(|(_, entry)| entry)),
            _ => {}
        }
    }
}
