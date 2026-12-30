//! ISO 32000-2 §12.7.4.3's variable text: an appearance built from a value and a `/DA` string.
//!
//! Everything else this crate draws is a content stream the document wrote. This is the one
//! place a content stream is *written here*, because the clause says it has to be:
//!
//! > In such cases, the PDF document cannot provide a statically defined appearance stream for
//! > displaying the field. Instead, the PDF processor shall construct an appearance stream
//! > dynamically at rendering time.
//!
//! Four things in clause 12 need it and they differ only in where the text comes from: a text
//! field's `/V` (§12.7.5.3), a choice field's (§12.7.5.4), a button's `/MK` caption (Table 192)
//! and a free text annotation's `/Contents` (§12.5.6.6). [`Request`] is that difference and
//! nothing else.
//!
//! **One of the four does not take a value at all**, and it is the one the clause names first:
//! §12.7.4.3's own NOTE gives "scrollable list boxes whose contents are determined interactively
//! at the time the document is displayed" as an example of what has to be built here, and what
//! a list box shows is Table 234's `/Opt` array rather than Table 226's `/V`. [`Shape::ListBox`]
//! is where that difference lives.
//!
//! # What the clause states, and what it hands back
//!
//! Stated, and implemented here: the `/DA` string supplies "the field's text size and colour"
//! and "at a minimum … a `Tf` (text font) operator along with its two operands"; the font name
//! "shall match a resource name in the `Font` entry of the default resource dictionary"; `/Q`
//! chooses among left, centred and right; a size of zero means the font "shall be auto-sized";
//! at most one `Tm` may appear and a processor "shall replace the horizontal and vertical
//! translation components"; and the marks go inside a `/Tx BMC` … `EMC` pair.
//!
//! Handed back to the processor, in the clause's own words — "positioning values it determines
//! to be appropriate, based on the field value, the quadding (`Q`) attribute, and any layout
//! rules it employs", and for auto-sizing "an implementation dependent function". So **where a
//! baseline sits, how far apart two lines are, and what size auto-sizing picks are choices**,
//! not readings. Each is made once below, next to the reason, and each is a place where two
//! correct implementations may legitimately differ by a pixel or ten.
//!
//! # Where it is not implemented, it says so
//!
//! **A `/DA` naming a font `/DR` does not define gets a stand-in and a report** (ADR 0112),
//! not a refusal — a free text annotation's text *is* its appearance, so refusing would draw a
//! blank page. [`substituted_font`] and [`Resolution`] are what actually happens, and the
//! asymmetry between a font the document named and one this module inferred is stated there.
//!
//! **A `/DA` font whose program will not read is laid out in the substitute its dictionary
//! describes, and reported** ([`Owed::FontSubstituted`], ADR 3097; a rich text run's face the same,
//! [`Face::load`], ADR 3121): §9.5 makes the dictionary
//! "information that can be used to provide a substitute when the font program is not
//! available", and the page draws such a font from that substitute (ADR 2619), so the appearance
//! written here is measured with the face that draws it.
//!
//! What is refused whole, each because the clause's own answer is a refusal rather than a
//! shortfall: a `/DA` with no `Tf` ([`Owed::NoFont`]), a font that will not load even as a
//! substitute or whose codes cannot be reached from a character ([`Owed::FontUnusable`]), and a
//! composite font whose `CMap` asks for §9.7.5.1's writing mode 1
//! ([`Owed::VerticalWritingMode`]). A refusal here
//! leaves whatever appearance stream the file itself states standing, which is why it is the
//! right answer where a wrong axis or a wrong glyph would be the alternative.
//!
//! **A value a person entered is not refused for any of the three** ([`Request::persons`], ADR
//! 6093). The stream the file states draws the value it was written with, which is no longer the
//! field's, and §12.5.2 has this program, as the writer, include an appearance: so the value is
//! set in [`FALLBACK_FONT`] with every other operator the `/DA` states, and
//! [`Owed::SetInFallback`] says so.

use pdf_syntax::write::NonFinite;
use pdf_syntax::{Dictionary, Document, Lexer, Object, Token};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

/// Table 228's `/Q`: "A code specifying the form of quadding (justification) that shall be
/// used in displaying the text."
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Quadding {
    /// `0 Left-justified`, and Table 228's default.
    Left,
    /// `1 Centred`.
    Centred,
    /// `2 Right-justified`.
    Right,
}

impl Quadding {
    /// Reads `/Q` from the first dictionary that states it, defaulting to left.
    ///
    /// Table 228 marks `/Q` inheritable and Table 224 gives the interactive form dictionary a
    /// "document-wide default value for the Q attribute", so the caller passes the chain it
    /// wants consulted, nearest first.
    pub(crate) fn read(document: &Document, sources: &[&Dictionary]) -> Self {
        for source in sources {
            match document.integer_key(source, "Q") {
                Some(1) => return Self::Centred,
                Some(2) => return Self::Right,
                Some(0) => return Self::Left,
                // Table 228 states three codes. Anything else names no justification, so the
                // default stands rather than a fourth behaviour being invented.
                _ => {}
            }
        }
        Self::Left
    }
}

/// How the text fills the box: one line, several, or one character per comb.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Shape {
    /// Table 231's Multiline clear: "the field's text shall be restricted to a single line."
    SingleLine,
    /// Table 231 bit 13: "the field may contain multiple lines of text".
    Multiline,
    /// Table 231 bit 25: "the field shall be automatically divided into as many equally
    /// spaced positions, or combs, as the value of `MaxLen`, and the text is laid out into
    /// those combs." The count is Table 232's `/MaxLen`.
    Comb(u32),
    /// §12.7.5.4's scrollable list box, whose lines are Table 234's `/Opt` entries.
    ///
    /// The one shape whose text is not the field's value. §12.7.5.4 makes the `/Opt` array the
    /// thing displayed — each option "a text string that shall be displayed on the screen" —
    /// and Table 233 bit 20 fixes the order: "PDF readers shall display the options in the
    /// order in which they occur in the Opt array". So the caller joins the options with line
    /// breaks and this shape lays one out per line, top down, from wherever Table 234's `/TI`
    /// starts the window.
    ///
    /// It differs from [`Shape::Multiline`] in the two places a *list* differs from a
    /// paragraph, and each is stated beside the code that reads it: a line is an item, so it is
    /// never rewrapped, and the box is a scrolling window onto the array rather than a bound on
    /// it, so auto-sizing fits one line rather than all of them.
    ListBox,
}

/// Where the next character would go: the segment a host draws a text cursor along.
///
/// **A choice, and the standard states none.** ISO 32000-2 describes a text cursor nowhere —
/// §12.5.6.11's *caret annotation* is a different object entirely, a mark left in a document to
/// say that text was edited there — so how wide a cursor is, what colour it is and whether it
/// blinks are the host's. What this crate owes is the *place*, and the place is the position the
/// next glyph would be drawn at: the same x [`write_lines`] and [`comb`] position a line at, and
/// the same ascent and descent they measure a line's height by.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Caret {
    /// The end on the descent side of the baseline, `[x, y]`.
    pub from: [f32; 2],
    /// The end on the ascent side, which is the same point one line height up.
    pub to: [f32; 2],
}

/// What a *question* wants out of the layout, beside the stream it always writes.
///
/// **None of this is in ISO 32000-2**, and the empty value is what everything that only draws
/// asks for. The standard states where a glyph goes; a caret, the offset a click lands on and the
/// shapes covering a range of a value are what an interface needs on top of that, and each is
/// computed in the walk that places the glyphs rather than beside it — a second implementation of
/// §12.7.4.3's auto-sizing, wrapping and quadding would put a cursor next to the text instead of
/// in it. ADRs 0211 and 0225.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct Asked {
    /// Where in the value a caret is wanted, as a byte offset — `None` for a layout that only
    /// draws. See [`LaidOut::caret`].
    pub caret: Option<usize>,
    /// A point in the box's own coordinates to turn into a byte offset of the value.
    ///
    /// The caret's inverse, and what a click inside a value needs. See [`LaidOut::offset`].
    pub point: Option<[f32; 2]>,
    /// A byte range of the value to answer with the shapes covering it.
    ///
    /// What a selection inside a value needs, and deliberately not two carets: §12.7.5.3's
    /// Multiline flag lets [`wrap`] break a line where a caller cannot see, so the lines between
    /// the two ends are this module's to name. See [`LaidOut::selection`].
    pub selection: Option<(usize, usize)>,
    /// Whether to answer with where each glyph was placed. See [`LaidOut::glyphs`].
    ///
    /// What a platform's text interface asks of a field: AT-SPI's `GetCharacterExtents` wants
    /// one character's box, and only the walk that positioned the glyph knows it (ADR 1501).
    pub glyphs: bool,
}

/// One glyph the layout placed, and the part of the value it shows.
///
/// **The positions are §12.7.4.3's own**: the appearance stream this module writes places every
/// glyph with a `Tm` whose translation the clause hands to the processor, so where a glyph is is
/// a fact of this layout rather than a reading of a stream someone else wrote (ADR 1501).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Glyph {
    /// Which line of the layout the glyph is on, counted from the first drawn.
    pub line: usize,
    /// The byte range of the value the glyph shows: from the byte its code came from to the byte
    /// the next code in the value's own order came from, so a character the font states no code
    /// for, or a pair joined into one form, is carried by the glyph before it.
    pub bytes: std::ops::Range<usize>,
    /// The glyph's box, four corners anticlockwise from the top left, between the same descent
    /// and ascent a caret stands between, and as wide as the advance the layout placed it by — a
    /// comb's glyph as wide as its cell, because Table 231 bit 25 makes the cell the position.
    pub quad: [f32; 8],
}

/// One layout job: the text, the box, and the entries §12.7.4.3 reads.
pub(crate) struct Request<'a> {
    /// The value to show, already decoded from its §7.9.2.2 text string.
    pub text: &'a str,
    /// The region to lay the text out in, in the appearance's own coordinates.
    pub box_: [f32; 4],
    /// Table 228's `/DA`, the default appearance string.
    pub default_appearance: &'a [u8],
    /// Table 224's `/DR`, the resource dictionary the `/DA`'s font name is resolved in.
    pub resources: &'a Dictionary,
    /// Table 228's `/Q`.
    pub quadding: Quadding,
    /// How the text fills the box.
    pub shape: Shape,
    /// What a question wants out of the layout, on top of the stream.
    ///
    /// [`Asked::default`] for everything that only draws, which is every caller but the three
    /// queries in [`crate::appearance`].
    pub asked: Asked,
    /// For [`Shape::ListBox`], the lines whose option the field's value selects, counted from the
    /// first line drawn; each is marked with [`SELECTION_HIGHLIGHT`]. Empty for every other shape.
    pub selected: &'a [usize],
    /// The `/DA` fonts already loaded by the layouts before this one, which [`set_in`] asks
    /// first.
    pub fonts: &'a LayoutFonts<'a>,
    /// Whether the text is one a person entered — a field's typed value, a retyped note — which
    /// this program writes; such a text whose `/DA` names no font that can set it is set in
    /// [`FALLBACK_FONT`] rather than refused ([`Owed::SetInFallback`], ADR 6093).
    pub persons: bool,
}

/// The `/DA` fonts one interpretation has loaded, each kept for the layouts after it (ADR 1956).
///
/// **A page of fields names one or two fonts, and each field used to load its own.** On a page
/// of 200 text fields under one `/DA`, 44 % of interpreting it was `pdf_font::LoadedFont::load`
/// called once per field from [`set_in`], and another 9 % was each fresh font filling its own
/// character-to-code memo. Asked here instead, the font is loaded by the first field and its
/// memos are filled once and read by the rest.
///
/// **The key is what the load reads, compared whole**: the font dictionary [`resolve_font`]
/// answered and the label. `LoadedFont::load` is a function of the document, that dictionary and
/// that label, and a `pdf_syntax::Document` is immutable, so two equal keys load two equal fonts
/// and sharing one changes no code, width, outline or report. The document is held rather than
/// assumed: a layout asked of any other document loads its font afresh, as every layout did.
///
/// **At most [`Self::KEPT`] fonts are kept**, and a font past them is loaded and not kept, so
/// what the cache holds alive is bounded whatever a page names. It is meant to live as long as
/// one interpretation (`crate::content`'s interpreter holds one) or one question, and is dropped
/// with it.
pub(crate) struct LayoutFonts<'d> {
    /// The document every kept font was loaded out of.
    document: &'d Document,
    /// The fonts, in the order they were first asked for.
    kept: std::cell::RefCell<Vec<KeptFont>>,
    /// The interpreter's cache of the same document's fonts, where a layout is the
    /// interpreter's, which a `/DR` font named by reference is asked of and kept in (ADR 1974).
    across: Option<&'d crate::content::FontCache>,
    /// Whether a stand-in is laid out without [`Owed::FontNotInResources`]: set only by
    /// [`Self::without_the_stand_in_report`], whose caller asks what *else* a construction owes.
    stand_in_unreported: bool,
    /// The faces asked last, where a caller holds some ([`ReserveFaces`]).
    reserve: Option<std::sync::Arc<dyn ReserveFaces>>,
    /// Whether a value the document's own font has no codes for is set in another face
    /// ([`Self::setting_whole`]).
    sets_whole: bool,
}

/// Faces a caller holds for text that neither the document's fonts nor this machine's draw.
///
/// §12.7.4.3 sets a value in the font its `/DA` names, and §9.5's NOTE 5 leaves the choice of a
/// substitute to the reader. The order is the converter's (ADR 10389): the document's own face, this
/// machine's, and then what is held here, which is asked for only once the others have fallen short
/// (ADR 10605).
pub trait ReserveFaces: std::fmt::Debug + Send + Sync {
    /// A bare CFF or `Type1` program for `request`, whose glyphs carry the Adobe Glyph List's names;
    /// `None` where none is held in that family and style.
    fn face(&self, request: pdf_font::substitute::Request) -> Option<std::sync::Arc<[u8]>>;
}

/// One font a [`LayoutFonts`] holds: the key it was loaded from, and what the load answered.
struct KeptFont {
    /// The font dictionary the load read.
    dict: Dictionary,
    /// The label the load's errors name the font by.
    label: String,
    /// The font, or the sentence its failure is reported with — kept too, because the same
    /// dictionary fails the same way for every field after the first.
    loaded: Result<LayoutFont, String>,
}

/// A font a layout sets text in, and whether it is the substitute for a program that would not
/// read.
///
/// **The substitute is the page's** (ADRs 2619, 2870, `doc/questions/A837`, ADR 3097): ISO
/// 32000-2 §9.5 says a font dictionary carries "information that can be used to provide a
/// substitute when the font program is not available", and the interpreter draws a program it
/// cannot read from [`pdf_font::LoadedFont::substitute_for_unreadable`]. The appearance a layout
/// writes is drawn by that interpreter, so the layout measures with the same face, and the
/// program's refusal travels with it so that every layout set in it says so, a kept one included
/// (trap 5).
#[derive(Clone)]
struct LayoutFont {
    /// The face the text is measured and encoded with.
    font: std::sync::Arc<pdf_font::LoadedFont>,
    /// The program's refusal, where `font` stands in for it.
    unreadable: Option<String>,
}

impl<'d> LayoutFonts<'d> {
    /// How many distinct fonts are kept: more than the `/DR` of any form names under the fields of
    /// one page, and few enough that the fonts kept alive stay small beside the page's own.
    pub(crate) const KEPT: usize = 16;

    /// No font loaded yet, for layouts of `document`.
    pub(crate) fn new(document: &'d Document) -> Self {
        Self {
            document,
            kept: std::cell::RefCell::new(Vec::new()),
            across: None,
            stand_in_unreported: false,
            reserve: None,
            sets_whole: false,
        }
    }

    /// The same, with the faces held in `reserve` asked last.
    pub(crate) fn reserving(self, reserve: Option<std::sync::Arc<dyn ReserveFaces>>) -> Self {
        Self { reserve, ..self }
    }

    /// The faces asked last, where there are any.
    pub(crate) fn reserve(&self) -> Option<&dyn ReserveFaces> {
        self.reserve.as_deref()
    }

    /// The same, setting a value the `/DA`'s font has no codes for in another face
    /// ([`Owed::SetInAnotherFont`]), where `sets_whole`.
    ///
    /// For whoever writes the appearance into a file that nobody reads the field beside: a window
    /// draws the letters the document's font has and says what it left out, and an archive may not
    /// hold part of a value (ADR 11156).
    pub(crate) fn setting_whole(self, sets_whole: bool) -> Self {
        Self { sets_whole, ..self }
    }

    /// Whether a value the document's own font has no codes for is set in another face.
    pub(crate) fn sets_whole(&self) -> bool {
        self.sets_whole
    }

    /// Whether a face standing in for the `/DA`'s owes no report of its own
    /// ([`Self::without_the_stand_in_report`]).
    pub(crate) fn is_stand_in_unreported(&self) -> bool {
        self.stand_in_unreported
    }

    /// The same, for a layout whose stand-in owes no report of its own.
    ///
    /// **One question, asked by one caller**: whether the stand-in is the *whole* of what a
    /// construction owes. [`Owed::FontNotInResources`] is named ahead of a truncation, and a
    /// construction's report ahead of its callout's and its border's, because one report is the
    /// explanation a person reads (ADR 0112). A writer deciding whether to freeze the stream into a
    /// file needs the rest, so it lays the annotation out again with this, and anything still owed
    /// is something other than the stand-in (`crate::appearance::for_annotation_in`, ADR 2858).
    /// The stand-in is still laid out, and still declines a value it cannot encode, exactly as
    /// [`Self::new`]'s layout does.
    pub(crate) fn without_the_stand_in_report(self) -> Self {
        Self {
            stand_in_unreported: true,
            ..self
        }
    }

    /// No font loaded yet, for the layouts of one interpretation of `document`, beside the
    /// interpreter's own cache of its fonts.
    ///
    /// **A field's font is loaded once for the layout and the appearance's `Tf` together**: the
    /// stream a layout writes names the `/DR` font in its own `/Resources`, so the interpreter's
    /// `Tf` asks `across` for the object the layout asked it for (ADR 1974). Where `across`
    /// outlives the interpretation, as an open document's does, the next interpretation's layouts
    /// find the font there too.
    pub(crate) fn sharing(document: &'d Document, across: &'d crate::content::FontCache) -> Self {
        Self {
            across: Some(across),
            ..Self::new(document)
        }
    }

    /// The font `dict` loads, from an earlier layout where one loaded it, or from the
    /// interpreter's cache where `/DR` names it by reference as object `reference`; where its
    /// program will not read, the substitute the page draws it from ([`LayoutFont`]).
    ///
    /// # Errors
    ///
    /// The load's own error, as the sentence [`Owed::FontUnusable`] carries, where no substitute
    /// stands in either.
    fn load(
        &self,
        document: &Document,
        dict: &Dictionary,
        reference: Option<pdf_syntax::ObjectId>,
        label: &str,
    ) -> Result<LayoutFont, String> {
        let load = || match pdf_font::LoadedFont::load(document, dict, label) {
            Ok(font) => Ok(LayoutFont {
                font: std::sync::Arc::new(font),
                unreadable: None,
            }),
            Err(refusal) => {
                pdf_font::LoadedFont::substitute_for_unreadable(document, dict, label, &refusal)
                    .map(|font| LayoutFont {
                        font: std::sync::Arc::new(font),
                        unreadable: Some(refusal.to_string()),
                    })
                    .ok_or_else(|| refusal.to_string())
            }
        };
        // Checked before `across` is asked as well as before `kept`: an imported page's layouts
        // are handed this interpreter's cache, and `FontCache` empties itself when asked about
        // another document than the one it holds (§8.10.4, ADR 0710).
        if !std::ptr::eq(document, self.document) {
            return load();
        }
        let mut kept = self.kept.borrow_mut();
        if let Some(found) = kept
            .iter()
            .find(|font| font.label == label && font.dict == *dict)
        {
            return found.loaded.clone();
        }
        let loaded = match self.across.zip(reference) {
            Some((across, object)) => across.program(document, object).map_or_else(
                || {
                    let loaded = load();
                    // A substitute is not the object's program, and the interpreter's cache serves
                    // what it holds without the report the substitute owes, so it is not kept there.
                    if let Ok(LayoutFont {
                        font,
                        unreadable: None,
                    }) = &loaded
                    {
                        across.keep_program(document, object, font);
                    }
                    loaded
                },
                |font| {
                    Ok(LayoutFont {
                        font,
                        unreadable: None,
                    })
                },
            ),
            None => load(),
        };
        if kept.len() < Self::KEPT {
            kept.push(KeptFont {
                dict: dict.clone(),
                label: label.to_owned(),
                loaded: loaded.clone(),
            });
        }
        loaded
    }
}

/// What §12.7.4.3 asks for that this module cannot supply.
#[derive(Clone)]
pub(crate) enum Owed {
    /// The `/DA` string carries no `Tf`, which the clause requires: Issue #318 (published on
    /// pdf-issues.pdfa.org) makes the requirement *at a minimum, the byte string shall include a
    /// Tf (text font) operator along with its two operands, font and size*.
    NoFont,
    /// The `/DA`'s font name matches no entry in `/DR`'s `/Font`, which the clause requires it
    /// to. The name is carried so the report can say which.
    FontNotInResources(pdf_syntax::Name),
    /// The named font could not be loaded, or is one this crate cannot address by character.
    FontUnusable(String),
    /// A font the value is set in has a program that would not read, so its characters are laid
    /// out and drawn in the substitute its dictionary describes, as the page draws such a font:
    /// the `/DA`'s font for a plain value (ADR 3097), any face a rich text string's runs are set
    /// in (ADR 3121). The program's refusal, which names the font, is carried so the report can
    /// say what stood in for what.
    FontSubstituted(String),
    /// The `/DA` names a composite font whose `CMap` sets §9.7.5.1's writing mode 1.
    ///
    /// The name is carried so the report can say which. A whole refusal rather than a report
    /// beside a drawing: the clause makes the mode decide which metrics place the next glyph,
    /// and this module places them along one axis.
    VerticalWritingMode(pdf_syntax::Name),
    /// `/DR` defines no font under the `/DA`'s name, **and** the one stood in for it cannot
    /// encode the value. Both halves, because either alone misnames what happened.
    InventedFontFellShort {
        /// The `/DA`'s font name, which `/DR` does not define.
        name: pdf_syntax::Name,
        /// The characters the stand-in states no code for.
        characters: String,
    },
    /// The value contains characters the font states no code for, so they cannot be shown.
    CharactersNotInFont(String),
    /// The value holds letters of a cursive script, or brackets in a right-to-left run, that the
    /// document's own font states codes for only as stored, so they are drawn unjoined or
    /// unmirrored.
    ///
    /// **A report beside a drawing**, the same asymmetry as [`Self::CharactersNotInFont`]: a
    /// font `/DR` defines is the document's choice. The forms are the Unicode Standard's cursive
    /// joining, reached as presentation-form code points (ADR 1414); a font whose only route to
    /// them is its own `GSUB` is the case this names.
    FormsNotInFont(String),
    /// The value is longer than [`MAX_CODES`] and the rest is not laid out.
    Truncated(usize),
    /// The value is a person's, its `/DA` names no font that can set it — the refusal carried
    /// is why — and it is set in [`FALLBACK_FONT`] with every other operator the `/DA` states.
    ///
    /// **A report beside a drawing** (ADR 6093): §12.5.2 has a writer include an appearance
    /// dictionary, and the value is this program's to write, so the face is chosen and the
    /// choice is said, where the file's own value keeps the refusal.
    SetInFallback(Box<Owed>),
    /// The `/DA`'s font, which `/DR` defines, states no code for some of the value's characters,
    /// and what is written has to hold the value whole, so another face is chosen for it: the
    /// whole of a plain value, and of a rich one the characters no face of its runs has.
    ///
    /// **A report beside a complete drawing** (ADR 11156), made only for a writer that asks for
    /// it ([`LayoutFonts::setting_whole`]).
    SetInAnotherFont {
        /// The `/DA`'s font name.
        name: pdf_syntax::Name,
        /// The characters it states no code for.
        characters: String,
    },
    /// §12.7.5.4's list box: its options are drawn and the ones its value selects are marked
    /// with [`SELECTION_HIGHLIGHT`], a mark whose colour and extent this program chose.
    ///
    /// **A report beside a complete drawing**, on `doc/questions/A72`'s bound: the clause names
    /// the selection — "one or more of which shall be selected as the field value", in a list box
    /// whose items are displayed — and states no appearance for it, so the quantity is this
    /// program's and the report says so (ADR 1323).
    ListBoxSelection,
    /// A rich text string states formatting XFA 3.3 section 27 names and this tree does not carry
    /// out; the phrase lists each, and everything else the string states is applied.
    ///
    /// **A report beside a complete drawing.** The string's runs are laid out in the faces, sizes,
    /// colours, alignments and spacing it states (`crate::rich_text`, ADR 1634); what the phrase
    /// names is a property no part of this program carries out as stated — pair kerning in a face
    /// whose program states no pairs (ADR 1682), an embedded object's text, a leader's alignment
    /// to the page, or a width set in the nearest one the document's faces hold (ADR 1660) — and
    /// leaving it out silently would be trap 5's
    /// silence inside a feature otherwise built.
    RichTextUnapplied(String),
    /// A rich text string states characters other than its plain twin's, so the plain one is
    /// drawn, in the default style.
    ///
    /// Two pairs: a field's Table 228 `/RV` and its `/V`, where §12.7.5.3 makes `/V` hold "\[t]he
    /// field's text" and Table 231 bit 26 makes `/RV` "specify the rich text string" of that
    /// value; and a free text annotation's Table 177 `/RC` and its `/Contents`, which §12.5.6.2
    /// says "specifies the displayed text". A rich text string whose characters are not the
    /// value's describes some other text, so the characters win and the formatting that described
    /// other characters does not travel with them (ADR 1635).
    RichTextDisagrees {
        /// The rich text entry's name.
        rich: &'static str,
        /// The plain entry's name.
        plain: &'static str,
        /// The clause that makes the plain entry the text, as the report states it.
        clause: &'static str,
    },
    /// A rich text string is laid out in one style, its first run's, for the reason given.
    ///
    /// One case: a character none of the runs' faces draws, in a face this program chose, and no
    /// face from this machine covering it either — the runs' faces end in such a face where the
    /// machine has one (ADR 1660), so this is the one-style layout's last attempt (ADR 1414). A
    /// comb, a right-to-left run and a host's questions are the runs' own (ADR 1649).
    RichTextOneStyle(&'static str),
    /// Table 199's `/F`: the field's format script is not one Tier 0 runs, or its one call
    /// refused, so the value is drawn as it stands. The sentence is the dispatch's own (ADR 1579).
    Script(String),
    /// The `/DA`'s `Tm` states a linear part with no inverse, so there is no room to lay out in.
    ///
    /// The clause admits at most one `Tm` and has a processor "replace the horizontal and
    /// vertical translation components", so the four numbers before those two stand over every
    /// mark the appearance makes. Where they have an inverse the box is carried back through
    /// them and the value is measured in the space the matrix maps *from*, whatever the turn
    /// ([`Frame`], ADRs 1114, 1130, 1247). Where they have none, every point of the plane lands
    /// on one line: the box has no preimage that is a region, so no pair of translation
    /// components is more appropriate than another, and the glyph outlines this matrix is
    /// written in front of are flattened onto that line and enclose no area.
    ///
    /// **The clause is carried out, and this says what it drew.** The translation is the part
    /// §12.7.4.3 hands to the processor — "positioning values it determines to be appropriate" —
    /// and under a singular linear part every choice is as appropriate as another, so the value
    /// is positioned where it would be in the box's own space ([`Frame::unmeasured`]) and the
    /// producer's four numbers are written in front of it. What that draws is the producer's: in
    /// a filling render mode, glyphs that enclose no area and so mark nothing. The report is how
    /// a reader learns why a field with a value is blank.
    SingularTextMatrix,
    /// An operand the layout computed has no §7.3.3 syntax — an infinity or a NaN its arithmetic
    /// reached — so no appearance is written (ADR 3686).
    NonFinite(NonFinite),
}

impl From<NonFinite> for Owed {
    fn from(refused: NonFinite) -> Self {
        Self::NonFinite(refused)
    }
}

impl Owed {
    /// Whether this is a refusal that leaves the value no face at all — no `Tf`, a font that will
    /// not load or be addressed by character, a vertical writing mode — the three a person's
    /// value is set in [`FALLBACK_FONT`] for (ADR 6093). A shortfall *within* a face is not one.
    pub(crate) fn has_no_face(&self) -> bool {
        matches!(
            self,
            Self::NoFont | Self::FontUnusable(_) | Self::VerticalWritingMode(_)
        )
    }

    /// The report's detail, following the annotation's subtype name.
    pub(crate) fn detail(&self) -> String {
        match self {
            Self::NoFont => {
                "§12.7.4.3 requires a /DA holding a /Tf, and this one holds none".to_owned()
            }
            // §7.3.5 permits a name to be treated as text "to be presented to a human user",
            // and a report is that need. It is presented in the form the clause *writes* a name
            // in rather than folded into text, so that two names differing outside UTF-8 read
            // differently here as well as compare differently above.
            Self::FontNotInResources(name) => format!(
                "its /DA names the font /{}, which the interactive form dictionary's /DR \
                 does not define",
                name.escaped()
            ),
            Self::FontUnusable(detail) => format!("its /DA's font is unusable: {detail}"),
            Self::FontSubstituted(detail) => format!(
                "a font program its value is set in is unusable ({detail}), so what is set in it \
                 is laid out in the substitute face its font dictionary describes (§9.5)"
            ),
            Self::VerticalWritingMode(name) => format!(
                "its /DA names the font /{}, whose CMap sets §9.7.5.1's writing mode 1, and \
                 the variable text of §12.7.4.3 is laid out along the horizontal axis here",
                name.escaped()
            ),
            Self::InventedFontFellShort { name, characters } => format!(
                "its /DA names the font /{}, which the interactive form dictionary's /DR \
                 does not define, and the standard font stood in for it states no code for \
                 {characters} — so the value is not drawn at all rather than in part",
                name.escaped()
            ),
            Self::CharactersNotInFont(characters) => {
                format!("its value contains {characters}, for which its /DA's font states no code")
            }
            Self::FormsNotInFont(letters) => format!(
                "its value's characters {letters} are drawn as stored, because its /DA's font \
                 states no code for the joined or mirrored forms they are displayed in"
            ),
            Self::ListBoxSelection => "its /Opt options are drawn and the ones its value selects \
                                       are marked with a highlight whose colour and extent this \
                                       program chose, because §12.7.5.4 names a list box's \
                                       selection and states no appearance for it"
                .to_owned(),
            Self::Truncated(limit) => {
                format!("its value is longer than the {limit} characters laid out here")
            }
            Self::SetInFallback(refusal) => format!(
                "{}, so the value a person entered is set in {FALLBACK_FONT} with the rest of its \
                 /DA, because §12.5.2 has a writer include an appearance",
                refusal.detail()
            ),
            Self::SetInAnotherFont { name, characters } => format!(
                "its value contains {characters}, for which its /DA's font /{} states no code, so \
                 another face is chosen for it",
                name.escaped()
            ),
            Self::RichTextUnapplied(phrase) => format!(
                "its rich text is drawn in the formatting it states, except {phrase}, which XFA \
                 3.3's chapter 27 names and this program does not carry out"
            ),
            Self::RichTextDisagrees {
                rich,
                plain,
                clause,
            } => format!(
                "its {rich} states characters other than its {plain}, and {clause}, so {plain} is \
                 drawn in its default style"
            ),
            Self::RichTextOneStyle(why) => {
                format!("its rich text is drawn in its default style alone, because {why}")
            }
            Self::Script(sentence) => sentence.clone(),
            Self::SingularTextMatrix => "its /DA sets a text matrix whose linear part has no \
                                         inverse, so its value is positioned in the box's own \
                                         space and the matrix flattens every glyph onto one line, \
                                         where it encloses no area"
                .to_owned(),
            Self::NonFinite(refused) => {
                format!("the layout reached an operand with no number to write: {refused}")
            }
        }
    }
}

/// A laid-out appearance: the content stream, and anything the clause asked for and did not get.
pub(crate) struct LaidOut {
    /// The content stream, `/Tx BMC` to `EMC`.
    pub content: String,
    /// What could not be shown, if anything.
    pub owed: Option<Owed>,
    /// Whether the value needs more room than [`Request::box_`] gives it, on the axis
    /// §12.7.5.3's Table 231 bit 24 names.
    ///
    /// The clause names one axis per shape — "horizontally for single-line fields, vertically
    /// for multiple-line fields" — so this is one question with three answers rather than a
    /// bounding box: a line wider than a multiline field's box is not what the flag is about,
    /// because [`wrap`] has already decided where that line ends.
    ///
    /// **The stream is written either way.** The layout clips to the box and always has; what
    /// this adds is the ability to *ask*, which is what a program that fills a field needs and a
    /// program that only draws one does not. See [`crate::view::ViewState::set_field`].
    pub overflows: bool,
    /// Where a caret at [`Asked::caret`] sits, in the appearance's own coordinates.
    ///
    /// `None` where none was asked for, and where the value could not be laid out at all.
    pub caret: Option<Caret>,
    /// Which byte of the value [`Asked::point`] landed nearest, as an offset into it.
    ///
    /// The caret's inverse: an offset this answers with, handed back as [`Asked::caret`], puts the
    /// caret at the boundary the point was nearest. `None` where no point was asked about.
    pub offset: Option<usize>,
    /// The shapes covering [`Asked::selection`], in the appearance's own coordinates.
    ///
    /// Four corners apiece — `[x0, y0, … x3, y3]`, from the top left of the line and round — one
    /// per line the range touches, between the same descent and ascent the caret stands between,
    /// so a host draws a highlight the same height as a cursor. Corners rather than a rectangle
    /// because the `/DA`'s own `Tm` can turn or shear the space they are measured in ([`Frame`]),
    /// and the caller turns them again for §12.5.5's placement. Empty where nothing was asked
    /// for, and where the range covers no glyph.
    pub selection: Vec<[f32; 8]>,
    /// Each glyph placed, line by line and in the order each line is displayed — left to right,
    /// so a right-to-left run reads backwards here (UAX #9's rule L2, ADR 1413) — where
    /// [`Asked::glyphs`] asked for them; in the appearance's own coordinates. Empty otherwise.
    pub glyphs: Vec<Glyph>,
    /// How wide the widest line came out, at the size the layout chose.
    ///
    /// The sum of the advances [`write_lines`] positions each line by, so it is the same number
    /// the glyphs were placed with rather than a second measurement of them. §12.5.6.7's caption
    /// is what needs it: Figure 81 breaks the line around an inline caption, and where the break
    /// goes is where the text is.
    pub advance: f32,
    /// The font dictionaries this module invented, to be added to the appearance's `/Resources`
    /// under the names the stream uses.
    ///
    /// The `/DA`'s own name where `/DR` defines no font under it — see [`substituted_font`] —
    /// and, for a rich text string, the name of each face its runs are set in that `/DR` does not
    /// hold under that name (`crate::rich_text`). The stream says `/{name} {size} Tf`, so each
    /// resource has to exist by the time the interpreter runs it or the appearance would name
    /// nothing.
    pub fonts: Vec<(pdf_syntax::Name, Dictionary)>,
}

/// Finds the `/DA`'s font in `/DR`, or stands one in; the flag says which happened.
///
/// A name `/DR` does not define is the document breaking §12.7.4.3's own `shall`, and
/// [`substituted_font`] is why that is answered with a stand-in and a report rather than with a
/// blank field.
pub(crate) fn resolve_font(
    document: &Document,
    resources: &Dictionary,
    name: &pdf_syntax::Name,
) -> (Dictionary, Resolution) {
    let (dict, resolution, _) = resolve_font_object(document, resources, name);
    (dict, resolution)
}

/// [`resolve_font`], with the object `/DR` names the font by where it names one by reference —
/// the key the interpreter's `crate::content::FontCache` keeps a font under (ADR 1974).
fn resolve_font_object(
    document: &Document,
    resources: &Dictionary,
    name: &pdf_syntax::Name,
) -> (Dictionary, Resolution, Option<pdf_syntax::ObjectId>) {
    let fonts = document.get_key(resources, "Font");
    let stated = fonts.as_dict().and_then(|fonts| fonts.get_by_name(name));
    let reference = stated.and_then(Object::as_reference);
    let entry = stated.map(|font| document.resolve(font));
    // §9.6.2.2's fourteen and [`STANDARD_ABBREVIATIONS`]'s fourteen are all ASCII, so a name
    // that is not text is not one of them and `as_str` refusing is the right answer rather than
    // a lossy one. It is the *lookup* above that §7.3.5 binds, and that one is bytes.
    let text = name.as_str();
    let (dict, resolution) = match entry.as_ref().and_then(|font| font.as_dict()) {
        Some(dict) => (dict.clone(), Resolution::Named),
        // A name that *conventionally* denotes one of §9.6.2.2's fourteen is not a stand-in
        // for reporting purposes: this binary carries that font program, so the value is drawn
        // in the face the name means. See [`STANDARD_ABBREVIATIONS`].
        // A name that is *itself* one of §9.6.2.2's fourteen is the same case a fortiori, and
        // §7.8.3's route into it is ADR 0183 — a `Tf` in a stream whose resources define nothing.
        // The two questions are one question and this is where they meet.
        None if text.is_some_and(pdf_font::standard::is_standard_name) => {
            (substituted_font(name), Resolution::Abbreviated)
        }
        None => match text.and_then(standard_abbreviation) {
            Some(standard) => (
                substituted_font(&pdf_syntax::Name::new(standard.as_bytes())),
                Resolution::Abbreviated,
            ),
            None => (substituted_font(name), Resolution::StoodIn),
        },
    };
    let reference = reference.filter(|_| resolution == Resolution::Named);
    (dict, resolution, reference)
}

/// Where a `/DA`'s font came from, which decides two different things.
///
/// **Two questions, and they have different answers for the middle case**, which is why this is
/// three states rather than a flag:
///
/// - *Is anything owed?* Only [`Self::StoodIn`] owes a report. A font `/DR` defines is the
///   document's own, and one the name conventionally denotes is the one the name means.
/// - *May it fall short?* [`Self::Named`] may: a code the document's own font lacks is the
///   document's choice, reported and the rest drawn. The other two may **not**, and ADR 0112
///   is why — `freetext_no_appearance.pdf`'s value is a paragraph of Arabic under `/DA (/Helv 10
///   Tf)`, and a Latin face draws its spaces and full stops and nothing else, which is trap 1's
///   archetype and worse than the blank a refusal leaves. That the name *denotes* Helvetica does
///   not change whose inference it is: `/DR` defines nothing, so reading `/Helv` is this
///   program's reading and an inference may not fall short.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Resolution {
    /// Table 224's `/DR` defines a font under this name, as §12.7.4.3 requires.
    Named,
    /// `/DR` defines nothing, and the name is one of [`STANDARD_ABBREVIATIONS`].
    Abbreviated,
    /// `/DR` defines nothing and the name denotes nothing this program knows.
    StoodIn,
}

/// The fourteen `/DA` resource names that denote §9.6.2.2's fourteen font programs.
///
/// **A documented choice about a malformed file, not a reading of the clause.** §12.7.4.3 says
/// "\[t]he specified font value shall match a resource name in the Font entry of the default
/// resource dictionary", and a file whose `/DA` names something `/DR` does not define has broken
/// that `shall`. The standard says nothing about what to do next, so something has to be chosen,
/// and what is chosen decides whether five corpus documents draw their free text in Helvetica or
/// in whatever sans-serif face the machine running the program happens to offer.
///
/// **The argument for the table is that it is a bijection with the clause's own list.** These are
/// not fourteen names picked out of the corpus: each is the four-letter abbreviation of exactly
/// one of the standard 14, and there is no fifteenth. That is what separates it from
/// [`substituted_font`]'s hint, where a resource name is arbitrary and passing `/F1` to a family
/// match costs nothing precisely because it means nothing.
///
/// **And what it buys is stated in the same terms ADR 0133 used**: the value is drawn from the
/// binary rather than from this machine, so those pages reproduce where no fonts are installed.
/// A page drawn from a face the document did not name and the machine happened to have is the
/// last machine-dependent thing left in a form's appearance.
///
/// The corpus's other two names — `/Rufscript` and `/F1` — are not on this list and still stand
/// in and report, which is the case the list is deliberately narrow enough to leave alone.
const STANDARD_ABBREVIATIONS: [(&str, &str); 14] = [
    ("Helv", "Helvetica"),
    ("HeBo", "Helvetica-Bold"),
    ("HeOb", "Helvetica-Oblique"),
    ("HeBO", "Helvetica-BoldOblique"),
    ("Cour", "Courier"),
    ("CoBo", "Courier-Bold"),
    ("CoOb", "Courier-Oblique"),
    ("CoBO", "Courier-BoldOblique"),
    ("TiRo", "Times-Roman"),
    ("TiBo", "Times-Bold"),
    ("TiIt", "Times-Italic"),
    ("TiBI", "Times-BoldItalic"),
    ("Symb", "Symbol"),
    ("ZaDb", "ZapfDingbats"),
];

/// The standard font a `/DA` resource name denotes, where it denotes one.
///
/// Case-sensitive, because a PDF name is a sequence of bytes and these fourteen are written one
/// way; a reader that folded them would start matching `/helv` and `/HELV`, which no producer
/// writes and which would widen a deliberately narrow table.
fn standard_abbreviation(name: &str) -> Option<&'static str> {
    STANDARD_ABBREVIATIONS
        .iter()
        .find(|(abbreviation, _)| *abbreviation == name)
        .map(|(_, standard)| *standard)
}

/// The font the `/DA` names, the value encoded through it, and the dictionary that produced both.
///
/// Split out of [`lay_out`] because it is three steps with one shape — resolve, load, encode —
/// and the third can send the first two round again.
///
/// # Errors
///
/// [`Owed::FontUnusable`] where the font will not load or cannot be addressed by character, and
/// [`Owed::VerticalWritingMode`] where its `CMap` asks for §9.7.5.1's writing mode 1. Both are
/// named rather than guessed at.
fn set_in(
    document: &Document,
    request: &Request,
    font_name: &pdf_syntax::Name,
    resolved: (Dictionary, Resolution, Option<pdf_syntax::ObjectId>),
    paragraphs: Option<&pdf_font::shaping::Paragraphs>,
) -> Result<SetIn, Owed> {
    let (dict, resolution, reference) = resolved;
    // The label `FontError` puts in its message, which is §7.3.5's text exception rather than a
    // lookup — so it is the escaped form, which names the name exactly.
    let label = font_name.escaped();
    let LayoutFont { font, unreadable } =
        match request.fonts.load(document, &dict, reference, &label) {
            Ok(loaded) => loaded,
            // Where this machine draws none of the font's codes there is no face to encode with yet,
            // and the one held in reserve may draw them.
            Err(refusal) => {
                return reserve_set(document, &dict, &label, request, resolution, paragraphs)
                    .map(|(dict, font, runs)| SetIn {
                        dict,
                        font,
                        runs,
                        resolution,
                        unreadable: None,
                    })
                    .ok_or(Owed::FontUnusable(refusal));
            }
        };
    // **The whole layout below is horizontal**, and §9.7.5.1 makes the writing mode decide
    // "which metrics shall be used when glyphs are painted from that font". A field's text
    // placed along x with a font whose displacement is `w1` and whose glyphs sit at `-v` would
    // be a confident wrong mark rather than a partial one, and refusing here leaves the
    // document's own appearance stream standing where it has one.
    if font.is_vertical() {
        return Err(Owed::VerticalWritingMode(font_name.clone()));
    }
    if !font.addresses_characters() {
        return Err(Owed::FontUnusable(format!(
            "/{label}'s /Encoding CMap states more codes than can be inverted, so no \
             character of the value can be turned into one (§9.7.6.2)"
        )));
    }

    let runs = encode(
        &|character| {
            font.code_for(character)
                .or_else(|| substitutable(character, &font))
        },
        request.text,
        request.asked,
        paragraphs,
    );
    // **A character the base encoding has no code for, given one.** §9.6.5.1 lets an encoding
    // dictionary name glyphs directly — "the value of the Differences entry [is] an array of
    // character codes and glyph names" — and a font *this module invented* is one whose encoding
    // it may state. `bug1865341.pdf` is the witness and its arithmetic is the argument: the value
    // is *Załącznik*, every Helvetica has an `aogonek`, and the one character that would not draw
    // was missing a **code** rather than a glyph — neither §9.6.5.2 encoding has an ogonek, while
    // `StandardEncoding` happens to include `lslash`, which is why `ł` was never on the list.
    //
    // Only for an invented font, never for the document's own: a `/DR` font's encoding is what
    // the document says its field is set in, and rewriting it would be answering a different
    // question from the one the file asked. And the codes go at the bottom of the range, which
    // both of §9.6.5.2's encodings leave unmapped.
    let (mut dict, mut font, mut runs) = (dict, font, runs);
    if resolution != Resolution::Named
        && !runs.missing.is_empty()
        && let Some(named) =
            named_glyphs_reach_more(document, &dict, &label, request, &runs, paragraphs)
    {
        (dict, font, runs) = named;
    }
    // **A value no compiled-in face can draw, asked of the machine** (ADR 1414). A font this
    // module invented may not fall short, and the fourteen carry the Latin character set and
    // nothing else, so a value in another script is drawn from a face on this machine that covers
    // every character the shaped value displays — ADR 1382's answer for the interface's own
    // strings, and ADR 1154's rule for a test that depends on one. Tried only after both routes
    // into the compiled-in face, so every value those draw is drawn identically everywhere.
    if resolution != Resolution::Named
        && !runs.missing.is_empty()
        && let Some(machine) = machine_set(document, &dict, &label, request, paragraphs)
    {
        (dict, font, runs) = machine;
    }
    if !runs.missing.is_empty()
        && let Some(reserve) = reserve_set(document, &dict, &label, request, resolution, paragraphs)
    {
        (dict, font, runs) = reserve;
    }
    Ok(SetIn {
        dict,
        font,
        runs,
        resolution,
        unreadable,
    })
}

/// The face [`lay_out`] sets the value in, and the report it owes where it is not the `/DA`'s
/// own: [`Owed::SetInFallback`] for a person's value whose `/DA` names no face that can set text
/// (ADR 6093), and [`Owed::SetInAnotherFont`] for one the `/DA`'s font has no codes for.
///
/// # Errors
///
/// The `/DA`'s refusal where the value is the file's, or where it is a shortfall within a face
/// ([`Owed::has_no_face`]), or where the fallback will not load either.
fn face(
    document: &Document,
    request: &Request,
    appearance: &DefaultAppearance,
    paragraphs: Option<&pdf_font::shaping::Paragraphs>,
) -> Result<(pdf_syntax::Name, SetIn, Option<Owed>), Owed> {
    let stated = match appearance.font.clone() {
        Some(name) => {
            let resolved = resolve_font_object(document, request.resources, &name);
            set_in(document, request, &name, resolved, paragraphs).map(|set| (name, set))
        }
        None => Err(Owed::NoFont),
    };
    match stated {
        Ok((name, set))
            if request.fonts.sets_whole()
                && set.resolution == Resolution::Named
                && !set.runs.is_whole() =>
        {
            Ok(
                match set_in_another(document, request, &set.dict, paragraphs) {
                    Some((another, whole)) => {
                        let mut characters = set.runs.missing;
                        characters.push_str(&set.runs.unformed);
                        (
                            another,
                            whole,
                            (!request.fonts.is_stand_in_unreported())
                                .then_some(Owed::SetInAnotherFont { name, characters }),
                        )
                    }
                    None => (name, set, None),
                },
            )
        }
        Ok((name, set)) => Ok((name, set, None)),
        Err(refusal) if request.persons && refusal.has_no_face() => {
            match set_in_fallback(document, request, paragraphs) {
                Ok((name, set)) => Ok((name, set, Some(Owed::SetInFallback(Box::new(refusal))))),
                Err(_) => Err(refusal),
            }
        }
        Err(refusal) => Err(refusal),
    }
}

/// The face a person's text is set in where its `/DA` names none that can set it (ADR 6093).
///
/// **A choice, and the standard makes none**: §12.7.4.3 sets the text in the `/DA`'s font and
/// says nothing of a `/DA` that names none. §9.6.2.2's Helvetica is the face this program's own
/// notes are set in (`crate::view::markup`'s `/Helv`), it is carried in this binary, so the value
/// draws the same on every machine, and its encoding is one a simple font may state. A value it
/// cannot encode is asked of the machine as any stood-in face's is ([`machine_set`]).
pub(crate) const FALLBACK_FONT: &str = "Helvetica";

/// The value set in [`FALLBACK_FONT`], under a resource name the stream's resources do not hold.
fn set_in_fallback(
    document: &Document,
    request: &Request,
    paragraphs: Option<&pdf_font::shaping::Paragraphs>,
) -> Result<(pdf_syntax::Name, SetIn), Owed> {
    set_in_a_standard_font(document, request, FALLBACK_FONT, paragraphs)
}

/// The value whole in a face this program chooses, where `stated`, the document's own font, has no code
/// for some of it; `None` where no face reached draws all of it (ADR 11156).
///
/// The face is asked for in the family, weight and slope the document's font has, by the routes of any
/// font this module invents: the compiled-in one, the machine's and the caller's ([`set_in`]).
fn set_in_another(
    document: &Document,
    request: &Request,
    stated: &Dictionary,
    paragraphs: Option<&pdf_font::shaping::Paragraphs>,
) -> Option<(pdf_syntax::Name, SetIn)> {
    let asked = pdf_font::substitute::Request::derive(document, stated, None);
    let standard = standard_name(asked.family, asked.bold, asked.italic);
    // not a repair: a decline — the caller keeps the document's font and says what it left out.
    let set = set_in_a_standard_font(document, request, standard, paragraphs).ok()?;
    set.1.runs.is_whole().then_some(set)
}

/// The value set in one of §9.6.2.2's fourteen, or in what stands in for it where it falls short.
///
/// The resource name is the fallback's own abbreviation where it is free and a numbered one where
/// `/DR` already defines it, because the font is written into the appearance's `/Resources` beside
/// the form's and §7.3.7 lets a dictionary hold one value under one key.
fn set_in_a_standard_font(
    document: &Document,
    request: &Request,
    standard: &str,
    paragraphs: Option<&pdf_font::shaping::Paragraphs>,
) -> Result<(pdf_syntax::Name, SetIn), Owed> {
    let fonts = document.get_key(request.resources, "Font");
    let fonts = fonts.as_dict();
    let claimed =
        |name: &pdf_syntax::Name| fonts.is_some_and(|fonts| fonts.get_by_name(name).is_some());
    let abbreviation = pdf_syntax::Name::new(&b"Helv"[..]);
    // One more candidate than the dictionary has entries, so one of them is unclaimed.
    let name = std::iter::once(abbreviation.clone())
        .chain(
            (0..=fonts.map_or(0, Dictionary::len))
                .map(|n| pdf_syntax::Name::new(format!("Helv{n}").as_bytes())),
        )
        .find(|name| !claimed(name))
        // not a repair: unreachable, since one of the candidates is unclaimed; a resource name
        // this program chose, not a value the file states.
        .unwrap_or(abbreviation);
    let dict = substituted_font(&pdf_syntax::Name::new(standard.as_bytes()));
    let set = set_in(
        document,
        request,
        &name,
        (dict, Resolution::Abbreviated, None),
        paragraphs,
    )?;
    Ok((name, set))
}

/// What [`set_in`] answers: the font dictionary, the face, the value encoded through it, how the
/// `/DA`'s name was resolved, and the refusal of the program a substitute stands in for.
struct SetIn {
    /// The dictionary the face was loaded from, whose metrics place the lines.
    dict: Dictionary,
    /// The face the value is encoded and measured with.
    font: std::sync::Arc<pdf_font::LoadedFont>,
    /// The value, encoded.
    runs: Encoded,
    /// How the `/DA`'s font name was found.
    resolution: Resolution,
    /// The font program's refusal, where [`Self::font`] is the substitute for it (ADR 3097).
    unreadable: Option<String>,
}

/// One face a rich text string's runs are set in: the font, the dictionary it came from, and the
/// vertical metrics a line is measured by.
///
/// The three steps [`set_in`] takes for a `/DA`'s font — load, refuse a vertical writing mode,
/// refuse a font no character can be turned into a code of — taken for each face
/// `crate::rich_text` chooses, so a run is refused for exactly what a value is refused for here.
pub(crate) struct Face {
    /// The font dictionary, the document's own or one this program invented.
    pub(crate) dict: Dictionary,
    /// The loaded font.
    pub(crate) font: pdf_font::LoadedFont,
    /// Table 120's `/Ascent` and `/Descent`, or the documented split.
    pub(crate) metrics: Metrics,
    /// The program's refusal, where `font` is the substitute its dictionary describes.
    pub(crate) unreadable: Option<String>,
}

impl Face {
    /// Loads a face; where its program will not read, the substitute the page draws it from, with
    /// the refusal kept in [`Self::unreadable`] for the layout to report.
    ///
    /// **The same substitution [`LayoutFonts`] makes for a plain value** (ADRs 2619, 3097, 3121):
    /// ISO 32000-2 §9.5 says a font dictionary carries "information that can be used to provide
    /// a substitute when the font program is not available", and the interpreter draws the
    /// appearance's `Tf` from that substitute, so a run is measured in the face it is drawn in.
    ///
    /// # Errors
    ///
    /// [`Owed::FontUnusable`] where the font will not load even as a substitute or cannot be
    /// addressed by character, and [`Owed::VerticalWritingMode`] where its `CMap` asks for
    /// §9.7.5.1's writing mode 1.
    pub(crate) fn load(
        document: &Document,
        dict: Dictionary,
        name: &pdf_syntax::Name,
    ) -> Result<Self, Owed> {
        Self::load_reaching(document, dict, name, None)
    }

    /// [`Self::load`] of a font of the document's for a string of `text`, drawn from the face held in
    /// reserve where that draws more of the string (ADR 10605).
    pub(crate) fn load_reaching(
        document: &Document,
        dict: Dictionary,
        name: &pdf_syntax::Name,
        reserve: Option<(&dyn ReserveFaces, &str)>,
    ) -> Result<Self, Owed> {
        let loaded = Self::load_itself(document, dict.clone(), name);
        let Some((reserve, text)) = reserve else {
            return loaded;
        };
        let drawn = |face: &Self| {
            text.chars()
                .filter(|character| face.code(*character).is_some())
                .count()
        };
        let itself = loaded.as_ref().map_or(0, drawn);
        if loaded.is_ok() && itself == text.chars().count() {
            return loaded;
        }
        let Some(font) = reserve_stand_in(document, &dict, &name.escaped(), reserve) else {
            return loaded;
        };
        match Self::around(document, dict, name, (font, None)) {
            Ok(face) if drawn(&face) > itself => Ok(face),
            _ => loaded,
        }
    }

    /// The face `dict` loads by itself, or the substitute its program's refusal leaves.
    fn load_itself(
        document: &Document,
        dict: Dictionary,
        name: &pdf_syntax::Name,
    ) -> Result<Self, Owed> {
        let label = name.escaped();
        let loaded = match pdf_font::LoadedFont::load(document, &dict, &label) {
            Ok(font) => (font, None),
            Err(refusal) => {
                pdf_font::LoadedFont::substitute_for_unreadable(document, &dict, &label, &refusal)
                    .map(|font| (font, Some(refusal.to_string())))
                    .ok_or_else(|| Owed::FontUnusable(refusal.to_string()))?
            }
        };
        Self::around(document, dict, name, loaded)
    }

    /// The face around a loaded font, or the refusal of one no line can be laid out in.
    pub(crate) fn around(
        document: &Document,
        dict: Dictionary,
        name: &pdf_syntax::Name,
        (font, unreadable): (pdf_font::LoadedFont, Option<String>),
    ) -> Result<Self, Owed> {
        if font.is_vertical() {
            return Err(Owed::VerticalWritingMode(name.clone()));
        }
        if !font.addresses_characters() {
            let label = name.escaped();
            return Err(Owed::FontUnusable(format!(
                "/{label}'s /Encoding CMap states more codes than can be inverted, so no \
                 character of the value can be turned into one (§9.7.6.2)"
            )));
        }
        let metrics = Metrics::read(document, &dict);
        Ok(Self {
            dict,
            font,
            metrics,
            unreadable,
        })
    }

    /// The code this face draws a character with, the no-break space included
    /// ([`substitutable`]).
    pub(crate) fn code(&self, character: char) -> Option<pdf_font::Code> {
        self.font
            .code_for(character)
            .or_else(|| substitutable(character, &self.font))
    }
}

/// The same value re-encoded through an invented font whose `/Differences` names what it missed.
///
/// `None` unless the second attempt reaches strictly more characters than the first, which is
/// what keeps a face without the glyph — `freetext_no_appearance.pdf`'s Arabic, which no
/// Helvetica carries — refused exactly as it was rather than traded for a different refusal.
fn named_glyphs_reach_more(
    document: &Document,
    dict: &Dictionary,
    label: &str,
    request: &Request,
    runs: &Encoded,
    paragraphs: Option<&pdf_font::shaping::Paragraphs>,
) -> Option<(Dictionary, std::sync::Arc<pdf_font::LoadedFont>, Encoded)> {
    let named = with_differences(dict, &runs.missing, LAST_FREE_CODE)?;
    // not a repair: a decline — a font this program invented that does not load leaves the
    //   first attempt's refusal as it was (this function's `None`, above).
    let reloaded = std::sync::Arc::new(pdf_font::LoadedFont::load(document, &named, label).ok()?);
    let again = encode(
        &|character| {
            reloaded
                .code_for(character)
                .or_else(|| substitutable(character, &reloaded))
        },
        request.text,
        request.asked,
        paragraphs,
    );
    (again.missing.len() < runs.missing.len()).then_some((named, reloaded, again))
}

/// The lowest code a `/Differences` array may use here.
///
/// §9.6.5.2's two Latin encodings both begin at 32 — Annex D's tables state nothing below it —
/// so the codes under it are free for an invented encoding to name glyphs at. Zero is left out
/// because a glyph at code 0 is `.notdef` by every font format's convention.
const FIRST_DIFFERENCE_CODE: u8 = 1;

/// The highest code free beside every character the base encoding draws.
const LAST_FREE_CODE: u8 = 31;

/// The same font dictionary with an `/Encoding` naming the glyphs for `missing`.
///
/// §9.6.5.1's `/Differences` is "an array of character codes and glyph names", and the names come
/// from the Adobe Glyph List through [`pdf_font::encoding::glyph_name`] — the same table
/// §9.10.2's third method reads in the other direction, so nothing is vendored for this.
///
/// The codes run to `last`, past the space's. Up to [`LAST_FREE_CODE`] none is the base encoding's; a
/// caller naming every character of the string through the array may take them all.
///
/// `None` where there is no room (more distinct characters than codes) or where the
/// AGL states no name for one of them, because a partial array would draw some of the value and
/// leave the rest silently absent — and `Owed::InventedFontFellShort` says more than that would.
fn with_differences(dict: &Dictionary, missing: &str, last: u8) -> Option<Dictionary> {
    let mut differences = Vec::new();
    let mut codes = (FIRST_DIFFERENCE_CODE..=last).filter(|code| *code != b' ');
    for character in missing.chars() {
        let code = codes.next()?;
        let name = pdf_font::encoding::glyph_name(character)?;
        // One `code name` pair each rather than one run: §9.6.5.1 reads a number as the code the
        // names after it start at, so consecutive pairs are equivalent and this is the form that
        // stays right if a name is ever dropped from the middle.
        differences.push(Object::Integer(i64::from(code)));
        differences.push(Object::Name(pdf_syntax::Name::new(name.into_bytes())));
    }
    let mut encoding = Dictionary::new();
    encoding.insert(
        pdf_syntax::Name::new(b"Type".to_vec()),
        Object::Name(pdf_syntax::Name::new(b"Encoding".to_vec())),
    );
    encoding.insert(
        pdf_syntax::Name::new(b"Differences".to_vec()),
        Object::Array(differences.into()),
    );
    let mut out = dict.clone();
    out.insert(
        pdf_syntax::Name::new(b"Encoding".to_vec()),
        Object::Dictionary(encoding),
    );
    Some(out)
}

/// A font dictionary standing in for one Table 224's `/DR` does not define.
///
/// §12.7.4.3 requires the document to define it — "\[t]he specified font value shall match a
/// resource name in the Font entry of the default resource dictionary" — and six corpus
/// documents do not, five of them naming `/Helv`. Refusing them drew **nothing**: a free text
/// annotation's text is the whole of its appearance, so `freetext_no_appearance.pdf` came out
/// as an empty page. That is ADR 0106's rule: an optional detail must not erase what the clause
/// requires, and here what the clause requires is the value on the page.
///
/// **The resource name is passed on as the base font name, and that is a hint rather than a
/// derivation.** A resource name is arbitrary — `/F1` as often as `/Helv` — so nothing here
/// claims it names a typeface. It is handed to `pdf_font`'s substitution because that is where
/// a name is *ranked* against the other evidence (ADR 0086) and where a name it does not
/// recognise costs nothing: `/F1` matches no family and falls through to the default, which is
/// the same answer as passing no name at all. What is never done is silence — the report says
/// which name `/DR` failed to define, so the page says the document is malformed while still
/// showing what the document says.
pub(crate) fn substituted_font(name: &pdf_syntax::Name) -> Dictionary {
    let entry =
        |key: &[u8], value: pdf_syntax::Name| (pdf_syntax::Name::new(key), Object::Name(value));
    let mut dict = Dictionary::new();
    for (key, value) in [
        entry(b"Type", pdf_syntax::Name::new(&b"Font"[..])),
        entry(b"Subtype", pdf_syntax::Name::new(&b"Type1"[..])),
        // The `/DA`'s own bytes, not a text form of them: this dictionary is a font object like
        // any other and §9.6.2.1's `/BaseFont` is a name, so what a stand-in is named after is
        // what the document wrote.
        entry(b"BaseFont", name.clone()),
    ] {
        dict.insert(key, value);
    }
    dict
}

/// The value set in a face from this machine, where the compiled-in ones cannot draw it.
///
/// The face is [`pdf_font::substitute::installed_covering_embeddable`]'s answer for every
/// character the shaped value displays, asked in the family the stand-in's name implies, and the
/// font is the composite one [`machine_font`] writes around it. **Only a face this program may
/// write is offered**: what is laid out here is what a save writes, and a face whose licence
/// forbids embedding it would draw on this screen and leave the saved annotation or field without
/// its appearance — so it is passed over for the next face, and where none of the machine's
/// covering faces may be written the value keeps the refusal the compiled-in faces gave it, on
/// this screen as in the file (ADR 2548). `None` where a letter has no presentation
/// form to ask for, where the machine offers no face covering the rest, or where the face does
/// not load — each of which leaves the refusal the caller already had, whole.
fn machine_set(
    document: &Document,
    stood_in: &Dictionary,
    label: &str,
    request: &Request,
    paragraphs: Option<&pdf_font::shaping::Paragraphs>,
) -> Option<(Dictionary, std::sync::Arc<pdf_font::LoadedFont>, Encoded)> {
    let glyphs = pdf_font::shaping::displayed_characters(request.text, paragraphs)?;
    let wanted: Vec<char> = glyphs.keys().copied().collect();
    let mut asked = pdf_font::substitute::Request::derive(document, stood_in, None);
    // The machine is being asked because the standard font cannot answer, so the question is
    // not the standard font's any more.
    asked.standard = false;
    let program = pdf_font::substitute::installed_covering_embeddable(asked, &wanted)?;
    let (dict, by_character) = machine_font(&program, &glyphs)?;
    // not a repair: the dictionary is this program's own, built for an installed font; a failed
    //   load gives up this route, no value is substituted.
    let font = std::sync::Arc::new(pdf_font::LoadedFont::load(document, &dict, label).ok()?);
    let identity = pdf_font::cmap::CMap::identity();
    let again = encode(
        &|character| {
            by_character
                .get(&character)
                .map(|glyph| identity.next_code(&glyph.to_be_bytes()))
        },
        request.text,
        request.asked,
        paragraphs,
    );
    (again.missing.is_empty() && again.unformed.is_empty()).then_some((dict, font, again))
}

/// The value set in a face the caller holds in reserve, where neither the document's font nor this
/// machine draws it whole; `None` where that face does not either (ADR 10605).
///
/// **The document's own font keeps its codes**: its dictionary is what the stream names, and the face
/// only stands in for the program it does not embed. A font this module invented is given the codes
/// the value needs ([`reserve_font`]).
fn reserve_set(
    document: &Document,
    dict: &Dictionary,
    label: &str,
    request: &Request,
    resolution: Resolution,
    paragraphs: Option<&pdf_font::shaping::Paragraphs>,
) -> Option<(Dictionary, std::sync::Arc<pdf_font::LoadedFont>, Encoded)> {
    let reserve = request.fonts.reserve()?;
    let (dict, font) = if resolution == Resolution::Named {
        let font = reserve_stand_in(document, dict, label, reserve)?;
        (dict.clone(), font)
    } else {
        reserve_font(document, dict, label, (reserve, request.text))?
    };
    if font.is_vertical() || !font.addresses_characters() {
        return None;
    }
    let runs = encode(
        &|character| {
            font.code_for(character)
                .or_else(|| substitutable(character, &font))
        },
        request.text,
        request.asked,
        paragraphs,
    );
    runs.missing
        .is_empty()
        .then(|| (dict, std::sync::Arc::new(font), runs))
}

/// The document's font `dict`, drawn from the face `reserve` holds for its family and style.
fn reserve_stand_in(
    document: &Document,
    dict: &Dictionary,
    label: &str,
    reserve: &dyn ReserveFaces,
) -> Option<pdf_font::LoadedFont> {
    let face = reserve.face(pdf_font::substitute::Request::derive(document, dict, None))?;
    // not a repair: a decline — the refusal the caller holds is the one said.
    pdf_font::LoadedFont::load_standing_in(document, dict, label, &face).ok()
}

/// The one of §9.6.2.2's fourteen in the family, weight and slope of `stated`, a font of the
/// document's, with a code for each character of `missing`; `None` where they cannot all be named.
pub(crate) fn standard_font(
    document: &Document,
    stated: &Dictionary,
    missing: &str,
) -> Option<Dictionary> {
    let asked = pdf_font::substitute::Request::derive(document, stated, None);
    let name = standard_name(asked.family, asked.bold, asked.italic);
    let dict = substituted_font(&pdf_syntax::Name::new(name.as_bytes()));
    with_differences(&dict, missing, LAST_FREE_CODE)
}

/// Which of §9.6.2.2's fourteen has this family, weight and slope.
const fn standard_name(
    family: pdf_font::substitute::Family,
    bold: bool,
    italic: bool,
) -> &'static str {
    use pdf_font::substitute::Family;
    match (family, bold, italic) {
        (Family::SansSerif, false, false) => "Helvetica",
        (Family::SansSerif, true, false) => "Helvetica-Bold",
        (Family::SansSerif, false, true) => "Helvetica-Oblique",
        (Family::SansSerif, true, true) => "Helvetica-BoldOblique",
        (Family::Monospace, false, false) => "Courier",
        (Family::Monospace, true, false) => "Courier-Bold",
        (Family::Monospace, false, true) => "Courier-Oblique",
        (Family::Monospace, true, true) => "Courier-BoldOblique",
        (_, false, false) => "Times-Roman",
        (_, true, false) => "Times-Bold",
        (_, false, true) => "Times-Italic",
        (_, true, true) => "Times-BoldItalic",
    }
}

/// A font around a face of `reserve` with a code for every character of `text`, in the family
/// `stood_in` asks for or, where none is held there, the serif one of the same weight and slope.
///
/// The dictionary names one of §9.6.2.2's fourteen and embeds nothing, as every font this module
/// invents does: whoever writes it into a file that has to carry its fonts embeds the face it holds.
/// The serif stands in for a sans because a value in a neighbouring design is read and an absent one is
/// not; the standard states no preference.
pub(crate) fn reserve_font(
    document: &Document,
    stood_in: &Dictionary,
    label: &str,
    (reserve, text): (&dyn ReserveFaces, &str),
) -> Option<(Dictionary, pdf_font::LoadedFont)> {
    use pdf_font::substitute::{Family, Request};
    let asked = Request::derive(document, stood_in, None);
    let (family, face) = [asked.family, Family::Serif]
        .into_iter()
        .find_map(|family| Some((family, reserve.face(Request { family, ..asked })?)))?;
    let name = standard_name(family, asked.bold, asked.italic);
    let dict = substituted_font(&pdf_syntax::Name::new(name.as_bytes()));
    // The space keeps code 32, which §9.3.3 makes the one word spacing applies to.
    let mut shown: Vec<char> = text
        .chars()
        .filter(|character| !character.is_control() && !matches!(character, ' ' | '\u{A0}'))
        .collect();
    shown.sort_unstable();
    shown.dedup();
    let shown: String = shown.into_iter().collect();
    let mut dict = with_differences(&dict, &shown, u8::MAX)?;
    // not a repair: a decline — the font is this program's own.
    let font = pdf_font::LoadedFont::load_standing_in(document, &dict, label, &face).ok()?;
    // The published metrics of the fourteen state no width for a letter outside the Latin set, so the
    // dictionary states what the value is laid out by (§9.6.2.1): a file carrying it then holds the
    // layout, and no reader has to choose one.
    let last = u8::try_from(shown.chars().count()).unwrap_or(u8::MAX);
    let last = last.saturating_add(1).max(b' ');
    let widths = (FIRST_DIFFERENCE_CODE..=last)
        .map(|code| {
            let advance: f32 = font
                .decode(&[code])
                .into_iter()
                .map(|code| font.advance(code))
                .sum();
            Object::Real(f64::from(advance * 1000.0))
        })
        .collect::<Vec<_>>();
    for (key, value) in [
        (
            &b"FirstChar"[..],
            Object::Integer(i64::from(FIRST_DIFFERENCE_CODE)),
        ),
        (b"LastChar", Object::Integer(i64::from(last))),
        (b"Widths", Object::Array(widths.into())),
    ] {
        dict.insert(pdf_syntax::Name::new(key), value);
    }
    // not a repair: a decline — the font is this program's own.
    let font = pdf_font::LoadedFont::load_standing_in(document, &dict, label, &face).ok()?;
    Some((dict, font))
}

/// How many sets of characters [`machine_faces_for`] asks the machine about, where no one face
/// covers them all: each first question of a set reads the font catalogue, so the search is
/// bounded, and a string mixing more scripts than this keeps the refusal it had.
const MACHINE_SETS: usize = 8;

/// Which set [`machine_faces_for`] asks a character in: the CJK ideographs, kana and full-width
/// forms together, Hangul together, and otherwise the character's 256-code-point block, which
/// keeps the alphabets below U+2000 — Greek, Cyrillic, Hebrew, Arabic and the rest — apart. A
/// grouping of the question, not a claim about scripts: a face that covers a set is asked once
/// for all of it.
fn machine_set_of(character: char) -> u32 {
    let code = u32::from(character);
    match code {
        0x1100..=0x11FF | 0x3130..=0x318F | 0xAC00..=0xD7AF => 0x1_0001,
        0x2E80..=0x9FFF | 0xF900..=0xFAFF | 0xFF00..=0xFFEF => 0x1_0000,
        _ => code >> 8,
    }
}

/// Fonts around faces from this machine covering `missing`, for a rich text string's runs.
///
/// [`machine_set`]'s question asked for the characters no run's face draws rather than for a whole
/// value, under its rule that only a face this program may write is offered: each face is
/// [`pdf_font::substitute::installed_covering_embeddable`]'s answer, in the family the
/// stood-in face's name implies, for the missing characters and every form `text` displays them
/// in, and each font is [`machine_font`]'s. One face where one covers them all; otherwise one per
/// [`machine_set_of`] set, since a string may mix scripts no one face holds — a Hebrew list tag
/// beside a Japanese one. Empty where the machine offers nothing for any set.
pub(crate) fn machine_faces_for(
    document: &Document,
    stood_in: &Dictionary,
    text: &str,
    missing: &str,
) -> Vec<Dictionary> {
    let mut glyphs: BTreeMap<char, String> = missing
        .chars()
        .map(|character| (character, character.to_string()))
        .collect();
    if let Some(displayed) = pdf_font::shaping::displayed_characters(text, None) {
        for (shown, meaning) in displayed {
            if meaning.chars().any(|stored| missing.contains(stored)) {
                glyphs.entry(shown).or_insert(meaning);
            }
        }
    }
    let wanted: Vec<char> = glyphs.keys().copied().collect();
    let mut asked = pdf_font::substitute::Request::derive(document, stood_in, None);
    asked.standard = false;
    if let Some(program) = pdf_font::substitute::installed_covering_embeddable(asked, &wanted) {
        return machine_font(&program, &glyphs)
            .map(|(dict, _)| dict)
            .into_iter()
            .collect();
    }
    let mut sets: BTreeMap<u32, BTreeMap<char, String>> = BTreeMap::new();
    for (shown, meaning) in glyphs {
        sets.entry(machine_set_of(shown))
            .or_default()
            .insert(shown, meaning);
    }
    if sets.len() > MACHINE_SETS {
        return Vec::new();
    }
    sets.values()
        .filter_map(|set| {
            let wanted: Vec<char> = set.keys().copied().collect();
            let program = pdf_font::substitute::installed_covering_embeddable(asked, &wanted)?;
            machine_font(&program, set).map(|(dict, _)| dict)
        })
        .collect()
}

/// A `Type0` font around a machine face: the face's glyph indices as its CIDs, and each displayed
/// character's glyph.
///
/// `/Identity-H` makes a two-byte code the CID (Table 116). The descendant is the `CIDFont` Table
/// 124 puts the program under. A `glyf` face is a `CIDFontType2` under `/FontFile2`, and
/// `/CIDToGIDMap /Identity` makes the CID the glyph index (Table 115). A `CFF ` face is a
/// `CIDFontType0` under `/FontFile3` with Table 125's `/Subtype /OpenType`, and has no
/// `/CIDToGIDMap`, which Table 117 states "for Type 2 `CIDFonts`" only. §9.7.4.2 then reaches the
/// glyph by the CID directly for a name-keyed program, and through the charset for a CID-keyed
/// one. So a CID-keyed face whose charset gives a displayed glyph another CID is not used, and
/// the value keeps the refusal it had (ADR 1450). `/W` states each glyph's advance — §9.7.4.3 makes that
/// array, and not the program, what the interpreter advances by, so it is read from the face's
/// own metrics rather than left to `/DW`. `/ToUnicode` maps each code to the characters it was
/// set for, the stored ones, which is §9.10.2's first method.
pub(crate) fn machine_font(
    program: &std::sync::Arc<[u8]>,
    glyphs: &BTreeMap<char, String>,
) -> Option<(Dictionary, BTreeMap<char, u16>)> {
    use pdf_font::shaping::face;
    let key = |value: &[u8]| pdf_syntax::Name::new(value.to_vec());
    let name = |value: &[u8]| Object::Name(pdf_syntax::Name::new(value.to_vec()));
    let number = |value: f32| Object::Real(f64::from(value));
    let metrics = face::metrics(program)?;
    let cff = pdf_font::embed::has_cff_outlines(program);

    let mut by_character = BTreeMap::new();
    let mut widths: BTreeMap<u16, f32> = BTreeMap::new();
    let mut meanings: BTreeMap<u16, &str> = BTreeMap::new();
    for (character, meaning) in glyphs {
        let (glyph, advance) = face::glyph(program, *character)?;
        by_character.insert(*character, glyph);
        widths.insert(glyph, advance);
        meanings.entry(glyph).or_insert(meaning.as_str());
    }
    if !pdf_font::embed::glyph_indices_reach(program, &widths.keys().copied().collect()) {
        return None;
    }

    let mut descriptor = Dictionary::new();
    descriptor.insert(key(b"Type"), name(b"FontDescriptor"));
    descriptor.insert(key(b"FontName"), name(MACHINE_FACE));
    // Table 121's bit 3, Symbolic: §9.8.2 sets it for a face with glyphs outside the Standard
    // Latin character set, which is every face this is asked for.
    descriptor.insert(key(b"Flags"), Object::Integer(4));
    descriptor.insert(
        key(b"FontBBox"),
        Object::Array(metrics.bounding_box.map(number).to_vec().into()),
    );
    descriptor.insert(key(b"ItalicAngle"), Object::Integer(0));
    descriptor.insert(key(b"Ascent"), number(metrics.ascent));
    descriptor.insert(key(b"Descent"), number(metrics.descent));
    descriptor.insert(key(b"CapHeight"), number(metrics.ascent));
    descriptor.insert(key(b"StemV"), Object::Integer(0));
    if cff {
        let mut file = Dictionary::new();
        file.insert(key(b"Subtype"), name(b"OpenType"));
        descriptor.insert(key(b"FontFile3"), stream(file, program.clone().into()));
    } else {
        descriptor.insert(
            key(b"FontFile2"),
            stream(Dictionary::new(), program.clone().into()),
        );
    }

    let mut system = Dictionary::new();
    system.insert(key(b"Registry"), Object::String(b"Adobe".as_slice().into()));
    system.insert(
        key(b"Ordering"),
        Object::String(b"Identity".as_slice().into()),
    );
    system.insert(key(b"Supplement"), Object::Integer(0));

    let mut w = Vec::with_capacity(widths.len().saturating_mul(2));
    for (glyph, advance) in &widths {
        w.push(Object::Integer(i64::from(*glyph)));
        w.push(Object::Array(vec![number(*advance)].into()));
    }
    let mut descendant = Dictionary::new();
    descendant.insert(key(b"Type"), name(b"Font"));
    descendant.insert(
        key(b"Subtype"),
        name(if cff {
            b"CIDFontType0"
        } else {
            b"CIDFontType2"
        }),
    );
    descendant.insert(key(b"BaseFont"), name(MACHINE_FACE));
    descendant.insert(key(b"CIDSystemInfo"), Object::Dictionary(system));
    descendant.insert(key(b"FontDescriptor"), Object::Dictionary(descriptor));
    descendant.insert(key(b"W"), Object::Array(w.into()));
    if !cff {
        descendant.insert(key(b"CIDToGIDMap"), name(b"Identity"));
    }

    let mut font = Dictionary::new();
    font.insert(key(b"Type"), name(b"Font"));
    font.insert(key(b"Subtype"), name(b"Type0"));
    font.insert(key(b"BaseFont"), name(MACHINE_FACE));
    font.insert(key(b"Encoding"), name(b"Identity-H"));
    font.insert(
        key(b"DescendantFonts"),
        Object::Array(vec![Object::Dictionary(descendant)].into()),
    );
    font.insert(
        key(b"ToUnicode"),
        stream(Dictionary::new(), to_unicode(&meanings).into_bytes().into()),
    );
    Some((font, by_character))
}

/// The `/BaseFont` of a font [`machine_font`] writes: a name for the reports, since the program
/// is embedded and nothing looks the name up.
const MACHINE_FACE: &[u8] = b"VariableTextMachineFace";

/// The resources of a constructed appearance, with every font [`machine_font`] wrote made into
/// one a file may hold (ADR 1425).
///
/// What drawing needs and what a file needs differ in two ways, and each is answered here
/// rather than in the drawing path, which stays as it is:
///
/// - **The program is subset** to the glyphs `/W` states — which are every glyph the value
///   displays, since [`machine_font`] states each one's advance — by
///   [`pdf_font::embed::for_embedding`], §9.9.2's six-letter tag in `/BaseFont` and `/FontName`.
///   The CIDs the content stream shows stay the face's glyph indices, so the stream is the one
///   drawn; where the subset renumbered them, `/CIDToGIDMap` is Table 115's stream, "the glyph
///   index for a particular CID value c shall be a 2-byte value stored in bytes 2 × 𝑐 and 2 × 𝑐 +
///   1", which §9.7.4.2 requires wherever the program is embedded.
/// - **The face's licence is asked**: a face whose `OS/2` `fsType` forbids embedding is not
///   written, and the sentence returned is what the caller reports as owed. [`machine_set`] and
///   [`machine_faces_for`] offer no such face (ADR 2548), so a layout of this module never reaches
///   the refusal; it stays as the writer's own check on resources it is handed. That is the font
///   vendor's condition, which §9.9.1 names — "\[o]ne of the conditions may be that the font
///   program cannot be embedded, in which case it should not be incorporated into a PDF file" —
///   and not a restriction the document asserts over its reader, so no reader's level reaches it.
///
/// The streams are still held directly in the dictionaries; a writer gives each a number of its
/// own, which §7.3.8.1 requires of a file ("\[a]ll streams shall be indirect objects") — the
/// incremental update's [`crate::view`] and the archive conversion each do that for every stream
/// they write. Resources with no machine face come back unchanged.
///
/// Every subset is named against the subsets `names` has seen and the names `document` already
/// states, which is the call a writer of a whole file makes, once per appearance stream it
/// writes, with one [`SubsetNames`] for the file; [`SubsetNames`] says why.
///
/// # Errors
///
/// The sentence naming why the face cannot be written — its licence, a program with neither `glyf`
/// nor `CFF ` outlines, or a CID-keyed `CFF ` program whose CIDs are not its glyph indices.
pub(crate) fn for_a_file_in(
    document: &Document,
    resources: &Dictionary,
    names: &mut SubsetNames,
) -> Result<Dictionary, String> {
    in_one_file(resources, names, Some(document))
}

/// [`for_a_file_in`] for one resource dictionary alone, with no file beside it: the form the
/// owner's audit test drives (`variable_text_subset_audit.rs`).
#[cfg(test)]
fn for_a_file(resources: &Dictionary) -> Result<Dictionary, String> {
    in_one_file(resources, &mut SubsetNames::default(), None)
}

/// The subset names one written PDF file holds, so that two different subsets never share one.
///
/// ISO 32000-2 §9.9.2:
///
/// > The tag shall consist of exactly six uppercase letters; the choice of letters is
/// > arbitrary, but different subsets of the same font in the same PDF file shall have different
/// > tags.
///
/// "In the same PDF file" reaches past one appearance stream: a save that writes three widgets'
/// appearances writes three resource dictionaries into one file, and a tag is a digest of the
/// program and the glyphs kept, so two different subsets can digest alike in two streams as
/// readily as in one. So one registry is held for the whole of a file's writing, and each subset
/// is named against every one written before it (ADR 2832).
///
/// **The names the file already states are taken as well**, because an incremental update
/// (§7.5.6) appends to a file that keeps every font it held: a subset written now under a name an
/// earlier subset of the same face carries would be two different subsets under one tag in one
/// file. A name the file states is never compared for contents — it is passed over whatever it
/// holds, since §9.9.2 forbids one tag for two subsets and asks nothing of one subset under two
/// tags. The file's names are the objects its cross-reference information names, read the first
/// time a save writes a subset and not before, so a save that writes none costs nothing more.
#[derive(Debug, Default, Clone)]
pub struct SubsetNames {
    /// Each subset written into the file, under the name it was written with.
    written: BTreeMap<Vec<u8>, Dictionary>,
    /// Every subset-tagged font name the document being written stated before this write, once
    /// read; `None` until a subset needs them, and empty where no document is beside the write.
    stated: Option<BTreeSet<Vec<u8>>>,
    /// Each stream of an imported appearance named so far, by the address of the one it was made
    /// of, which is held beside it and so stays that stream's: the widgets of one field share one
    /// stream, and share the one it becomes (ADR 10226).
    imported: BTreeMap<usize, [std::sync::Arc<pdf_syntax::Stream>; 2]>,
    /// The faces the file's appearances are laid out in where no other draws a value.
    reserve: Option<std::sync::Arc<dyn ReserveFaces>>,
    /// Whether a value is written whole or not at all ([`Self::setting_whole`]).
    sets_whole: bool,
}

impl SubsetNames {
    /// The same record, for a writer that holds faces of its own: every appearance constructed under it
    /// asks them last, and a font drawn from one is written naming it and embedding nothing, which the
    /// writer owes the file (ADR 10605).
    #[must_use]
    pub fn reserving(self, reserve: Option<std::sync::Arc<dyn ReserveFaces>>) -> Self {
        Self { reserve, ..self }
    }

    /// The same record, for a writer that may not hold part of a value: one the `/DA`'s font has no
    /// codes for is set in another face, which [`crate::appearance::Written::stood_in`] says.
    #[must_use]
    pub fn setting_whole(self) -> Self {
        Self {
            sets_whole: true,
            ..self
        }
    }

    /// No font loaded yet, for the layouts of one appearance of the file.
    pub(crate) fn fonts<'d>(&self, document: &'d Document) -> LayoutFonts<'d> {
        LayoutFonts::new(document)
            .reserving(self.reserve.clone())
            .setting_whole(self.sets_whole)
    }

    /// The name a subset written by another writer of the same file goes under: `name` itself,
    /// or the next tag after it that no other subset in the file carries, recorded as taken.
    ///
    /// For a writer that holds a program rather than a font dictionary this module built — the
    /// archive conversion's embedding of a face (ADR 2838). The program's bytes are the subset's
    /// identity: the same bytes under the same name keep it, and any other subset under that
    /// name, one of this module's dictionaries included, moves this one to the next tag. A name
    /// without §9.9.2's tag is no subset's, and is returned as it is.
    ///
    /// The record keeps the program for that comparison, so it costs the subsets' own size for as
    /// long as the file is being written.
    pub fn name_program(&mut self, document: &Document, name: &str, program: &[u8]) -> String {
        let mut subset = Dictionary::new();
        subset.insert(
            pdf_syntax::Name::new(&b"BaseFont"[..]),
            Object::Name(pdf_syntax::Name::new(name.as_bytes())),
        );
        subset.insert(
            pdf_syntax::Name::new(&b"FontFile"[..]),
            Object::String(program.into()),
        );
        self.name(&mut subset, Some(document));
        subset_name(&subset).map_or_else(
            || name.to_owned(),
            |named| String::from_utf8_lossy(&named).into_owned(),
        )
    }

    /// The name `subset` is written under: its own, or the next tag after it that no other
    /// subset in the file carries ([`retag`]), which is recorded as taken.
    ///
    /// A subset is known by every tagged name it states — a Type 0 font's own `/BaseFont`, its
    /// `CIDFont`'s and its descriptor's `/FontName` — because §9.9.2 names "the value of the
    /// font's `BaseFont` entry and the font descriptor's `FontName` entry", and Table 119 lets a Type 0
    /// font's `/BaseFont` carry a `CMap`'s name after the `CIDFont`'s, so its own name alone would
    /// miss a `CIDFont` of the same subset name elsewhere in the file. Each taken name it meets
    /// moves it one tag on, and each tag it moves to is one it has not held, so the names already
    /// taken bound the steps.
    pub(crate) fn name(&mut self, subset: &mut Dictionary, document: Option<&Document>) {
        // A subset with no document behind it is a machine font this module wrote, whose program
        // is its own; one the file states is decoded under the file's limits.
        let limits = document.map_or_else(pdf_syntax::Limits::default, Document::limits);
        let stated = self
            .stated
            .get_or_insert_with(|| document.map_or_default(stated_subset_names));
        let mut steps = self
            .written
            .len()
            .saturating_add(stated.len())
            .saturating_add(1);
        loop {
            let names = tagged_names(subset);
            let taken = names.iter().any(|name| match self.written.get(name) {
                Some(earlier) => earlier != subset,
                None => stated.contains(name),
            });
            if !taken || steps == 0 {
                for name in names {
                    self.written.insert(name, subset.clone());
                }
                return;
            }
            steps = steps.saturating_sub(1);
            retag(subset, limits);
        }
    }
}

/// How deep [`stated_subset_names`] follows direct dictionaries and arrays inside one object: a
/// font's names sit at most at a resource dictionary's `/Font`, a Type 0 font's
/// `/DescendantFonts` and a descriptor, and a bound keeps a hostile nesting from costing more.
const NAME_SEARCH_DEPTH: usize = 12;

/// Every `/BaseFont` and `/FontName` the document's objects state that carries §9.9.2's tag:
/// "exactly six uppercase letters" and a plus sign.
///
/// Read over the objects the cross-reference information names, each once, direct values
/// followed to [`NAME_SEARCH_DEPTH`]; references are not followed, since the object they name is
/// read in its own turn.
fn stated_subset_names(document: &Document) -> BTreeSet<Vec<u8>> {
    fn visit(object: &Object, depth: usize, names: &mut BTreeSet<Vec<u8>>) {
        let Some(depth) = depth.checked_sub(1) else {
            return;
        };
        let dict = match object {
            Object::Dictionary(dict) => dict,
            Object::Stream(stream) => &stream.dict,
            Object::Array(items) => {
                for item in items.iter() {
                    visit(item, depth, names);
                }
                return;
            }
            _ => return,
        };
        for (key, value) in dict.iter() {
            let a_font_name = matches!(key.as_bytes(), b"BaseFont" | b"FontName");
            match value.as_name() {
                Some(name) if a_font_name && is_subset_tagged(name.as_bytes()) => {
                    names.insert(name.as_bytes().to_vec());
                }
                _ => visit(value, depth, names),
            }
        }
    }
    let mut names = BTreeSet::new();
    for number in document.xref().object_numbers() {
        visit(
            &document.get(document.defined_id(number)),
            NAME_SEARCH_DEPTH,
            &mut names,
        );
    }
    names
}

/// Whether a font name begins with §9.9.2's tag: "exactly six uppercase letters" followed by a
/// plus sign.
fn is_subset_tagged(name: &[u8]) -> bool {
    name.get(6) == Some(&b'+') && name.iter().take(6).all(u8::is_ascii_uppercase)
}

/// [`for_a_file_in`]: every machine font in `resources` rewritten for a file,
/// each named through `names`.
fn in_one_file(
    resources: &Dictionary,
    names: &mut SubsetNames,
    document: Option<&Document>,
) -> Result<Dictionary, String> {
    let Some(fonts) = resources.get("Font").and_then(Object::as_dict) else {
        return Ok(resources.clone());
    };
    let mut written = fonts.clone();
    for (key, font) in fonts.iter() {
        let Some(font) = font.as_dict().filter(|font| is_machine_font(font)) else {
            continue;
        };
        let mut subset = machine_font_for_a_file(font)?;
        names.name(&mut subset, document);
        written.insert(key.clone(), Object::Dictionary(subset));
    }
    let mut out = resources.clone();
    out.insert(
        pdf_syntax::Name::new(b"Font".to_vec()),
        Object::Dictionary(written),
    );
    Ok(out)
}

/// A written font's `/BaseFont`, where it is a subset's: six letters, a plus sign and a face.
fn subset_name(font: &Dictionary) -> Option<Vec<u8>> {
    let name = font.get("BaseFont").and_then(Object::as_name)?.as_bytes();
    (name.get(6) == Some(&b'+')).then(|| name.to_vec())
}

/// Every name carrying §9.9.2's tag that a font states for itself: its `/BaseFont`, its
/// descriptor's `/FontName`, and the same two of each of a Type 0 font's descendants.
fn tagged_names(font: &Dictionary) -> BTreeSet<Vec<u8>> {
    let mut names = BTreeSet::new();
    each_named(font, &mut |name| {
        if is_subset_tagged(name) {
            names.insert(name.to_vec());
        }
    });
    names
}

/// Calls `visit` with every font name `font` states — `/BaseFont`, the descriptor's
/// `/FontName`, and a Type 0 font's descendants' two — held directly, as a written font holds them.
fn each_named(font: &Dictionary, visit: &mut impl FnMut(&[u8])) {
    for (key, value) in font.iter() {
        match (key.as_bytes(), value) {
            (b"BaseFont" | b"FontName", Object::Name(name)) => visit(name.as_bytes()),
            (b"FontDescriptor", Object::Dictionary(inner)) => each_named(inner, visit),
            (b"DescendantFonts", Object::Array(items)) => {
                for inner in items.iter().filter_map(Object::as_dict) {
                    each_named(inner, visit);
                }
            }
            _ => {}
        }
    }
}

/// Gives a written subset the next tag, wherever its name is stated.
///
/// ISO 32000-2 §9.9.2:
///
/// > The tag shall consist of exactly six uppercase letters; the choice of letters is
/// > arbitrary, but different subsets of the same font in the same PDF file shall have different
/// > tags.
///
/// The letters of the first tagged name the font states are read as a number in base
/// twenty-six and one is added, wrapping from `ZZZZZZ` to `AAAAAA`, so the result is still six
/// uppercase letters and the same resources always come out with the same names. Every tagged
/// name the font states takes the new tag, each keeping what follows its plus sign: the Type 0
/// font's `/BaseFont`, which Table 119 lets carry a `CMap`'s name after the `CIDFont`'s, each
/// `CIDFont`'s `/BaseFont` and each descriptor's `/FontName`, which §9.9.2 requires to agree.
///
/// The name lives in the program as well where the format states it there — Table 117's
/// `/BaseFont` for a Type 0 `CIDFont` "shall be the value of the `CIDFontName` entry in the
/// `CIDFont` program" — so each embedded program is restated through [`pdf_font::subset_tag`], which
/// writes the new letters over the old in place.
fn retag(font: &mut Dictionary, limits: pdf_syntax::Limits) {
    let Some(first) = tagged_names(font).into_iter().next() else {
        return;
    };
    let mut to = [0u8; 6];
    to.copy_from_slice(first.get(..6).unwrap_or(b"AAAAAA"));
    for letter in to.iter_mut().rev() {
        if *letter == b'Z' {
            *letter = b'A';
        } else {
            *letter = letter.saturating_add(1);
            break;
        }
    }
    retagged_dictionary(font, to, limits);
}

/// [`retag`]'s rewriting of one font, descriptor or `CIDFont` dictionary: each tagged name
/// given the tag `to`, and each program it holds restated under it.
fn retagged_dictionary(dict: &mut Dictionary, to: [u8; 6], limits: pdf_syntax::Limits) {
    let entries: Vec<(pdf_syntax::Name, Object)> = dict
        .iter()
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect();
    for (key, value) in entries {
        let rewritten = match (key.as_bytes(), value) {
            (b"BaseFont" | b"FontName", Object::Name(name))
                if is_subset_tagged(name.as_bytes()) =>
            {
                let mut renamed = name.as_bytes().to_vec();
                if let Some(tag) = renamed.get_mut(..6) {
                    tag.copy_from_slice(&to);
                }
                Object::Name(pdf_syntax::Name::new(renamed))
            }
            (b"FontDescriptor", Object::Dictionary(mut inner)) => {
                let from = inner
                    .get("FontName")
                    .and_then(Object::as_name)
                    .filter(|name| is_subset_tagged(name.as_bytes()))
                    .and_then(|name| <[u8; 6]>::try_from(name.as_bytes().get(..6)?).ok());
                if let Some(from) = from {
                    retag_programs(&mut inner, from, to, limits);
                }
                retagged_dictionary(&mut inner, to, limits);
                Object::Dictionary(inner)
            }
            (b"DescendantFonts", Object::Array(items)) => Object::Array(
                items
                    .iter()
                    .cloned()
                    .map(|item| match item {
                        Object::Dictionary(mut inner) => {
                            retagged_dictionary(&mut inner, to, limits);
                            Object::Dictionary(inner)
                        }
                        other => other,
                    })
                    .collect(),
            ),
            _ => continue,
        };
        dict.insert(key, rewritten);
    }
}

/// Each of Table 124's programs a descriptor holds directly, restated with the tag `from` moved
/// to `to` wherever the program states it ([`pdf_font::subset_tag::retagged`]).
///
/// The program is decoded through its own `/Filter` chain and written back under `FlateDecode`
/// alone; a program that does not decode, or that never states the tag, is kept as it is, since
/// a name a reader cannot reach in it is no name the program states.
fn retag_programs(
    descriptor: &mut Dictionary,
    from: [u8; 6],
    to: [u8; 6],
    limits: pdf_syntax::Limits,
) {
    use pdf_font::subset_tag::ProgramFormat;
    for key in [&b"FontFile"[..], b"FontFile2", b"FontFile3"] {
        let key = std::str::from_utf8(key).unwrap_or_default();
        let Some(Object::Stream(program)) = descriptor.get(key) else {
            continue;
        };
        let format = match key {
            "FontFile" => ProgramFormat::Type1,
            "FontFile2" => ProgramFormat::TrueType,
            _ if program
                .dict
                .get("Subtype")
                .and_then(Object::as_name)
                .is_some_and(|subtype| subtype.as_bytes() == b"OpenType") =>
            {
                ProgramFormat::OpenType
            }
            _ => ProgramFormat::Compact,
        };
        let Some(decoded) = decoded_program(program, limits) else {
            continue;
        };
        let Some(moved) = pdf_font::subset_tag::retagged(&decoded, format, from, to) else {
            continue;
        };
        let mut dict = program.dict.clone();
        dict.remove("Filter");
        dict.remove("DecodeParms");
        let restated = deflated(dict, &moved);
        descriptor.insert(pdf_syntax::Name::new(key.as_bytes().to_vec()), restated);
    }
}

/// A program stream's bytes through its own `/Filter` chain, each stage with its `/DecodeParms`,
/// the chain under one budget of `limits` (ADR 3949), which are the document's own: a host that
/// opened the file under tighter limits has them hold here as on every other route (review 2307
/// S15, ADR 3951).
fn decoded_program(program: &pdf_syntax::Stream, limits: pdf_syntax::Limits) -> Option<Vec<u8>> {
    let filters: Vec<&[u8]> = match program.dict.get("Filter") {
        None => Vec::new(),
        Some(Object::Name(filter)) => vec![filter.as_bytes()],
        Some(Object::Array(filters)) => filters
            .iter()
            .map(|filter| filter.as_name().map(pdf_syntax::Name::as_bytes))
            .collect::<Option<_>>()?,
        Some(_) => return None,
    };
    let parms = |stage: usize| match program.dict.get("DecodeParms") {
        Some(Object::Dictionary(parms)) if stage == 0 => Some(parms),
        Some(Object::Array(parms)) => parms.get(stage).and_then(Object::as_dict),
        _ => None,
    };
    let mut data: Vec<u8> = program.data.to_vec();
    let mut budget = pdf_syntax::filter::ChainBudget::new(limits);
    for (stage, filter) in filters.into_iter().enumerate() {
        // not a repair: a refused or damaged stage keeps the program as it is, as
        // `retag_programs` says; nothing stands in for the bytes.
        let decoded = budget.decode_stage(filter, &data, parms(stage)).ok()?;
        if decoded.damage.is_some() {
            return None;
        }
        data = decoded.data.to_vec();
    }
    Some(data)
}

/// Whether a font dictionary is one [`machine_font`] wrote.
fn is_machine_font(font: &Dictionary) -> bool {
    font.get("BaseFont")
        .and_then(Object::as_name)
        .is_some_and(|name| name.as_bytes() == MACHINE_FACE)
}

/// One of [`machine_font`]'s fonts rewritten as [`for_a_file_in`] describes.
fn machine_font_for_a_file(font: &Dictionary) -> Result<Dictionary, String> {
    let key = |value: &[u8]| pdf_syntax::Name::new(value.to_vec());
    let name = |value: &[u8]| Object::Name(pdf_syntax::Name::new(value.to_vec()));
    let unreadable = || {
        "its value is drawn in a face from this machine whose font could not be read back"
            .to_owned()
    };
    let mut descendant = font
        .get("DescendantFonts")
        .and_then(Object::as_array)
        .and_then(<[Object]>::first)
        .and_then(Object::as_dict)
        .cloned()
        .ok_or_else(unreadable)?;
    let mut descriptor = descendant
        .get("FontDescriptor")
        .and_then(Object::as_dict)
        .cloned()
        .ok_or_else(unreadable)?;
    let program = match descriptor
        .get("FontFile2")
        .or_else(|| descriptor.get("FontFile3"))
    {
        Some(Object::Stream(program)) => program.data.clone(),
        _ => return Err(unreadable()),
    };
    // `/W` is `[glyph [advance] glyph [advance] …]`, one entry per displayed glyph.
    let used: BTreeSet<u16> = descendant
        .get("W")
        .and_then(Object::as_array)
        .map_or_default(|w| {
            w.iter()
                .filter_map(|entry| match entry {
                    Object::Integer(glyph) => u16::try_from(*glyph).ok(),
                    _ => None,
                })
                .collect()
        });
    let embedded = pdf_font::embed::for_embedding(&program, &used).map_err(|refusal| {
        format!("its value is drawn in a face from this machine that is not written into a file: {refusal}")
    })?;

    descriptor.insert(key(b"FontName"), name(embedded.name.as_bytes()));
    match &embedded.outlines {
        pdf_font::embed::Outlines::Cff { system } => {
            return Ok(cff_font_for_a_file(
                font,
                descendant,
                descriptor,
                &embedded,
                b"OpenType",
                system.as_ref(),
            ));
        }
        pdf_font::embed::Outlines::CompactCid { system } => {
            return Ok(cff_font_for_a_file(
                font,
                descendant,
                descriptor,
                &embedded,
                b"CIDFontType0C",
                Some(system),
            ));
        }
        pdf_font::embed::Outlines::TrueType => {}
    }

    // Table 125's `/Length1` is the decoded program's length, whatever the filter.
    let mut file = Dictionary::new();
    file.insert(
        key(b"Length1"),
        Object::Integer(i64::try_from(embedded.program.len()).unwrap_or(i64::MAX)),
    );
    descriptor.insert(key(b"FontFile2"), deflated(file, &embedded.program));

    let map = if embedded.renumbered() {
        let highest = embedded.glyphs.keys().next_back().copied().unwrap_or(0);
        let mut bytes =
            Vec::with_capacity(usize::from(highest).saturating_add(1).saturating_mul(2));
        for cid in 0..=highest {
            let glyph = embedded.glyphs.get(&cid).copied().unwrap_or(0);
            bytes.extend_from_slice(&glyph.to_be_bytes());
        }
        deflated(Dictionary::new(), &bytes)
    } else {
        name(b"Identity")
    };
    descendant.insert(key(b"CIDToGIDMap"), map);
    descendant.insert(key(b"BaseFont"), name(embedded.name.as_bytes()));
    descendant.insert(key(b"FontDescriptor"), Object::Dictionary(descriptor));

    // Table 119 has a Type 0 font over a Type 2 CIDFont named as the CIDFont is.
    let mut out = font.clone();
    out.insert(key(b"BaseFont"), name(embedded.name.as_bytes()));
    out.insert(
        key(b"DescendantFonts"),
        Object::Array(vec![Object::Dictionary(descendant)].into()),
    );
    Ok(out)
}

/// A machine face whose outlines are a `CFF ` table, rewritten for a file (ADR 1438, ADR 1449).
///
/// The program is `/FontFile3` under a `CIDFontType0`, with Table 125's `/Subtype` `subtype`:
/// "`CIDFontType0C` for Type 0 compact `CIDFonts`" where [`pdf_font::embed`] wrote §9.9.2's subset
/// as a bare CID-keyed program, and "OpenType for OpenType fonts" where it wrote the face whole.
/// `/Length1` is Table 125's for a `TrueType` program only and is not written. `/CIDToGIDMap`
/// goes, because Table 117 states it for Type 2 `CIDFonts` alone and §9.7.4.2 reaches a Type 0's
/// glyphs through the program — whose charset, or whose glyph order, [`pdf_font::embed`] has
/// made answer the CIDs the stream shows. A CID-keyed program's `ROS` becomes `/CIDSystemInfo`, which
/// §9.7.4.2 says "should be copied into the PDF `CIDFont` dictionary". Table 119's `/BaseFont`
/// for a Type 0 font over a Type 0 `CIDFont` "should be the concatenation of the `CIDFont`'s
/// `BaseFont` name, a hyphen, and the `CMap` name given in the `Encoding` entry".
fn cff_font_for_a_file(
    font: &Dictionary,
    mut descendant: Dictionary,
    mut descriptor: Dictionary,
    embedded: &pdf_font::embed::Embedded,
    subtype: &[u8],
    system: Option<&pdf_font::embed::SystemInfo>,
) -> Dictionary {
    let key = |value: &[u8]| pdf_syntax::Name::new(value.to_vec());
    let name = |value: &[u8]| Object::Name(pdf_syntax::Name::new(value.to_vec()));
    let mut file = Dictionary::new();
    file.insert(key(b"Subtype"), name(subtype));
    descriptor.remove("FontFile2");
    descriptor.insert(key(b"FontFile3"), deflated(file, &embedded.program));

    if let Some(system) = system {
        let mut info = Dictionary::new();
        info.insert(
            key(b"Registry"),
            Object::String(system.registry.as_slice().into()),
        );
        info.insert(
            key(b"Ordering"),
            Object::String(system.ordering.as_slice().into()),
        );
        info.insert(key(b"Supplement"), Object::Integer(system.supplement));
        descendant.insert(key(b"CIDSystemInfo"), Object::Dictionary(info));
    }
    descendant.remove("CIDToGIDMap");
    descendant.insert(key(b"Subtype"), name(b"CIDFontType0"));
    descendant.insert(key(b"BaseFont"), name(embedded.name.as_bytes()));
    descendant.insert(key(b"FontDescriptor"), Object::Dictionary(descriptor));

    let encoding = font.get("Encoding").and_then(Object::as_name).map_or_else(
        || b"Identity-H".to_vec(),
        |encoding| encoding.as_bytes().to_vec(),
    );
    let mut combined = embedded.name.as_bytes().to_vec();
    combined.push(b'-');
    combined.extend_from_slice(&encoding);
    let mut out = font.clone();
    out.insert(key(b"BaseFont"), name(&combined));
    out.insert(
        key(b"DescendantFonts"),
        Object::Array(vec![Object::Dictionary(descendant)].into()),
    );
    out
}

/// A stream of `data` under §7.4.4's `FlateDecode`, or unfiltered where the encoder declines.
fn deflated(mut dict: Dictionary, data: &[u8]) -> Object {
    match pdf_syntax::serialize::flate_encode(data, 9) {
        Some(encoded) => {
            dict.insert(
                pdf_syntax::Name::new(b"Filter".to_vec()),
                Object::Name(pdf_syntax::Name::new(b"FlateDecode".to_vec())),
            );
            stream(dict, encoded.into())
        }
        None => stream(dict, data.into()),
    }
}

/// A stream object held directly in the dictionary that uses it, its `/Length` stated.
fn stream(mut dict: Dictionary, data: pdf_syntax::SharedBytes) -> Object {
    dict.insert(
        pdf_syntax::Name::new(b"Length".to_vec()),
        Object::Integer(i64::try_from(data.len()).unwrap_or(i64::MAX)),
    );
    Object::Stream(std::sync::Arc::new(pdf_syntax::Stream {
        dict,
        data,
        decryption_failed: false,
    }))
}

/// A §9.10.3 `ToUnicode` `CMap` from two-byte codes to the characters each draws.
///
/// `bfchar` entries in blocks of a hundred, the size the `CMap`s §9.7.5.2 lists are written in;
/// each destination is the characters' UTF-16BE, which is how §9.10.3 states a Unicode value.
fn to_unicode(meanings: &BTreeMap<u16, &str>) -> String {
    let mut out = String::from(
        "/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n\
         /CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n\
         /CMapName /Adobe-Identity-UCS def\n/CMapType 2 def\n\
         1 begincodespacerange\n<0000> <FFFF>\nendcodespacerange\n",
    );
    let entries: Vec<(&u16, &&str)> = meanings.iter().collect();
    for block in entries.chunks(100) {
        let _ = writeln!(out, "{} beginbfchar", block.len());
        for (glyph, meaning) in block {
            let _ = write!(out, "<{glyph:04X}> <");
            for unit in meaning.encode_utf16() {
                let _ = write!(out, "{unit:04X}");
            }
            out.push_str(">\n");
        }
        out.push_str("endbfchar\n");
    }
    out.push_str("endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend\n");
    out
}

/// The ratio of one line's height to the font size, when the `/DA` sets no leading.
///
/// **A choice**, and the clause is why one is needed at all: it hands line layout to "any
/// layout rules [the processor] employs". The value is not invented, though — §12.7.5.3's own
/// EXAMPLE lays out two lines of a multiline text field at `/Ti 12 Tf` with `0 -13 Td` between
/// them, so the standard's only worked example of this operation spaces lines at 13/12 of the
/// size. A `TL` in the `/DA` outranks it, because that is the document stating the same thing.
pub(crate) const LINE_HEIGHT: f32 = 13.0 / 12.0;

/// Where the baseline sits below the top of the em box, as a fraction of the font size.
///
/// **A choice.** Nothing in ISO 32000-2 says where in a field's box its text sits vertically —
/// the clause asks only for "positioning values [the processor] determines to be appropriate".
/// A font descriptor that states Table 120's `/Ascent` and `/Descent` is the document
/// answering the question and outranks this — where the pair could be a measurement of a face,
/// which is `Metrics::read`'s band. A standard-14 font has no descriptor at all, and
/// this is what stands in. Splitting the em three-to-one puts the baseline where Latin text
/// normally sits, and being a constant it makes the layout independent of which fonts are
/// installed — which the substitute glyphs themselves are not, and layout should not be.
pub const DEFAULT_DESCENT: f32 = -0.25;

/// The matching ascent for [`DEFAULT_DESCENT`], so that the two span exactly one em.
pub const DEFAULT_ASCENT: f32 = 0.75;

/// How many characters of one value are laid out.
///
/// A bound rather than a rule, and reported when it is reached: §12.7.4.3 states no length and
/// a `/V` is a string a document controls, so an unbounded one is a content stream, a display
/// list and a glyph count all growing with it. Sixteen thousand characters is far past what
/// any field shows and far short of what a decompression bomb would ask for. The habit this
/// follows is that a silent cap is a defect, not safety.
pub(crate) const MAX_CODES: usize = 1 << 14;

/// The smallest size auto-sizing will choose.
///
/// A bound rather than a rule: below this the text is not legible anyway, and a box a few
/// hundredths of a point tall would otherwise drive the size — and the glyph count with it —
/// towards zero. Reaching it is not reported, because the text is still drawn: a value too
/// long for its box is the document's arrangement, not a gap in this crate.
pub(crate) const MIN_AUTO_SIZE: f32 = 1.0;

/// The smallest size an auto-sized list box is given by the number of its rows.
///
/// ISO 32000-2 §12.7.4.3 leaves the auto-size to "an implementation dependent function", so this
/// number is a choice and not a reading: half the conventional twelve-point body size, the
/// smallest at which a row of an option list is still read as text at a page's natural size
/// rather than as a rule. Below it a list box shows fewer of its options rather than smaller ones
/// (see `auto_size`). A box too narrow for its longest option is still sized below it by width.
pub(crate) const LIST_BOX_FLOOR: f32 = 6.0;

/// How many halvings the auto-size search makes.
///
/// Twenty steps take the interval from the box's height to under a millionth of a point, which
/// is far below any size difference a device can show. A fixed count rather than a tolerance
/// keeps the cost of a pathological box bounded, which principle 3 asks of every loop that a
/// document's own numbers drive.
pub(crate) const AUTO_SIZE_STEPS: u32 = 20;

/// Builds the appearance stream §12.7.4.3 describes.
///
/// # Errors
///
/// Returns what the clause asks for and the document does not supply — a `/DA` with no `Tf`, or
/// a font name `/DR` does not define. A shortfall that still leaves something to draw is
/// reported through [`LaidOut::owed`] instead, because drawing what is stated while naming what
/// is not says two true things rather than one.
pub(crate) fn lay_out(document: &Document, request: &Request) -> Result<LaidOut, Owed> {
    let appearance = DefaultAppearance::parse(request.default_appearance);

    // UAX #9's resolution of the value, `None` where every character is left to right; the lines
    // it is reordered by are only known once the layout has broken them (ADR 1413).
    let paragraphs = pdf_font::shaping::Paragraphs::new(request.text);
    let (font_name, set, fell_back) = face(document, request, &appearance, paragraphs.as_ref())?;
    let SetIn {
        dict,
        font,
        runs,
        resolution,
        unreadable,
    } = set;

    let metrics = Metrics::read(document, &dict);
    if resolution != Resolution::Named && !runs.is_whole() {
        // **A font this crate invented may not fall short.** `freetext_no_appearance.pdf` is
        // the reason the rule is asymmetric: its value is a paragraph of Arabic, and a Latin
        // stand-in draws its spaces and full stops and nothing else — a scatter of dots on an
        // otherwise empty page, which is trap 1's archetype and worse than the blank the
        // refusal leaves. Where the *document* names the font, a code it lacks is reported and
        // the rest is drawn, because there the shortfall is the document's own choice; here it
        // is ours, and the only honest thing an invention can do is decline.
        //
        // **What it declines with names both halves.** `FontNotInResources` alone would say the
        // document had not defined the name — true, and by itself misleading twice over: a
        // `/Helv` *is* drawn from the binary, so the undefined name is not what stops the value;
        // and `bug1865341.pdf`'s value is *Załącznik*, whose `ł` and `ą` are in Liberation Sans
        // and in neither §9.6.5.2 encoding a simple font may use. The reason is the **encoding**
        // rather than the face, and a report that does not say so sends a reader looking in the
        // wrong place. A value in another script reaches here only where the machine offers no
        // face covering it, since [`machine_set`] is asked first (ADR 1414).
        // A fallback that falls short says what the `/DA` itself lacked, since the name below is
        // this program's and the document never wrote it.
        if let Some(Owed::SetInFallback(refusal)) = fell_back {
            return Err(*refusal);
        }
        let mut characters = runs.missing;
        for letter in runs.unformed.chars() {
            if !characters.contains(letter) {
                characters.push(letter);
            }
        }
        return Err(Owed::InventedFontFellShort {
            name: font_name,
            characters,
        });
    }
    let mut owed = if fell_back.is_some() {
        // First, because it is what the face every glyph below is drawn in follows from.
        fell_back
    } else if resolution == Resolution::StoodIn && !request.fonts.stand_in_unreported {
        // Named ahead of the two below: a value laid out in a font the document did not name
        // is a different statement from one whose length fell short, and it is the one that
        // explains the other when it follows from it.
        Some(Owed::FontNotInResources(font_name.clone()))
    } else if let Some(detail) = unreadable {
        // Named ahead of a shortfall for the same reason: the substitute's encoding and widths
        // are what any shortfall below would follow from.
        Some(Owed::FontSubstituted(detail))
    } else if runs.truncated {
        Some(Owed::Truncated(MAX_CODES))
    } else if !runs.missing.is_empty() {
        Some(Owed::CharactersNotInFont(runs.missing))
    } else {
        (!runs.unformed.is_empty()).then_some(Owed::FormsNotInFont(runs.unformed))
    };
    let measure = Measure {
        font: &font,
        appearance: &appearance,
    };
    let box_ = request.box_;
    // §12.7.4.3's `Tm`, where its linear part is one this layout can be measured under. A comb
    // is not an exception to it: Table 231 bit 25 divides the box into cells and writes one `Tm`
    // per cell, and the linear part those cells are written under is still the `/DA`'s, because
    // the clause replaces the translation and nothing else.
    let framed = Frame::of(appearance.matrix);
    let frame = framed.unwrap_or_else(|| Frame::unmeasured(appearance.matrix));
    // Everything from here to the marks is measured in the space the matrix maps *from*; the box
    // the clip is written from stays the one the caller gave.
    let stack = Stack {
        room: frame.room(box_),
        metrics: &metrics,
        leading: appearance.leading,
        shape: request.shape,
    };

    let size = match appearance.size_read(document) {
        Some(size) if size > 0.0 => size,
        // Table 228's `/DA` "shall include a Tf … along with its two operands", and
        // §12.7.4.3: "A zero value for size means that the font shall be auto-sized".
        _ => auto_size(&measure, &runs.codes, stack),
    };

    let lines = match request.shape {
        Shape::Multiline => wrap(&measure, &runs.codes, size, stack),
        Shape::ListBox => hard_lines(&runs.codes),
        Shape::SingleLine | Shape::Comb(_) => std::iter::once(0..runs.codes.len()).collect(),
    };

    let mut stream = String::new();
    let behind = selection_highlight(request.selected, &lines, size, stack, frame)?;
    open_marked_content(&mut stream, &appearance, (&font_name, size), box_, &behind)?;

    // One value for both branches, because everything but the matrix is the same in each and two
    // spellings of it would be two chances to leave a question out of one of them.
    let written = Written {
        codes: &runs.codes,
        caret: runs.caret,
        selection: runs.selection,
        point: request.asked.point.map(|point| frame.shrink_point(point)),
        glyphs: request.asked.glyphs,
        offsets: &runs.offsets,
        paragraphs: paragraphs.as_ref(),
        frame,
    };
    // What is left of the report: a linear part with no inverse, which leaves the box no preimage
    // a line can be measured in, so it cannot produce "positioning values it determines to be
    // appropriate" here (`Frame`).
    if framed.is_none() && appearance.matrix.is_some() && owed.is_none() {
        owed = Some(Owed::SingularTextMatrix);
    }
    let marks = if let Shape::Comb(count) = request.shape {
        comb(&mut stream, &measure, written, size, count, request, stack)?
    } else {
        write_lines(&mut stream, &lines, &measure, size, request, stack, written)?
    };
    let marks = frame.grow(marks);

    stream.push_str("ET\nQ\nEMC\n");
    Ok(LaidOut {
        content: stream,
        owed,
        caret: marks.caret,
        offset: marks.offset,
        selection: marks.selection,
        glyphs: marks.glyphs,
        advance: marks.advance,
        overflows: overflows(&measure, &runs.codes, &lines, size, request, stack),
        // The invented dictionary has to reach the appearance's `/Resources` under the name
        // the `/DA` used, whichever of the two ways this crate arrived at it — the stream says
        // `/{name} {size} Tf` either way, and a resource the interpreter cannot find is a
        // stream that names nothing. The *same* [`pdf_syntax::Name`] the `Tf` was written from,
        // so the two cannot drift: §7.3.5 makes the key and the operand one name only while the
        // bytes are an exact binary match, and this is that match by construction.
        fonts: (resolution != Resolution::Named)
            .then_some((font_name, dict))
            .into_iter()
            .collect(),
    })
}

/// Writes everything §12.7.4.3's EXAMPLE puts before the first positioning operator.
///
/// The clause's own example, element by element: `/Tx BMC`, `q`, "any required graphics state
/// changes, such as clipping", `BT`, the default appearance string, and the `Tf` — which is
/// written after the `/DA` rather than trusting it, because auto-sizing has to replace the zero
/// the clause puts there and a size the document did state is reproduced unchanged.
///
/// `behind` is painted between the clip and `BT`, because a path is not among the operators a
/// text object admits (§8.2's Figure 9) and a mark behind the text has to precede it.
fn open_marked_content(
    stream: &mut String,
    appearance: &DefaultAppearance,
    font: (&pdf_syntax::Name, f32),
    box_: [f32; 4],
    behind: &str,
) -> Result<(), NonFinite> {
    let (width, height) = ((box_[2] - box_[0]).max(0.0), (box_[3] - box_[1]).max(0.0));
    stream.push_str("/Tx BMC\nq\n");
    let _ = writeln!(
        stream,
        "{} re W n",
        operands(&[box_[0], box_[1], width, height])?
    );
    stream.push_str(behind);
    stream.push_str("BT\n");
    stream.push_str(&appearance.operators);
    let (name, size) = font;
    // §7.3.5's escaping, on the way *out*. A `/DA` font name holding a space, a delimiter or a
    // number sign written raw here would name a different resource — or end the token early and
    // leave the size as an operand of nothing — which is what this stream did before ADR 0453.
    let _ = writeln!(stream, "/{} {} Tf", name.escaped(), operands(&[size])?);
    Ok(())
}

/// The colour a list box's selected option is highlighted in, `DeviceRGB`.
///
/// **A choice, and the quantity is this program's.** §12.7.5.4 names the selection — "one or
/// more of which shall be selected as the field value" — for items it requires be "displayed on
/// the screen", and it states no appearance for a selected one: no colour, no extent, no shape.
/// `doc/questions/A72` rules that where a clause names the kind of mark and withholds only its
/// quantity, the quantity is chosen, written down and reported (ADR 1323). A light blue, light
/// enough that the black a `/DA` usually sets keeps a contrast of better than ten to one on it;
/// the extent is the option's own line, the full chord the box leaves at its baseline and one
/// leading tall from its ascent, so adjacent selected options join into one band.
pub(crate) const SELECTION_HIGHLIGHT: [f32; 3] = [0.6, 0.75, 0.9];

/// The highlight behind each selected line of a list box, as path operators in the box's space.
///
/// Each band is laid in the space the layout measures in and carried out through the `/DA`'s
/// linear part corner by corner, so under a turned or sheared `Tm` the band is the parallelogram
/// the line's own glyphs sit in rather than an upright box beside them. Balanced in a `q`/`Q` of
/// its own, so the fill colour it sets cannot become the text's where the `/DA` states none.
fn selection_highlight(
    selected: &[usize],
    lines: &[std::ops::Range<usize>],
    size: f32,
    stack: Stack,
    frame: Frame,
) -> Result<String, NonFinite> {
    let mut out = String::new();
    let ascent = stack.metrics.ascent * size;
    let leading = stack.leading(size);
    for &index in selected.iter().filter(|index| **index < lines.len()) {
        let baseline = stack.baseline(size, lines.len(), index);
        let (start, width) = stack.room.at(baseline);
        let (top, bottom) = (baseline + ascent, baseline + ascent - leading);
        let corners = [
            [start, bottom],
            [start + width, bottom],
            [start + width, top],
            [start, top],
        ]
        .map(|corner| frame.place(corner));
        let [[x0, y0], [x1, y1], [x2, y2], [x3, y3]] = corners;
        let _ = writeln!(
            out,
            "{} m {} l {} l {} l h",
            operands(&[x0, y0])?,
            operands(&[x1, y1])?,
            operands(&[x2, y2])?,
            operands(&[x3, y3])?
        );
    }
    if out.is_empty() {
        return Ok(out);
    }
    // A constant of this module, so finite by construction.
    let [r, g, b] = SELECTION_HIGHLIGHT;
    Ok(format!("q\n{r} {g} {b} rg\n{out}f\nQ\n"))
}

/// Where the lines of one value sit inside the box, and how much room each of them has.
///
/// The three questions that used to be a rectangle and a slide: which baseline a line of a block
/// is laid on, where that line may start, and how long it may be. They are one type because the
/// last two are the first one's answers — [`Room`] is a function of the baseline under any linear
/// part the `/DA` can state — and because a layout that measured a line against one baseline and
/// drew it at another would quad text off its own box (ADR 1247).
#[derive(Clone, Copy)]
struct Stack<'a> {
    /// What the box leaves, in the space the `/DA`'s text matrix maps from.
    room: Room,
    /// The font's vertical metrics at one em.
    metrics: &'a Metrics,
    /// The `/DA`'s `TL`, where the string states one; [`LINE_HEIGHT`] stands in otherwise.
    leading: Option<f32>,
    /// Which of §12.7.5's shapes the value fills the box in, which decides where a block starts.
    shape: Shape,
}

impl Stack<'_> {
    /// The distance between two baselines at this size.
    fn leading(self, size: f32) -> f32 {
        self.leading.unwrap_or(size * LINE_HEIGHT)
    }

    /// The baseline of the first line of a block of `lines`.
    ///
    /// Where the lines sit vertically is the choice [`DEFAULT_DESCENT`] records: a single line is
    /// centred in its box, several start at the top and run down, and in both the first baseline
    /// sits one ascent below the top of the space the text occupies. A list box runs from the top
    /// for the reason a paragraph does and one more: Table 234's `/TI` names the option the list
    /// *starts* at, so the first line drawn has to be the first line of the box or the entry
    /// names nothing.
    fn first(self, size: f32, lines: usize) -> f32 {
        let ascent = self.metrics.ascent * size;
        let descent = self.metrics.descent * size;
        let text_height = self
            .leading(size)
            .mul_add(count(lines.saturating_sub(1)), ascent - descent);
        let top = if matches!(self.shape, Shape::Multiline | Shape::ListBox) {
            self.room.top()
        } else {
            self.room.bottom() + f32::midpoint(self.room.height(), text_height)
        };
        top - ascent
    }

    /// The baseline one line of a block of `lines` is laid on.
    fn baseline(self, size: f32, lines: usize, index: usize) -> f32 {
        self.leading(size)
            .mul_add(-count(index), self.first(size, lines))
    }

    /// Where that line may start, and how long it may be.
    fn at(self, size: f32, lines: usize, index: usize) -> (f32, f32) {
        self.room.at(self.baseline(size, lines, index))
    }
}

/// The frame a `/DA`'s `Tm` puts between the space this layout measures in and the space its
/// marks land in.
///
/// §12.7.4.3 admits at most one `Tm` and says what a processor does with it:
///
/// > If this operator is present, the interactive PDF processor shall replace the horizontal and
/// > vertical translation components with positioning values it determines to be appropriate,
/// > based on the field value, the quadding ( Q ) attribute, and any layout rules it employs.
///
/// The translation is replaced, so the *rest* of the matrix stands — and a glyph advance of `w`
/// in text space is `a·w` wide once it is drawn. Measuring the box against unscaled advances
/// therefore wraps, auto-sizes and quads a line that is not the one drawn. What closes it is a
/// change of space rather than a second layout: the box is carried back through the linear part
/// before anything is measured, so every length below is in the space the matrix maps *from*, and
/// each position and answer is carried forward again on the way out. ADR 1114 made that argument
/// for a diagonal pair; ADR 1130 is the same construction over a general 2×2.
///
/// # Which linear parts a box can be carried back through
///
/// Every one that has an inverse, and the room it leaves is [`Room`]. The layout runs text along
/// text space's x-axis and stacks its lines along the y, so what the box has to say is *how long
/// a line laid on a given baseline may be* — and the preimage of a rectangle under an invertible
/// linear part is a parallelogram, whose horizontal chord is that length, in closed form, at
/// every baseline. A scale, a mirror, a quarter turn and a shear are the cases where that chord
/// has the same length on every line (ADRs 1114, 1130); a turn by anything else is the case where
/// it does not, and the difference is a number per line rather than a construction (ADR 1247).
///
/// A linear part with no inverse is the one thing left, and it is not a layout question: it sends
/// the whole plane onto one line, so the box has no preimage that is a region and the glyph
/// outlines written in front of it enclose no area. That case runs under [`Self::unmeasured`],
/// which measures in the box's own space and still carries the producer's four numbers into every
/// `Tm` written, and it is what [`Owed::SingularTextMatrix`] reports.
///
/// A `/DA` stating no `Tm` runs under [`Self::UPRIGHT`], where the map is the identity, so every
/// step below is the arithmetic that was there before.
#[derive(Clone, Copy)]
struct Frame {
    /// The four numbers the `Tm` states before its translation, in the operator's own order.
    ///
    /// Carried rather than rebuilt because they are written back out verbatim: the `Tm` this
    /// module writes replaces the translation and nothing else.
    linear: [f32; 4],
    /// The map the layout is measured under: [`Self::linear`] where it has an inverse.
    ///
    /// The two are the same for every matrix this module can measure, and deliberately not the
    /// same for one it cannot: a singular linear part is written into the stream, because the
    /// clause replaces the translation and nothing else, and the *positions* it is given are
    /// measured in the box's own space, because there is no other space to measure them in.
    measured: [f32; 4],
}

/// The room the box gives a line of text, in the space the `/DA`'s text matrix maps from.
///
/// §12.7.4.3 sets the appearance's `BBox` from "the dimensions of the annotation rectangle" and
/// the stream written here clips to it, so the box is what a line may occupy. Under a linear part
/// that is not the identity, the box's own two coordinate ranges become two *strips* of the space
/// the layout measures in — `x₀ ≤ a·x + c·y ≤ x₁` and `y₀ ≤ b·x + d·y ≤ y₁` — and their
/// intersection is the parallelogram a line has to stay inside.
///
/// Each strip is one bound on where a line laid on baseline `y` may start and end, and both are
/// affine in `y`, so the chord is a subtraction rather than a search. Where one of `a` and `b` is
/// zero its strip constrains the baseline instead of the line, which is the case a scale, a
/// mirror, a quarter turn or a shear is in: the chord is then the same length on every line and
/// only its start moves. Both cannot be zero, because the determinant would be zero with them and
/// [`Frame::of`] has already sent that matrix to [`Frame::unmeasured`].
#[derive(Clone, Copy)]
struct Room {
    /// One row per coordinate of the box: the line's coefficient, the baseline's, and the pair
    /// of values that coordinate is held between.
    strips: [[f32; 4]; 2],
    /// The lowest and highest baseline at which the box leaves any room at all.
    ///
    /// The parallelogram's extent along the stacking axis, taken from the four corners of the box
    /// carried back through the linear part — which is where its extreme points are, a linear map
    /// sending a rectangle's corners to a parallelogram's.
    span: [f32; 2],
}

impl Room {
    /// The room a box leaves under a linear part that has an inverse.
    fn of(linear: [f32; 4], box_: [f32; 4]) -> Self {
        let [a, b, c, d] = linear;
        let ends = |low: f32, high: f32| [low.min(high), low.max(high)];
        let [x0, x1] = ends(box_[0], box_[2]);
        let [y0, y1] = ends(box_[1], box_[3]);
        // `(d·X − c·Y)/det` and `(a·Y − b·X)/det` are the inverse map; only the second is wanted
        // here, because the stacking axis is the one the baselines run along.
        let det = a.mul_add(d, -(b * c));
        let (mut low, mut high) = (f32::INFINITY, f32::NEG_INFINITY);
        for x in [x0, x1] {
            for y in [y0, y1] {
                let at = a.mul_add(y, -(b * x)) / det;
                low = low.min(at);
                high = high.max(at);
            }
        }
        Self {
            strips: [[a, c, x0, x1], [b, d, y0, y1]],
            span: [low, high],
        }
    }

    /// The highest baseline the box leaves room on, which is where a block of lines starts.
    fn top(self) -> f32 {
        self.span[1]
    }

    /// The lowest baseline the box leaves room on.
    fn bottom(self) -> f32 {
        self.span[0]
    }

    /// How far the stacking axis runs inside the box.
    fn height(self) -> f32 {
        (self.span[1] - self.span[0]).max(0.0)
    }

    /// Where a line laid on this baseline may start, and how long it may be.
    ///
    /// Zero length where the baseline is outside the parallelogram altogether, which only a
    /// linear part turning the line off both of the box's axes can produce: the quadded position
    /// is then the point the box pinches to, and the clip written by [`open_marked_content`] is
    /// what keeps the glyphs off the page rather than a decision made here.
    fn at(self, baseline: f32) -> (f32, f32) {
        let (mut low, mut high) = (f32::NEG_INFINITY, f32::INFINITY);
        for [along, across, from, to] in self.strips {
            if along == 0.0 {
                continue;
            }
            let (one, two) = (
                across.mul_add(-baseline, from) / along,
                across.mul_add(-baseline, to) / along,
            );
            low = low.max(one.min(two));
            high = high.min(one.max(two));
        }
        (low, (high - low).max(0.0))
    }
}

impl Frame {
    /// The frame that changes nothing, which is what a `/DA` stating no `Tm` runs under.
    const UPRIGHT: Self = Self {
        linear: [1.0, 0.0, 0.0, 1.0],
        measured: [1.0, 0.0, 0.0, 1.0],
    };

    /// The frame a `/DA`'s text matrix states, where this layout can carry that matrix out.
    ///
    /// `None` for the one case left: a linear part with no inverse, which maps the box to a
    /// segment or a point, so no preimage of it is a region a line can be measured in.
    fn of(matrix: Option<[f32; 6]>) -> Option<Self> {
        let [a, b, c, d, _, _] = matrix?;
        let linear = [a, b, c, d];
        if a.mul_add(d, -(b * c)) == 0.0 {
            return None;
        }
        Some(Self {
            linear,
            measured: linear,
        })
    }

    /// The frame for a `/DA` whose linear part this layout cannot be measured under.
    ///
    /// **The matrix still reaches the stream**, because §12.7.4.3 replaces the translation and
    /// nothing else, and dropping the rest would depart from the clause further than the
    /// mispositioning [`Owed::SingularTextMatrix`] reports does. So the four numbers are carried
    /// through to every `Tm` written, and the measuring is done in the box's own space — which is
    /// the only space left once the matrix has flattened every other one onto a line.
    fn unmeasured(matrix: Option<[f32; 6]>) -> Self {
        match matrix {
            Some([a, b, c, d, _, _]) => Self {
                linear: [a, b, c, d],
                ..Self::UPRIGHT
            },
            None => Self::UPRIGHT,
        }
    }

    /// The room [`Self::measured`] leaves inside the box the caller gave.
    fn room(self, box_: [f32; 4]) -> Room {
        Room::of(self.measured, box_)
    }

    /// One text-space point in the space the marks land in.
    ///
    /// What the `Tm`'s translation is: that operator puts the line's origin at `(tx, ty)` and a
    /// glyph at advance `g` lands at `(a·g + tx, b·g + ty)`, so the positioning values §12.7.4.3
    /// asks a processor to determine are this map of the position the layout chose.
    ///
    /// [`Self::measured`] rather than [`Self::linear`], which is what makes the singular case
    /// land where the box says while the producer's own matrix still reaches the stream.
    fn place(self, point: [f32; 2]) -> [f32; 2] {
        let [a, b, c, d] = self.measured;
        [
            a.mul_add(point[0], c * point[1]),
            b.mul_add(point[0], d * point[1]),
        ]
    }

    /// A point in the space this layout measures in, from one a caller asked about.
    ///
    /// [`Self::place`]'s inverse, which is the 2×2 inverse itself: the determinant is what
    /// [`Self::of`] has already refused to be zero, and [`Self::unmeasured`] carries the
    /// identity, whose determinant is one.
    fn shrink_point(self, point: [f32; 2]) -> [f32; 2] {
        let [a, b, c, d] = self.measured;
        let det = a.mul_add(d, -(b * c));
        [
            d.mul_add(point[0], -(c * point[1])) / det,
            a.mul_add(point[1], -(b * point[0])) / det,
        ]
    }

    /// How much longer a length along the line measures once the marks are placed.
    ///
    /// The line runs along text space's x-axis, which the linear part sends to `(a, b)`, so the
    /// factor is that vector's length. One under [`Self::UPRIGHT`], and `|a|` or `|b|` for the
    /// scales, mirrors and quarter turns where the other of the pair is zero.
    fn stretch(self) -> f32 {
        let [a, b, _, _] = self.measured;
        a.hypot(b)
    }

    /// Four corners, each carried by [`Self::place`].
    fn place_quad(self, shape: [f32; 8]) -> [f32; 8] {
        let mut quad = [0.0_f32; 8];
        for (corner, place) in shape
            .as_chunks::<2>()
            .0
            .iter()
            .zip(quad.as_chunks_mut::<2>().0)
        {
            let placed = self.place([corner[0], corner[1]]);
            place[0] = placed[0];
            place[1] = placed[1];
        }
        quad
    }

    /// The layout's answers, back in the space the marks land in.
    fn grow(self, marks: Marks) -> Marks {
        Marks {
            caret: marks.caret.map(|caret| Caret {
                from: self.place(caret.from),
                to: self.place(caret.to),
            }),
            offset: marks.offset,
            selection: marks
                .selection
                .into_iter()
                .map(|shape| {
                    let mut quad = [0.0_f32; 8];
                    for (corner, place) in shape
                        .as_chunks::<2>()
                        .0
                        .iter()
                        .zip(quad.as_chunks_mut::<2>().0)
                    {
                        let placed = self.place([corner[0], corner[1]]);
                        place[0] = placed[0];
                        place[1] = placed[1];
                    }
                    quad
                })
                .collect(),
            glyphs: marks
                .glyphs
                .into_iter()
                .map(|glyph| Glyph {
                    quad: self.place_quad(glyph.quad),
                    ..glyph
                })
                .collect(),
            // A length along the line, so it is the line's own direction that scales it. Which
            // way that direction points, a caller reading this as a width has to know, and the
            // one caller that does — §12.5.6.7's caption — lays its text out under no `Tm` at all.
            advance: marks.advance * self.stretch(),
        }
    }
}

/// Table 120's `/Ascent` and `/Descent`, in text-space units where one em is 1.0.
pub(crate) struct Metrics {
    /// How far the face reaches above the baseline, at one em.
    pub(crate) ascent: f32,
    /// How far it reaches below, at one em, as a number at or below zero.
    pub(crate) descent: f32,
}

impl Metrics {
    /// Reads the font descriptor's vertical metrics, or falls back to the documented split.
    ///
    /// ISO 32000-2 §9.8.1's Table 120 defines both entries as measurements of the face rather
    /// than as free parameters. `/Ascent`:
    ///
    /// > The maximum height above the baseline reached by glyphs in this font. The height of
    /// > glyphs for accented characters shall be excluded.
    ///
    /// and `/Descent`:
    ///
    /// > The maximum depth below the baseline reached by glyphs in this font.
    ///
    /// Issue #190 (published on pdf-issues.pdfa.org, ISO approved) amends the sentence that
    /// follows to *The value shall be a number less than or equal to zero.*
    ///
    /// Both are in glyph space, whose unit §9.2.4 makes one thousandth of a text space unit.
    /// Both are required of every font descriptor and a descriptor is required of every font but
    /// the standard 14 — which is exactly the case a `/DA` usually names, so the fallback is the
    /// common path rather than the odd one.
    ///
    /// **Whether a stated pair could be a measurement at all is
    /// [`pdf_font::measured_extent`]'s question**, and asking it here is what ADR 0216 named as
    /// a divergence and left for a round that could measure it. The guard used to be
    /// `ascent > 0.0 && descent < 0.0`, which is a statement that the pair straddles the
    /// baseline and nothing more: it believed `/Ascent 4000 /Descent -1140`, a five-em line that
    /// would put a field's baseline four ems above the bottom of its own box, and refused
    /// `/Ascent 905 /Descent 211`, which is Arial's real metrics with Table 120's sign
    /// convention broken rather than its measurement withheld. Sharing the band settles both,
    /// and one rule for the two things this tree reads these entries for is worth more than the
    /// two constants either would have needed.
    ///
    /// A pair the band refuses gets [`DEFAULT_ASCENT`] and [`DEFAULT_DESCENT`] rather than
    /// what `pdf_font::vertical_extent` reads in its place, and the difference is not an oversight: that one
    /// answers *how tall is this line* for a selection highlight, and this one answers *where in
    /// its box does this field's text sit*, which is the choice those two constants record.
    pub(crate) fn read(document: &Document, dict: &Dictionary) -> Self {
        let descriptor = descriptor_of(document, dict);
        let read = |key: &str| {
            descriptor
                .as_dict()
                .map(|descriptor| document.get_key(descriptor, key))
                .and_then(|value| value.as_number())
                .map(narrow)
                .filter(|value| value.is_finite())
        };
        let stated = match (read("Ascent"), read("Descent")) {
            (Some(ascent), Some(descent)) => pdf_font::measured_extent(ascent, descent),
            _ => None,
        };
        stated.map_or(
            Self {
                ascent: DEFAULT_ASCENT,
                descent: DEFAULT_DESCENT,
            },
            |(ascent, descent)| Self { ascent, descent },
        )
    }
}

/// One position in the laid-out value: a code the font draws, or a break that draws nothing.
///
/// **Not a [`pdf_font::Code`] with a sentinel value, and the difference is a defect this shape
/// removes.** A line break used to travel through the layout as the code for a line feed, which
/// is sound exactly as long as no font gives that code a glyph. §9.6.5.1's `/Differences` lets a
/// simple font's encoding put one there, and §9.7.6.2 lets a composite font's `CMap` state a
/// one-byte code 10 outright — and either would have had a *character of the value* laid out as
/// a break, dropped by [`show`] and never drawn, with nothing reported. The enum makes the two
/// unmistakable to the compiler, which is the construction principle 4 asks for over a comment
/// warning about the collision.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Placed {
    /// §12.7.5.3's line break: [`wrap`] ends a line at it and [`show`] writes nothing for it.
    Break,
    /// A character code of the `/DA`'s font, from [`pdf_font::LoadedFont::code_for`].
    Shown(pdf_font::Code),
    /// The code drawn for U+0020, which is where [`wrap`] may end a line.
    ///
    /// Told apart by the character rather than by the code being 32, because a composite font
    /// draws its space with a code of two bytes and §9.3.3's word spacing does not reach it —
    /// and a no-break space is drawn with the space's code and is exactly where a line may not
    /// break.
    Space(pdf_font::Code),
}

impl Placed {
    /// The code to draw, or `None` for a break.
    pub(crate) fn code(self) -> Option<pdf_font::Code> {
        match self {
            Self::Break => None,
            Self::Shown(code) | Self::Space(code) => Some(code),
        }
    }
}

/// The font descriptor a font dictionary reaches, following a Type 0 font to its descendant.
///
/// Table 119 lists six entries for a Type 0 font dictionary and `/FontDescriptor` is not among
/// them: the descriptor belongs to Table 115's `CIDFont`, which §9.7.4.1 says "shall be used
/// only as a descendant of a Type 0 font". So a reader of Table 120's `/Ascent` and `/Descent`
/// that stopped at the dictionary the `/DA` names would find nothing for *every* composite font
/// and fall back to [`DEFAULT_ASCENT`] without ever saying that the document had stated a pair.
///
/// One indirection deep and no further: a descendant is a `CIDFont`, and Table 115 gives it no
/// descendants of its own.
pub(crate) fn descriptor_of(document: &Document, dict: &Dictionary) -> Object {
    let stated = document.get_key(dict, "FontDescriptor");
    if stated.as_dict().is_some() {
        return stated;
    }
    let descendants = document.get_key(dict, "DescendantFonts");
    descendants
        .as_array()
        .and_then(<[Object]>::first)
        .map(|first| document.resolve(first))
        .map_or(Object::Null, |descendant| {
            descendant.as_dict().map_or(Object::Null, |descendant| {
                document.get_key(descendant, "FontDescriptor")
            })
        })
}

/// The codes a value became, and the characters that produced none.
pub(crate) struct Encoded {
    pub(crate) codes: Vec<Placed>,
    /// The distinct characters the font states no code for, ready for a report.
    pub(crate) missing: String,
    /// The distinct characters drawn as stored where cursive joining or UAX #9's mirroring
    /// displays them otherwise, because the font states no code for that form.
    unformed: String,
    /// Whether [`MAX_CODES`] was reached and the rest of the value dropped.
    pub(crate) truncated: bool,
    /// Which code [`Asked::caret`]'s byte offset falls before, where one was asked for.
    ///
    /// An index into [`Self::codes`] rather than into the value, because that is what the layout
    /// works in: a character the font states no code for produces none, and a caret cannot sit
    /// beside a glyph that is not drawn.
    caret: Option<usize>,
    /// The same translation for [`Asked::selection`]'s two ends, in the same direction.
    selection: Option<(usize, usize)>,
    /// Which byte of the value each code came from, with the end after the last.
    ///
    /// The mapping the other two run backwards: a point lands between two codes and the answer
    /// owed is a byte offset, and a right-to-left line is reordered by the levels of the bytes
    /// its codes came from. Built **only** where [`Asked::point`] or [`Asked::glyphs`] asked for
    /// one or the value has a level other than 0, so that nothing that draws a left-to-right value
    /// pays for it.
    offsets: Vec<usize>,
}

impl Encoded {
    /// Whether every character is set in the form it is displayed in.
    fn is_whole(&self) -> bool {
        self.missing.is_empty() && self.unformed.is_empty()
    }
}

/// Turns a value into the font's own character codes, collecting what it cannot represent.
///
/// The byte offsets [`Asked`] carries are turned into code indices here, in the one loop that
/// knows how many codes a character produced — which is none for a character the font cannot
/// spell, one for each of §12.7.5.3's line breaks, and one for the two characters of a lam-alef
/// ligature. An offset inside a character counts that character as still to come, and one past
/// the end is the end. [`Encoded::offsets`] is the same correspondence written down, for the
/// questions that run it backwards.
///
/// **The characters asked of `lookup` are the ones the Unicode Standard says are displayed**
/// rather than the ones stored (ADRs 1413 and 1414): the value is shaped first — each letter of a
/// cursive script in the positional form its neighbours give it, as a presentation-form code
/// point — and a character resolved to a right-to-left level is asked for by its mirror image
/// where `BidiMirroring.txt` states one, which is UAX #9's rule L4. Where the font has no code
/// for the form but has one for the letter itself, the letter is drawn unjoined and named in
/// [`Encoded::unformed`]. For a Latin value every one of these is the identity.
pub(crate) fn encode(
    lookup: &dyn Fn(char) -> Option<pdf_font::Code>,
    text: &str,
    asked: Asked,
    paragraphs: Option<&pdf_font::shaping::Paragraphs>,
) -> Encoded {
    let mut codes = Vec::with_capacity(text.len().min(MAX_CODES));
    let mut missing = String::new();
    let mut unformed = String::new();
    let mut truncated = false;
    let wanted = [
        asked.caret,
        asked.selection.map(|(from, _)| from),
        asked.selection.map(|(_, to)| to),
    ];
    let mut marks: [Option<usize>; 3] = [None; 3];
    // Collected where a question needs them and where the value has a right-to-left level, whose
    // lines are reordered by the levels of the bytes each code came from.
    let keep_offsets = asked.point.is_some() || asked.glyphs || paragraphs.is_some();
    let mut offsets = Vec::new();
    let characters: Vec<(usize, char)> = text.char_indices().collect();
    let letters: Vec<char> = characters.iter().map(|(_, character)| *character).collect();
    let shaped = pdf_font::shaping::shape(&letters);
    // A carriage return, a line feed and the pair are all one line break, and none of them is
    // a glyph. They travel through the layout as `Placed::Break` and `show` drops them. Read
    // from the value as it stands rather than from a normalised copy, so that a caret's offset
    // means the same thing here as it does to the host that sent it.
    //
    // Accepting all three is a reader's tolerance of §12.5.6.2's paragraph rule, which asks a
    // *writer* for the carriage return, and Errata Collection 3's Issue #90 says so outright: a
    // caret inserts *providing the Contents key, if* after that sentence's opening *When*, which
    // names the act of writing the entry and names the entry this function lays out for a free
    // text annotation. Obeying the writer's rule as if it were a reader's would draw a producer's
    // paragraph break as a space, on the page rather than in a window.
    let mut after_return = false;
    let mut end = text.len();
    for item in &shaped {
        let Some(&(at, original)) = characters.get(item.source) else {
            continue;
        };
        for (mark, want) in marks.iter_mut().zip(wanted) {
            if mark.is_none() && want.is_some_and(|offset| offset <= at) {
                *mark = Some(codes.len());
            }
        }
        if codes.len() >= MAX_CODES {
            truncated = true;
            end = at;
            break;
        }
        let original = match original {
            '\n' if after_return => {
                after_return = false;
                continue;
            }
            '\r' => {
                after_return = true;
                '\n'
            }
            other => {
                after_return = false;
                other
            }
        };
        let produced = if original == '\n' {
            Some(Placed::Break)
        } else {
            let drawn = pdf_font::shaping::displayed(item.character, at, paragraphs);
            let code = code_of(lookup, (drawn, original), item.unformed, &mut unformed);
            match code {
                Some(code) if original == ' ' => Some(Placed::Space(code)),
                Some(code) => Some(Placed::Shown(code)),
                None if missing.contains(original) => None,
                None => {
                    missing.push(original);
                    None
                }
            }
        };
        if let Some(code) = produced {
            codes.push(code);
            if keep_offsets {
                offsets.push(at);
            }
        }
    }
    if keep_offsets {
        // The end, so that an index of `codes.len()` — a point past the last glyph, or the end
        // of the last line — has a byte offset to answer with.
        offsets.push(end);
    }
    // An offset no character index reached is one past the value's last character, which is the
    // end of the codes — the case a caret at the end of a value is in every time.
    let last = codes.len();
    Encoded {
        caret: wanted[0].map(|_| marks[0].unwrap_or(last)),
        selection: asked
            .selection
            .map(|_| (marks[1].unwrap_or(last), marks[2].unwrap_or(last))),
        offsets,
        codes,
        missing,
        unformed,
        truncated,
    }
}

/// The code `lookup` gives the displayed character, or failing that the stored one it is a form
/// of — in which case, and wherever joining wanted a form no presentation block holds, the
/// letter is added to `unformed`.
pub(crate) fn code_of(
    lookup: &dyn Fn(char) -> Option<pdf_font::Code>,
    (drawn, original): (char, char),
    wanted_a_missing_form: bool,
    unformed: &mut String,
) -> Option<pdf_font::Code> {
    let (code, nominal) = match lookup(drawn) {
        Some(code) => (Some(code), wanted_a_missing_form),
        None if drawn != original => (lookup(original), true),
        None => (None, false),
    };
    if nominal && code.is_some() && !unformed.contains(original) {
        unformed.push(original);
    }
    code
}

/// A code for a character the font's encoding has no code for, where the standard names one.
///
/// One character so far, and the standard states the whole of the argument. Annex D's note 6 —
/// the notes under §9.6.5.2's Latin character set — says that the space U+0020 is *also* encoded
/// at 240 octal in `WinAnsiEncoding` and 312 octal in `MacRomanEncoding`, that Windows Code Page
/// 1252 associates that code with the non-breaking space U+00A0, and that a producer meaning the
/// second has to say so with a `/Differences` array naming `nonbreakingspace`. (Prose rather than
/// a blockquote: the sentence lives in an annex, and this tree's quotations are checked against
/// the numbered clause cited beside them.)
///
/// So `WinAnsiEncoding` gives U+00A0 no code of its own, and a field whose value holds one — as
/// `bug1871353.pdf`'s does, nine of them between two letters — has a character §12.7.4.3 must
/// write and the encoding cannot spell.
///
/// **A no-break space is a space, and drawing it as one loses nothing a display can show.** The
/// only difference between the two is where a line may break, and this module has already
/// decided that: [`wrap`] breaks on the value's own white space, and it sees the character
/// rather than the code. What the alternative costs is measured — the field is reported and
/// **nothing at all is drawn**, because a font this program inferred may not fall short.
///
/// Deliberately not a table of near-equivalents. The soft hyphen the same note names is *not*
/// here: it is a character a layout engine shows only where it breaks a line, and drawing it
/// always or never are both decisions about hyphenation rather than about encoding.
pub(crate) fn substitutable(
    character: char,
    font: &pdf_font::LoadedFont,
) -> Option<pdf_font::Code> {
    (character == '\u{a0}')
        .then(|| font.code_for(' '))
        .flatten()
}

/// Measures a run of codes the way the interpreter will draw it.
///
/// §9.4.4's displacement, with the parameters the `/DA` set: `(w0 × size + Tc + Tw) × Th`,
/// with `Tw` on a single-byte code 32 only (§9.3.3). Measuring with a different formula from
/// the one that draws is how centred text comes out off-centre.
struct Measure<'a> {
    font: &'a pdf_font::LoadedFont,
    appearance: &'a DefaultAppearance,
}

impl Measure<'_> {
    /// The displacement a run of codes produces at a given size.
    fn width(&self, codes: &[Placed], size: f32) -> f32 {
        let scale = self.appearance.horizontal_scaling;
        codes
            .iter()
            .filter_map(|placed| placed.code())
            .map(|code| {
                let word = if code.takes_word_spacing() {
                    self.appearance.word_spacing
                } else {
                    0.0
                };
                (self
                    .font
                    .advance(code)
                    .mul_add(size, self.appearance.character_spacing)
                    + word)
                    * scale
            })
            .sum()
    }
}

/// Chooses the size §12.7.4.3 leaves to "an implementation dependent function".
///
/// The rule, stated once: the largest size at which the value fits the box on both axes. It is
/// found by halving rather than solved, because line breaking is not a continuous function of
/// the size — a size that fits on three lines may not fit on four — and because the same
/// search then serves the single-line and multiline cases.
///
/// **§12.7.5.4's list box takes the same rule, and Table 234's `/TI` is why it needs no
/// exception of its own.** A first attempt gave it one, reasoning that a list box's rectangle is
/// a scrolling *window* onto its options rather than a bound on them, so the height to fit was
/// one line rather than all of them. The picture rejected it: fitting a single line's width to
/// the whole box made a 120-point-wide list of six short labels choose 34-point type and show
/// two and a half of them, which is not a list. The window argument survives and is answered
/// somewhere better — [`crate::appearance`] lays out the options **from `/TI` onward**, so the
/// run measured here already *is* the window a producer scrolled to, and fitting it to the box
/// is fitting the visible options. Trap 1's rule applied to a rule rather than to a defect.
///
/// **That answer holds only while the options from `/TI` on are few enough to be read at the size
/// that fits them all**, and a long list is not: sixty options in a 100-point box fit at about a
/// point and a half, which draws lines rather than a list (review 2332, M06). So a list box is
/// never sized below [`LIST_BOX_FLOOR`] by the number of its rows: below it, the size is the
/// largest at which every option's width and one row's height fit, up to the floor, and the rows
/// past the box's foot fall outside the clip the stream opens — the window §12.7.5.4's
/// scrolling list is, showing the options from `/TI` that fit. The widths still bind, so a box
/// too narrow for its longest option at the floor is sized by its width, as every other shape is.
fn auto_size(measure: &Measure, codes: &[Placed], stack: Stack) -> f32 {
    let fitting_every_row = largest_fit(measure, codes, stack, None);
    if !matches!(stack.shape, Shape::ListBox) || fitting_every_row >= LIST_BOX_FLOOR {
        return fitting_every_row;
    }
    largest_fit(measure, codes, stack, Some(1)).min(LIST_BOX_FLOOR)
}

/// The largest size, found by halving, at which `codes` fit the box: every line's width within
/// its room, and the height of `rows` lines — every line where `rows` is `None` — within the
/// box's height.
///
/// The height is counted at the distance the lines will be laid apart: a `TL` the `/DA` states
/// (§9.3.5), whatever the size, so that a size which wraps the value to more lines than the box
/// holds at that leading is not one that fits. A value no size makes fit at it — more lines of its
/// own than the leading leaves room for — is sized as one with no leading stated, since type
/// shrunk to the smallest size would bring none of the lines back into the box.
fn largest_fit(measure: &Measure, codes: &[Placed], stack: Stack, rows: Option<usize>) -> f32 {
    let fits_at = |size: f32, leading: Option<f32>| {
        let lines = match stack.shape {
            Shape::Multiline => wrap(measure, codes, size, stack),
            Shape::ListBox => hard_lines(codes),
            Shape::SingleLine | Shape::Comb(_) => std::iter::once(0..codes.len()).collect(),
        };
        // Each line against its own room rather than the widest against one width, because under
        // a linear part that turns the line off both of the box's axes the room is a chord and
        // the chord is a different length on every line (ADR 1247). The two readings are the same
        // arithmetic wherever the chord does not vary, which is every matrix but that one.
        let held = lines.iter().enumerate().all(|(index, line)| {
            let (seen, _) = line_codes(codes, line).split_at(seen_of(codes, &lines, index));
            measure.width(seen, size) <= stack.at(size, lines.len(), index).1
        });
        let tall = rows.map_or(lines.len(), |rows| rows.min(lines.len()));
        let height = leading.map_or_else(
            || size * LINE_HEIGHT * count(tall),
            |leading| leading.mul_add(count(tall.saturating_sub(1)), size * LINE_HEIGHT),
        );
        held && height <= stack.room.height()
    };
    let leading = stack
        .leading
        .filter(|leading| fits_at(MIN_AUTO_SIZE, Some(*leading)));
    let fits = |size: f32| fits_at(size, leading);

    // The box's height is an upper bound on any size that can fit in it, whatever the text.
    let mut low = MIN_AUTO_SIZE;
    let mut high = stack.room.height().max(MIN_AUTO_SIZE);
    if fits(high) {
        return high;
    }
    for _ in 0..AUTO_SIZE_STEPS {
        let middle = f32::midpoint(low, high);
        if fits(middle) {
            low = middle;
        } else {
            high = middle;
        }
    }
    low
}

/// Positions each line by `/Q` and writes it.
///
/// Where a line sits is [`Stack`]'s answer and how much room it has is [`Room`]'s; what is here
/// is the clause's own `/Q`, applied to the room that line actually got, and the order the
/// line's codes are displayed in, which is [`Order`]'s.
fn write_lines(
    stream: &mut String,
    lines: &[std::ops::Range<usize>],
    measure: &Measure,
    size: f32,
    request: &Request,
    stack: Stack,
    written: Written,
) -> Result<Marks, NonFinite> {
    let frame = written.frame;
    let ascent = stack.metrics.ascent * size;
    let descent = stack.metrics.descent * size;
    let mut marks = Marks::default();
    let mut nearest: Option<(f32, f32, usize)> = None;

    for (index, line) in lines.iter().enumerate() {
        let codes = line_codes(written.codes, line);
        let order = Order::of(codes, line, written);
        let shown = order.shown(codes);
        let (seen, hanging) = codes.split_at(seen_of(written.codes, lines, index));
        let advance = measure.width(seen, size);
        marks.advance = marks.advance.max(advance);
        let baseline = stack.baseline(size, lines.len(), index);
        // Where the box leaves this line room, and how much. A shear slides the start along the
        // line's own axis as the baselines run down; a turn off both of the box's axes changes
        // the length as well, because the room is then a chord of the box rather than a side of
        // it (ADR 1247). Under every other matrix both are what they were.
        let (start, width) = stack.room.at(baseline);
        // Table 228's three codes are *left*, *centred* and *right*, and they are read as sides
        // of the box whatever the direction the line reads in: the clause names the sides and
        // says nothing of a paragraph's start or end (ADR 1413).
        let x = match request.quadding {
            Quadding::Left => start,
            Quadding::Centred => start + (width - advance) * 0.5,
            Quadding::Right => start + width - advance,
        };
        // The spaces the line was broken after are shown past the end it reads to, outside the
        // width it was placed by: at its right, or at its left where the paragraph reads right to
        // left (UAX #9 rule L1).
        let last = codes.len().saturating_sub(1);
        let x = if !seen.is_empty() && !hanging.is_empty() && order.visual.first() == Some(&last) {
            x - measure.width(hanging, size)
        } else {
            x
        };
        // The caret sits on the first line the offset reaches the end of, which decides the one
        // case the offset alone cannot: a soft wrap puts the same position at the end of one line
        // and the start of the next, and this is the end of the earlier one. A hard break is not
        // ambiguous — a break occupies an index of its own, so the position after it is past this
        // line's end and lands on the next.
        if marks.caret.is_none()
            && let Some(at) = written.caret.filter(|at| *at <= line.end)
        {
            let boundary = order.visual_boundary(at.saturating_sub(line.start));
            let x = x + measure.width(shown.get(..boundary).unwrap_or_default(), size);
            marks.caret = Some(Caret {
                from: [x, baseline + descent],
                to: [x, baseline + ascent],
            });
        }
        // The part of the selected range this line holds, as boxes between the same descent and
        // ascent the caret stands between: a highlight and a cursor the same height is what makes
        // the two look like one thing, and neither is the standard's. One box per run of selected
        // codes that sit together on the line, which is one box unless the line is reordered.
        if let Some((from, to)) = written.selection {
            let (from, to) = (
                from.saturating_sub(line.start),
                to.min(line.end).saturating_sub(line.start),
            );
            let (bottom, top) = (baseline + descent, baseline + ascent);
            for (first, last) in order.runs(from..to) {
                let x0 = x + measure.width(shown.get(..first).unwrap_or_default(), size);
                let x1 = x + measure.width(shown.get(..last).unwrap_or_default(), size);
                // A range covering nothing but a line break has no shape, because a break draws
                // no glyph — the same reason `show` skips it.
                if x1 > x0 {
                    marks
                        .selection
                        .push([x0, top, x1, top, x1, bottom, x0, bottom]);
                }
            }
        }
        // Each glyph of the line, where a platform asked where its characters are (ADR 1501): the
        // advances the line was positioned by, summed as they are shown, between the descent and
        // ascent the caret stands between — so a character's box and a caret at its edge agree.
        if written.glyphs {
            let (bottom, top) = (baseline + descent, baseline + ascent);
            let mut x0 = x;
            for (shown_at, placed) in shown.iter().enumerate() {
                let x1 = x0 + measure.width(std::slice::from_ref(placed), size);
                if placed.code().is_some()
                    && let Some(at) = order.visual.get(shown_at)
                {
                    let code = line.start.saturating_add(*at);
                    marks.glyphs.push(Glyph {
                        line: index,
                        bytes: written.byte(code)..written.byte(code.saturating_add(1)),
                        quad: [x0, top, x1, top, x1, bottom, x0, bottom],
                    });
                }
                x0 = x1;
            }
        }
        if let Some([px, py]) = written.point {
            // Vertically first and horizontally within the line, which is the order the two
            // questions are asked in: a point below every line belongs to the last one, and a
            // point past the end of a line belongs to that line's end.
            let (bottom, top) = (baseline + descent, baseline + ascent);
            let dy = if py < bottom {
                bottom - py
            } else if py > top {
                py - top
            } else {
                0.0
            };
            let (boundary, dx) = nearest_boundary(measure, &shown, size, x, px);
            let at = order.logical_boundary(boundary);
            if nearest
                .is_none_or(|(best_y, best_x, _)| dy < best_y || (dy <= best_y && dx < best_x))
            {
                nearest = Some((dy, dx, line.start.saturating_add(at)));
            }
        }
        // §12.7.4.3's "positioning values it determines to be appropriate" are the *translation*
        // components, which are in the space the marks land in — so a position measured in the
        // space the matrix maps from is carried forward through the linear part that was divided
        // out. Under [`Frame::UPRIGHT`] the two spaces are one and this is `x` and `baseline`
        // unchanged.
        let [tx, ty] = frame.place([x, baseline]);
        let linear = frame.linear;
        let _ = writeln!(
            stream,
            "{} Tm",
            operands(&[linear[0], linear[1], linear[2], linear[3], tx, ty])?
        );
        show(stream, &shown);
    }
    marks.offset = nearest.map(|(_, _, code)| written.byte(code));
    Ok(marks)
}

/// The order one line's codes are displayed in: UAX #9's rules L1 and L2 over the levels of the
/// bytes each code came from (ADR 1413).
///
/// The identity for a value every character of which is left to right, which is every value
/// [`pdf_font::shaping::Paragraphs::new`] answers `None` for — so the arithmetic below reduces
/// to a line's logical order exactly and a Latin field is laid out as it always was.
///
/// The three questions a line is asked in logical terms — where a caret at an offset stands,
/// which offset a point lands on, what a range covers — are answered through it, and each uses
/// the convention the annex's reordering implies: a boundary is drawn at the edge of the code
/// after it on that code's own reading side, so a caret before a right-to-left letter stands at
/// its right edge.
pub(crate) struct Order {
    /// For each display position, the index into the line of the code shown there.
    pub(crate) visual: Vec<usize>,
    /// For each index into the line, its display position.
    position: Vec<usize>,
    /// For each index into the line, whether its level is odd.
    right_to_left: Vec<bool>,
}

impl Order {
    /// The order of the codes of `line`, whose levels are read from `written`'s paragraphs.
    fn of(codes: &[Placed], line: &std::ops::Range<usize>, written: Written) -> Self {
        let count = codes.len();
        let levels: Vec<u8> = match written.paragraphs {
            Some(paragraphs) => {
                let first = written.byte(line.start);
                let last = written.byte(line.end).max(first);
                let by_byte = paragraphs.line_levels(first..last);
                (line.start..line.end)
                    .map(|code| {
                        by_byte
                            .get(written.byte(code).saturating_sub(first))
                            .copied()
                            .unwrap_or_default()
                    })
                    .collect()
            }
            None => vec![0; count],
        };
        Self::from_levels(&levels)
    }

    /// The order of a line whose codes resolved to `levels`, one per code in logical order:
    /// rule L2, and the identity where every level is 0. `crate::rich_text`'s runs are ordered
    /// by it, so a line of several styles is reordered by the same arithmetic as a line of one.
    pub(crate) fn from_levels(levels: &[u8]) -> Self {
        let count = levels.len();
        let visual = if levels.iter().any(|level| *level > 0) {
            pdf_font::shaping::visual_order(levels)
        } else {
            (0..count).collect()
        };
        Self::from_visual(visual, levels)
    }

    /// The order of a line whose display order is `visual` — for each display position, the
    /// logical index shown there — and whose codes resolved to `levels`: a line whose tabs divide
    /// it into groups placed by their stops, each group in rule L2's order (ADR 1660).
    pub(crate) fn from_visual(visual: Vec<usize>, levels: &[u8]) -> Self {
        let count = levels.len();
        let mut position = vec![0; count];
        for (shown_at, index) in visual.iter().enumerate() {
            if let Some(slot) = position.get_mut(*index) {
                *slot = shown_at;
            }
        }
        Self {
            visual,
            position,
            right_to_left: levels.iter().map(|level| level % 2 == 1).collect(),
        }
    }

    /// The line's codes in display order.
    pub(crate) fn shown(&self, codes: &[Placed]) -> Vec<Placed> {
        self.visual
            .iter()
            .filter_map(|index| codes.get(*index).copied())
            .collect()
    }

    /// Whether the code at index `index` of the line reads right to left.
    fn reversed(&self, index: usize) -> bool {
        self.right_to_left.get(index).copied().unwrap_or(false)
    }

    /// How many displayed codes stand left of the boundary before logical index `at`.
    pub(crate) fn visual_boundary(&self, at: usize) -> usize {
        let count = self.visual.len();
        let position = |index: usize| self.position.get(index).copied().unwrap_or(count);
        if at < count {
            position(at).saturating_add(usize::from(self.reversed(at)))
        } else if let Some(last) = count.checked_sub(1) {
            position(last).saturating_add(usize::from(!self.reversed(last)))
        } else {
            0
        }
    }

    /// The logical boundary drawn `boundary` displayed codes from the left: [`Self::visual_boundary`]
    /// run backwards.
    pub(crate) fn logical_boundary(&self, boundary: usize) -> usize {
        let count = self.visual.len();
        let edge = |shown_at: usize, right_edge: bool| {
            let index = self.visual.get(shown_at).copied().unwrap_or(count);
            // A code's right edge is its logical start where it reads right to left.
            index.saturating_add(usize::from(self.reversed(index) != right_edge))
        };
        if boundary < count {
            edge(boundary, false)
        } else if let Some(last) = count.checked_sub(1) {
            edge(last, true)
        } else {
            0
        }
    }

    /// The runs of display positions a logical range of the line covers, as `[first, last)`.
    pub(crate) fn runs(&self, range: std::ops::Range<usize>) -> Vec<(usize, usize)> {
        let mut out: Vec<(usize, usize)> = Vec::new();
        for (shown_at, index) in self.visual.iter().enumerate() {
            if !range.contains(index) {
                continue;
            }
            match out.last_mut() {
                Some(run) if run.1 == shown_at => run.1 = shown_at.saturating_add(1),
                _ => out.push((shown_at, shown_at.saturating_add(1))),
            }
        }
        out
    }
}

/// The boundary between two glyphs a point is nearest, within one line already positioned.
///
/// The index of the code the boundary is *before*, and how far the point was from it. Walked
/// rather than solved because the advance of a code is the font's and the running total is the
/// same one [`Measure::width`] sums — a boundary found by any other arithmetic would be a second
/// opinion about where the glyphs are.
fn nearest_boundary(
    measure: &Measure,
    codes: &[Placed],
    size: f32,
    x: f32,
    point: f32,
) -> (usize, f32) {
    let mut at = x;
    let mut best = ((point - x).abs(), 0_usize);
    for (index, code) in codes.iter().enumerate() {
        at += measure.width(std::slice::from_ref(code), size);
        let distance = (point - at).abs();
        if distance < best.0 {
            best = (distance, index.saturating_add(1));
        }
    }
    (best.1, best.0)
}

/// What a question asked of the layout, in the appearance's own coordinates.
///
/// Three answers from one walk, because they are three views of the same placement: where the
/// next glyph goes, which glyph boundary a point is nearest, and the boxes a range of the value
/// occupies. [`LaidOut`] carries them out.
#[derive(Default)]
struct Marks {
    caret: Option<Caret>,
    offset: Option<usize>,
    /// One shape per line the range touches, as four corners — anticlockwise from the top left of
    /// the line's own box. Four corners rather than two, because [`Frame`] can shear and a
    /// rectangle sheared is a parallelogram; a bounding box would be a silent overstatement of
    /// what a host highlights.
    selection: Vec<[f32; 8]>,
    /// Each glyph placed, as [`LaidOut::glyphs`] states them.
    glyphs: Vec<Glyph>,
    advance: f32,
}

/// What is being written out, beside the box and the metrics it is written into.
///
/// The codes a line's range indexes, the frame the `/DA`'s own text matrix puts the layout in,
/// and the three questions [`Asked`] carries — the first two of them already translated from
/// bytes into code indices by [`encode`], because that is the space a line is measured in.
#[derive(Clone, Copy)]
struct Written<'a> {
    codes: &'a [Placed],
    caret: Option<usize>,
    selection: Option<(usize, usize)>,
    point: Option<[f32; 2]>,
    /// Whether [`Asked::glyphs`] asked where each glyph went.
    glyphs: bool,
    /// Which byte of the value each code came from, from [`Encoded::offsets`].
    offsets: &'a [usize],
    /// UAX #9's resolution of the value, `None` where every character is left to right.
    paragraphs: Option<&'a pdf_font::shaping::Paragraphs<'a>>,
    /// What [`Frame`] the lengths around this one are measured under, and whose linear part is
    /// written into every `Tm` below.
    frame: Frame,
}

impl Written<'_> {
    /// The byte of the value a code index stands at.
    ///
    /// The last entry for an index past the end, which is what [`encode`] put there: a point past
    /// the last glyph is the end of the value. Zero where no offsets were collected, which cannot
    /// happen for a caller that asked for a point and is answered without a panic rather than with
    /// one.
    fn byte(self, code: usize) -> usize {
        self.offsets
            .get(code)
            .or_else(|| self.offsets.last())
            .copied()
            .unwrap_or_default()
    }
}

/// Whether the laid-out value needs more room than the box gives, on the axis §12.7.5.3 names.
///
/// > If set, the field shall not scroll (horizontally for single-line fields, vertically for
/// > multiple-line fields) to accommodate more text than fits within its annotation rectangle.
///
/// One axis per shape, because that is what the sentence states. The measurements are the ones
/// [`write_lines`] and [`comb`] use to place the text, deliberately: a question answered with a
/// different formula from the one that draws would say a value fits and then clip it.
///
/// A comb field is a third case the sentence does not spell out, and Table 231's own rule for
/// bit 25 settles it — the box is divided into `/MaxLen` positions and "the text is laid out
/// into those combs", so the room is a count rather than a length.
fn overflows(
    measure: &Measure,
    codes: &[Placed],
    lines: &[std::ops::Range<usize>],
    size: f32,
    request: &Request,
    stack: Stack,
) -> bool {
    match request.shape {
        Shape::Comb(cells) => {
            lines
                .iter()
                .flat_map(|line| line_codes(codes, line))
                .filter(|placed| !matches!(placed, Placed::Break))
                .count()
                .saturating_sub(usize::try_from(cells).unwrap_or(usize::MAX))
                > 0
        }
        // The room the one line actually got, which is the box's own side under every matrix
        // but a turn off both of its axes, and the chord through the centred baseline under that
        // one.
        Shape::SingleLine => lines.iter().enumerate().any(|(index, line)| {
            measure.width(line_codes(codes, line), size) > stack.at(size, lines.len(), index).1
        }),
        // Table 231 is §12.7.5.3's alone and reaches no choice field, so no flag asks this
        // question of a list box — and the answer it would want is *no* either way: §12.7.5.4
        // makes the control "a scrollable list box" and Table 234's `/TI` says which option its
        // window starts at, so more options than the box holds is the arrangement the clause
        // describes rather than a value that will not fit.
        Shape::ListBox => false,
        // The same height [`write_lines`] lays out: one ascent above the first baseline, one
        // descent below the last, and a leading between each pair.
        Shape::Multiline => {
            let ascent = stack.metrics.ascent * size;
            let descent = stack.metrics.descent * size;
            stack
                .leading(size)
                .mul_add(count(lines.len().saturating_sub(1)), ascent - descent)
                > stack.room.height()
        }
    }
}

/// Breaks a run of codes into lines that fit a width.
///
/// Table 231's Multiline flag says only that "the field may contain multiple lines of text"
/// and nothing about where a line ends, so this is a layout rule of the kind the clause hands
/// to the processor: break at the last space that fits, and where a single word does not fit,
/// break inside it rather than let it run out of the box. An explicit line break in the value
/// always ends a line.
///
/// The running width is carried rather than remeasured, which is what keeps this linear:
/// [`auto_size`] runs it twenty-one times, and a value is a `/V` a document states, so an
/// implementation that measured the whole line per character would turn a long field value
/// into a quadratic cost twenty-one times over. Principle 3's rule about a document's own
/// numbers driving a loop.
fn wrap(
    measure: &Measure,
    codes: &[Placed],
    size: f32,
    stack: Stack,
) -> Vec<std::ops::Range<usize>> {
    let mut lines = Vec::new();
    let mut start = 0_usize;
    let mut last_space: Option<usize> = None;
    let mut reached = 0.0_f32;
    // The room the line being built will have. A block of wrapped lines starts at the top of the
    // box whatever the count, so the baseline of line *n* is known before line *n* exists — which
    // is what lets a chord that changes from line to line be a width here rather than a second
    // pass (ADR 1247).
    let mut width = stack.at(size, 0, 0).1;

    for (index, code) in codes.iter().enumerate() {
        if matches!(code, Placed::Break) {
            lines.push(start..index);
            width = stack.at(size, 0, lines.len()).1;
            start = index.saturating_add(1);
            last_space = None;
            reached = 0.0;
            continue;
        }
        reached += measure.width(std::slice::from_ref(code), size);
        if matches!(code, Placed::Space(_)) {
            last_space = Some(index.saturating_add(1));
        }
        if reached <= width || index.saturating_sub(start) == 0 {
            continue;
        }
        // Past the edge: break at the last space if there was one, otherwise between the
        // last two codes.
        let at = last_space.unwrap_or(index);
        lines.push(start..at);
        width = stack.at(size, 0, lines.len()).1;
        reached = measure.width(codes.get(at..=index).unwrap_or_default(), size);
        start = at;
        last_space = None;
    }
    lines.push(start..codes.len());
    lines
}

/// How many codes of line `index` are placed by `/Q` and measured against the room: all of them,
/// but for the spaces at the end of a line [`wrap`] broke.
///
/// The break stands for those spaces, so a line quadded with them ends short of the edge its
/// neighbours reach by what nobody can see, and `crate::rich_text`'s layout keeps none at a line's
/// end either. They stay in the line's codes, which is what the caret and the selection count by.
/// Spaces before a line break of the value's own, and at the value's end, are what was typed and
/// are measured.
fn seen_of(codes: &[Placed], lines: &[std::ops::Range<usize>], index: usize) -> usize {
    let Some(line) = lines.get(index) else {
        return 0;
    };
    let codes = line_codes(codes, line);
    // A line break occupies an index of its own, so only a broken line meets the next one.
    let broken = lines
        .get(index.saturating_add(1))
        .is_some_and(|next| next.start == line.end);
    if !broken {
        return codes.len();
    }
    codes
        .iter()
        .rposition(|code| !matches!(code, Placed::Space(_)))
        .map_or(0, |last| last.saturating_add(1))
}

/// Breaks a run of codes at its line breaks and nowhere else.
///
/// [`wrap`] without the width, and the difference is the whole of what a list is: §12.7.5.4's
/// options are separate *items*, so an option too wide for the box is clipped by the box's own
/// clip rather than continued on the next line. Rewrapping it would show the array as holding
/// more entries than it does, against the sentence that makes each option "a text string that
/// shall be displayed on the screen" — one string, one item, one line.
fn hard_lines(codes: &[Placed]) -> Vec<std::ops::Range<usize>> {
    let mut lines = Vec::new();
    let mut start = 0_usize;
    for (index, code) in codes.iter().enumerate() {
        if matches!(code, Placed::Break) {
            lines.push(start..index);
            start = index.saturating_add(1);
        }
    }
    lines.push(start..codes.len());
    lines
}

/// The codes of one line, from the range [`wrap`] produced.
///
/// Empty for a range no slice of `codes` answers, which cannot happen for a range this module
/// produced — every one of them is built from the same slice's own indices — and which is
/// answered without a panic rather than with one.
fn line_codes<'a>(codes: &'a [Placed], line: &std::ops::Range<usize>) -> &'a [Placed] {
    codes.get(line.clone()).unwrap_or_default()
}

/// Lays one character per comb, as §12.7.5.3's Table 231 bit 25 states.
///
/// > If set, the field shall be automatically divided into as many equally spaced positions,
/// > or combs , as the value of MaxLen , and the text is laid out into those combs.
///
/// The clause states the division and the one-per-comb rule. Where in its comb a character
/// sits is a layout rule, and centring it is the choice made here — a comb is a box drawn for
/// one character, and any other position would put the character against one of its edges.
/// Quadding chooses which combs are used when the value is shorter than `/MaxLen`.
///
/// **The cells are divided out of the box in the space the `/DA`'s `Tm` maps from**, and each
/// cell's `Tm` carries that matrix's linear part, exactly as a line's does. Bit 25 decides where
/// a character sits; §12.7.4.3 decides what space it sits in, and replaces the translation only.
fn comb(
    stream: &mut String,
    measure: &Measure,
    written: Written,
    size: f32,
    cell_count: u32,
    request: &Request,
    stack: Stack,
) -> Result<Marks, NonFinite> {
    let frame = written.frame;
    let cells = count(usize::try_from(cell_count).unwrap_or(usize::MAX)).max(1.0);
    let codes = written.codes;
    // The value in display order (ADR 1413), the one line a comb has; cells are filled left to
    // right with it, so a right-to-left value reads right to left across its cells.
    let order = Order::of(codes, &(0..codes.len()), written);
    let displayed = order.shown(codes);
    let shown: Vec<Placed> = displayed
        .iter()
        .copied()
        .filter(|placed| !matches!(placed, Placed::Break))
        .collect();
    let used = count(shown.len());
    // How many drawn characters stand left of each boundary among the displayed codes, counted
    // once: a pointer's hit and every selection run ask it per boundary, and counting afresh each
    // time was quadratic in a value `MAX_CODES` long (review 2496's B15, ADR 5927). It never
    // decreases, which is what lets the hit below look a count up by bisection.
    let before: Vec<usize> = std::iter::once(0)
        .chain(displayed.iter().scan(0_usize, |drawn, placed| {
            if !matches!(placed, Placed::Break) {
                *drawn = drawn.saturating_add(1);
            }
            Some(*drawn)
        }))
        .collect();
    // not a repair: a boundary past the last code counts every drawn character, as the slice
    //   to the end did; `before` always holds its leading zero.
    let cells_before =
        |boundary: usize| before.get(boundary).or(before.last()).copied().unwrap_or(0);

    let first = match request.quadding {
        Quadding::Left => 0.0,
        Quadding::Centred => ((cells - used) * 0.5).max(0.0).floor(),
        Quadding::Right => (cells - used).max(0.0),
    };
    // A comb field is single-line by Table 231's own rule for bit 25 — it "[m]ay be set only if
    // … the Multiline, Password, and FileSelect flags are clear" — so there is one baseline, and
    // it is the centred one [`Stack`] gives a single line. The cells are therefore divided out of
    // the room *that* baseline has, which is the box's own side under every matrix but a turn off
    // both of its axes, and the chord through the centre under that one (ADR 1247).
    let baseline = stack.baseline(size, 1, 0);
    let (start, width) = stack.room.at(baseline);
    let cell = width / cells;
    let linear = frame.linear;
    for (index, code) in shown.iter().enumerate() {
        let slot = first + count(index);
        let advance = measure.width(std::slice::from_ref(code), size);
        let x = cell.mul_add(slot, (cell - advance) * 0.5) + start;
        let [tx, ty] = frame.place([x, baseline]);
        let _ = writeln!(
            stream,
            "{} Tm",
            operands(&[linear[0], linear[1], linear[2], linear[3], tx, ty])?
        );
        show(stream, std::slice::from_ref(code));
    }

    let (bottom, top) = (
        baseline + stack.metrics.descent * size,
        baseline + stack.metrics.ascent * size,
    );
    // Everything below is stated in *cells*, because Table 231 bit 25 divides the box into
    // positions and puts one character in each: the place a person is about to type into is a
    // cell and not a gap between glyphs, and so is the place a click lands on and the run a
    // selection covers. `edge` is the left side of the comb a slot names, clamped to the box —
    // a position past the last cell stays on the right edge, which is where the value has
    // stopped fitting.
    let slot_of = |at: usize| first + count(cells_before(order.visual_boundary(at)));
    let edge = |slot: f32| cell.mul_add(slot.min(cells), 0.0) + start;

    let caret = written.caret.map(|at| Caret {
        from: [edge(slot_of(at)), bottom],
        to: [edge(slot_of(at)), top],
    });
    let mut selection = Vec::new();
    if let Some((from, to)) = written.selection {
        for (left, right) in order.runs(from..to) {
            let (x0, x1) = (
                edge(first + count(cells_before(left))),
                edge(first + count(cells_before(right))),
            );
            if x1 > x0 {
                selection.push([x0, top, x1, top, x1, bottom, x0, bottom]);
            }
        }
    }
    // Each glyph as the cell it stands in, which is what Table 231 bit 25 makes its position.
    let glyphs = if written.glyphs {
        comb_glyphs(&displayed, &order, written, |cell_at| {
            let (x0, x1) = (
                edge(first + count(cell_at)),
                edge(first + count(cell_at.saturating_add(1))),
            );
            [x0, top, x1, top, x1, bottom, x0, bottom]
        })
    } else {
        Vec::new()
    };
    let mut offset = None;
    if let Some([point, _]) = written.point {
        // The nearest cell edge, and then the code that cell holds. A comb is single-line by the
        // same rule, so the vertical half of the question does not arise.
        let mut nearest = (0_usize, (point - edge(first)).abs());
        for index in 1..=shown.len() {
            let distance = (point - edge(first + count(index))).abs();
            if distance < nearest.1 {
                nearest = (index, distance);
            }
        }
        // Back from a count of *shown* characters to a boundary among the displayed codes, which
        // differ by the line breaks a comb does not lay out, and from there to the value's order.
        let boundary = before.partition_point(|&drawn| drawn < nearest.0);
        let boundary = if before.get(boundary) == Some(&nearest.0) {
            boundary
        } else {
            displayed.len()
        };
        offset = Some(written.byte(order.logical_boundary(boundary)));
    }
    Ok(Marks {
        caret,
        offset,
        selection,
        glyphs,
        // A comb occupies the cells Table 231 bit 25 divides the box into rather than the sum of
        // its advances, so the width it fills is the box's own up to the last cell it reached.
        advance: edge(slot_of(codes.len())) - start,
    })
}

/// A comb's glyphs, each the cell `cell` gives for its count of drawn characters before it.
///
/// `displayed` is the value in display order, line breaks included because [`Order`] indexes
/// them; a break takes no cell, as [`comb`] lays none out for it.
fn comb_glyphs(
    displayed: &[Placed],
    order: &Order,
    written: Written,
    cell: impl Fn(usize) -> [f32; 8],
) -> Vec<Glyph> {
    let mut glyphs = Vec::new();
    let mut cell_at = 0_usize;
    for (shown_at, placed) in displayed.iter().enumerate() {
        if placed.code().is_none() {
            continue;
        }
        if let Some(at) = order.visual.get(shown_at) {
            glyphs.push(Glyph {
                line: 0,
                bytes: written.byte(*at)..written.byte(at.saturating_add(1)),
                quad: cell(cell_at),
            });
        }
        cell_at = cell_at.saturating_add(1);
    }
    glyphs
}

/// Writes one run of codes as a `Tj` with a literal string operand.
///
/// §7.3.4.2's three characters that shall be escaped inside a literal string — the
/// parentheses and the reverse solidus — plus every byte outside the printable ASCII range as
/// a three-digit octal escape, which the same subclause defines and which keeps the stream
/// free of bytes a text editor would mangle.
///
/// **A code is its bytes rather than a byte**, which is §9.7.6.2's doing: a composite font's
/// code is one to four bytes, most significant first, and the interpreter reading this stream
/// back splits the operand by the same `CMap`'s codespace ranges that produced the code. A
/// two-byte code written as one byte would decode to something else entirely, which is the
/// failure this function had while nothing could produce such a code.
pub(crate) fn show(stream: &mut String, codes: &[Placed]) {
    stream.push('(');
    for code in codes.iter().filter_map(|placed| placed.code()) {
        push_code(stream, code);
    }
    stream.push_str(") Tj\n");
}

/// The same codes as §9.4.3's `TJ`, each after the number `before` holds for it — the rich text
/// layout's pair kerning (ADR 1682) — a zero written as nothing.
///
/// # Errors
///
/// [`NonFinite`] for an adjustment §7.3.3 has no syntax for.
pub(crate) fn show_adjusted(
    stream: &mut String,
    codes: &[Placed],
    before: &[f32],
) -> Result<(), NonFinite> {
    stream.push('[');
    let mut open = false;
    for (index, code) in codes.iter().filter_map(|placed| placed.code()).enumerate() {
        let number = before.get(index).copied().unwrap_or(0.0);
        if number != 0.0 {
            if open {
                stream.push(')');
                open = false;
            }
            let _ = write!(stream, " {} ", operands(&[number])?);
        }
        if !open {
            stream.push('(');
            open = true;
        }
        push_code(stream, code);
    }
    if open {
        stream.push(')');
    }
    stream.push_str("] TJ\n");
    Ok(())
}

/// Operands in §7.3.3's syntax, through `pdf_syntax::write`'s formatter, separated by spaces.
///
/// The layout's numbers come from a `/Rect`, a `/DA` and a font's metrics that [`lay_out`] reads
/// as finite, and its arithmetic can still leave `f32`'s range — an edge at `f32::MAX` less one at
/// `-f32::MAX` — so an infinity or a NaN refuses the layout ([`Owed::NonFinite`]) rather than
/// being written as `inf` (ADR 3686).
pub(crate) fn operands(values: &[f32]) -> Result<String, NonFinite> {
    let written = values
        .iter()
        .map(|value| pdf_syntax::write::real_number_f32(*value))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(written.join(" "))
}

/// One code's bytes as a literal string's, escaped where §7.3.4.2 requires.
fn push_code(stream: &mut String, code: pdf_font::Code) {
    for byte in code_bytes(code) {
        match byte {
            b'(' | b')' | b'\\' => {
                stream.push('\\');
                stream.push(char::from(byte));
            }
            0x20..=0x7e => stream.push(char::from(byte)),
            other => {
                let _ = write!(stream, "\\{other:03o}");
            }
        }
    }
}

/// A code's bytes, most significant first, as many of them as §9.7.6.2 gives it.
///
/// > A sequence of one or more bytes shall be extracted from the string and matched against the
/// > codespace ranges in the CMap.
///
/// The inverse of that extraction, and the only place this crate turns a code back into the
/// bytes a string states it with. A simple font's code is one byte by §9.7.1, which is the same
/// arithmetic with a length of one.
fn code_bytes(code: pdf_font::Code) -> impl Iterator<Item = u8> {
    let value = code.value().to_be_bytes();
    let length = usize::from(code.length()).min(value.len());
    // The low `length` bytes, which is where `value_of` put them.
    value
        .into_iter()
        .skip(value.len().saturating_sub(length))
        .take(length)
}

/// A parsed `/DA` string (§12.7.4.3, Table 228).
///
/// Issue #318 (published on pdf-issues.pdfa.org, ISO approved) names the string a *byte* string,
/// so the clause's first sentence reads *The default appearance byte string (DA) contains any
/// graphics state or text state operators needed to establish the graphics state parameters, such
/// as text size and colour, for displaying the field's variable text.*
pub(crate) struct DefaultAppearance {
    /// The operators to replay verbatim, in order, minus the `Tm` and anything the clause
    /// does not permit here.
    pub(crate) operators: String,
    /// The `Tf`'s first operand, as the bytes §7.3.5 makes a name.
    pub(crate) font: Option<pdf_syntax::Name>,
    /// The `Tf`'s second operand; `Some(0.0)` is the clause's auto-size request.
    pub(crate) size: Option<f32>,
    /// The same operand as the lexer read it, before [`as_number`] narrows it to lay text out:
    /// what a writer that restates the producer's `Tf` writes, so that a size past `f32`'s range
    /// is restated as the number it was rather than as an infinity.
    pub(crate) size_as_stated: Option<f64>,
    /// The one `Tm` the string may carry, whose translation this module replaces.
    matrix: Option<[f32; 6]>,
    /// `TL`, which decides the distance between lines when the string sets one.
    leading: Option<f32>,
    /// `Tc`, `Tw` and `Tz`, which change how wide the text measures.
    pub(crate) character_spacing: f32,
    /// `Tw`.
    pub(crate) word_spacing: f32,
    /// `Tz`, as a factor.
    pub(crate) horizontal_scaling: f32,
}

/// The operators §12.7.4.3 admits in a `/DA`.
///
/// > Only operators that are allowed within text objects shall occur in this string
///
/// Table 50's three categories Figure 9 admits inside a text object and a `/DA` can carry:
/// text state, colour, and general graphics state. `q` and `Q` are excluded although Table 50
/// files them under the third — Figure 9 places them at the page description level, and an
/// unbalanced one inside the stream written here would leak into the rest of the page.
/// Text-positioning and text-showing operators are excluded because this module supplies them:
/// a `Tj` in a `/DA` would draw the string twice.
///
/// **Marked content is admitted inside a text object and is not on this list**, which is a
/// documented choice rather than an oversight. Errata Collection 3 strikes §14.6.1's "\[t]hey may
/// not occur within a graphics object" (Issue #335) and states outright that a marked-content
/// sequence may appear "within a text object", so Figure 9 no longer excludes `BMC`, `BDC`,
/// `EMC`, `MP` and `DP` from where a `/DA` runs — and this list drops them, silently, on the
/// older reading. What is lost is nothing: this module replays a `/DA`'s operators into the
/// appearance stream it builds, and a bracket round the text it draws marks a sequence nothing
/// downstream of here reads. Admitting them would have to carry the nesting as well, because an
/// unbalanced `BDC` would leak into the rest of the stream exactly as `q` would.
const PERMITTED: [&[u8]; 27] = [
    b"Tc", b"Tw", b"Tz", b"TL", b"Tr", b"Ts", b"CS", b"cs", b"SC", b"SCN", b"sc", b"scn", b"G",
    b"g", b"RG", b"rg", b"K", b"k", b"w", b"J", b"j", b"M", b"d", b"ri", b"i", b"gs", b"Tf",
];

impl DefaultAppearance {
    /// The colour its letters are set in: the last `g`, `rg` or `k` of the string (§8.6.8), and black where
    /// it has none.
    pub(crate) fn ink(&self) -> [f32; 3] {
        let words: Vec<&str> = self.operators.split_ascii_whitespace().collect();
        let stated = words.iter().enumerate().rev().find_map(|(at, word)| {
            let (space, operands) = match *word {
                "g" => (crate::colour::ColourSpace::Gray, 1),
                "rg" => (crate::colour::ColourSpace::Rgb, 3),
                "k" => (crate::colour::ColourSpace::Cmyk, 4),
                _ => return None,
            };
            let components = words
                .get(at.checked_sub(operands)?..at)?
                .iter()
                .map(|number| number.parse::<f32>().ok())
                .collect::<Option<Vec<f32>>>()?;
            Some(space.to_rgb(&components))
        });
        stated.map_or([0.0; 3], |colour| [colour.r, colour.g, colour.b])
    }

    /// The `Tf`'s size, as the layouts read it.
    ///
    /// ISO 32000-2 §12.7.4.3: the `/DA` string "shall include a Tf (text font) operator along
    /// with its two operands, font and size". A `Tf` whose second operand is no number states no
    /// size, and the layouts auto-size it as the clause auto-sizes a size of zero: that reading
    /// is logged as `FIELD_ENTRY_UNUSABLE`, at the file, because a layout is handed the field's
    /// strings and not its object.
    pub(crate) fn size_read(&self, document: &Document) -> Option<f32> {
        if self.size.is_none() {
            document.record_repair(
                &crate::repair::FIELD_ENTRY_UNUSABLE,
                pdf_syntax::Site::WholeFile,
            );
        }
        self.size
    }

    /// Reads a `/DA` string into the parts this module needs and the rest to replay.
    pub(crate) fn parse(bytes: &[u8]) -> Self {
        let mut parsed = Self {
            operators: String::new(),
            font: None,
            size: None,
            size_as_stated: None,
            matrix: None,
            leading: None,
            character_spacing: 0.0,
            word_spacing: 0.0,
            // §9.3.4's `Tz` is "a percentage of the normal width", and Table 102's initial
            // value is 100. Issue #376 says the same thing from the operand's side — Th is the
            // normalized value of Tz's operand, whose default of 100% is a scaling value of 1.0
            // — which is what this field holds. **The clause number said §9.3.5**, which is
            // leading, and a citation that names a clause the standard *has* passes the
            // conformance gate however wrong it is.
            horizontal_scaling: 1.0,
        };

        let mut lexer = Lexer::new(bytes);
        let mut operands: Vec<Token<'_>> = Vec::new();
        let mut source = String::new();
        while let Some(token) = lexer.next_token() {
            let Token::Keyword(word) = &token else {
                write(&mut source, &token);
                operands.push(token);
                continue;
            };
            parsed.take(word, &operands, &source);
            operands.clear();
            source.clear();
        }
        parsed
    }

    /// Applies one operator and its operands.
    fn take(&mut self, operator: &[u8], operands: &[Token<'_>], source: &str) {
        let number = |index: usize| operands.get(index).and_then(as_number);
        match operator {
            b"Tf" => {
                // The clause names the operands in order: "a Tf (text font) operator along
                // with its two operands, font and size".
                // **Bytes, not text.** The lexer has already expanded §7.3.5's `#xx`, so what
                // arrives here is the name itself, and it stays that way all the way to the
                // `/DR` probe: a name outside UTF-8 folded to a `String` here missed the font
                // the document defined, and two such names became one (ADR 0453).
                self.font = operands.first().and_then(|token| match token {
                    Token::Name(name) => Some(pdf_syntax::Name::new(name.as_slice())),
                    _ => None,
                });
                self.size = number(1);
                self.size_as_stated = operands.get(1).and_then(|token| match token {
                    Token::Integer(value) => i32::try_from(*value).ok().map(f64::from),
                    Token::Real(value) => Some(*value),
                    _ => None,
                });
                // Replayed by the caller with the resolved size, so it is not passed through.
                return;
            }
            b"Tm" if operands.len() >= 6 => {
                let mut matrix = [0.0; 6];
                for (slot, index) in matrix.iter_mut().zip(0..6) {
                    *slot = number(index).unwrap_or_default();
                }
                self.matrix = Some(matrix);
                return;
            }
            b"TL" => self.leading = number(0).filter(|value| *value > 0.0),
            b"Tc" => self.character_spacing = number(0).unwrap_or_default(),
            b"Tw" => self.word_spacing = number(0).unwrap_or_default(),
            b"Tz" => self.horizontal_scaling = number(0).unwrap_or(100.0) / 100.0,
            _ => {}
        }
        if !PERMITTED.contains(&operator) {
            return;
        }
        self.operators.push_str(source);
        self.operators.push_str(&String::from_utf8_lossy(operator));
        self.operators.push('\n');
    }
}

/// A `/DA` string with each resource it names called what `called` answers for its category in
/// Table 34 and its name; the string as it stands where every name is kept.
///
/// For a default appearance that moves to a form whose `/DR` files the resource under another
/// name. The operators that name one are Table 103's `Tf`, Table 56's `gs`, and Table 73's `CS`
/// and `cs`, by their first operand, and `SCN` and `scn` by a last one that is a name.
pub(crate) fn with_resources_renamed(
    stated: &[u8],
    mut called: impl FnMut(&'static str, &pdf_syntax::Name) -> pdf_syntax::Name,
) -> Vec<u8> {
    let mut out = String::new();
    let mut operands: Vec<Token<'_>> = Vec::new();
    let mut changed = false;
    let mut lexer = Lexer::new(stated);
    while let Some(token) = lexer.next_token() {
        let Token::Keyword(word) = &token else {
            operands.push(token);
            continue;
        };
        let operator: &[u8] = word;
        let named = match operator {
            b"Tf" => Some(("Font", 0)),
            b"gs" => Some(("ExtGState", 0)),
            b"CS" | b"cs" => Some(("ColorSpace", 0)),
            b"SCN" | b"scn" => Some(("Pattern", operands.len().saturating_sub(1))),
            _ => None,
        };
        for (index, operand) in operands.drain(..).enumerate() {
            if let (Some((category, at)), Token::Name(bytes)) = (named, &operand)
                && at == index
                // §8.6.3's families that take no parameters are no resource's names.
                && !(category == "ColorSpace"
                    && matches!(
                        bytes.as_slice(),
                        b"DeviceGray" | b"DeviceRGB" | b"DeviceCMYK" | b"Pattern"
                    ))
            {
                let name = pdf_syntax::Name::new(bytes.as_slice());
                let here = called(category, &name);
                changed |= here != name;
                let _ = write!(out, "/{} ", here.escaped());
            } else {
                write(&mut out, &operand);
            }
        }
        out.push_str(&String::from_utf8_lossy(operator));
        out.push(' ');
    }
    if changed {
        out.truncate(out.trim_end().len());
        out.into_bytes()
    } else {
        stated.to_vec()
    }
}

/// Writes one operand back out in the syntax it came in.
fn write(out: &mut String, token: &Token<'_>) {
    match token {
        Token::Integer(value) => {
            let _ = write!(out, "{value} ");
        }
        Token::Real(value) => {
            // The lexer holds every literal at a finite double (ADR 3683), so a real it read is
            // never refused; were one refused, the operand would be dropped, not respelled.
            if let Ok(text) = real_operand(*value) {
                out.push_str(&text);
                out.push(' ');
            }
        }
        // The other name this module writes, and it had the same two defects as the `Tf`
        // operand: a `/DA` may set a colour space with `cs`, a graphics state with `gs` or a
        // pattern with `scn`, and each of those operands is a name the *document* invented and
        // this module replays into the stream it builds. Folded to text it named something else;
        // written raw it broke the token. `Name::escaped` is §7.3.5 in one place for both.
        Token::Name(name) => {
            let _ = write!(
                out,
                "/{} ",
                pdf_syntax::Name::new(name.as_slice()).escaped()
            );
        }
        Token::ArrayOpen => out.push_str("[ "),
        Token::ArrayClose => out.push_str("] "),
        // A `/DA` holds graphics and text state operators, whose operands are numbers, names
        // and the one array a `d` takes. A string, a dictionary or a brace belongs to no
        // operator this module replays, and dropping it keeps the stream well formed.
        _ => {}
    }
}

/// A real operand in §7.3.3's syntax, through `pdf_syntax::write`'s formatter.
///
/// ISO 32000-2 §7.3.3:
///
/// > A real value shall be written as one or more decimal digits with an optional sign and a
/// > leading, trailing, or embedded PERIOD (2Eh) (decimal point).
///
/// The value is the `f64` the lexer read, written whole — never narrowed to the `f32` this module
/// lays text out in, because a real past `f32`'s range is §7.3.3 syntax (Annex C's Table C.1,
/// which names that range, is informative) and narrowed it would be written `inf`, an operator
/// token rather than a number. The formatter writes the shortest decimal that reads back as the
/// same double and never an exponent, so every finite value is written as itself. A literal past
/// `f64`'s own range reaches here already finite — the lexer holds it at the nearest double,
/// `f64::MAX` with its sign — and is written as that many digits (ADR 3683).
///
/// # Errors
///
/// An infinity or a NaN, which §7.3.3 cannot spell (ADR 6925).
pub(crate) fn real_operand(value: f64) -> Result<String, NonFinite> {
    pdf_syntax::write::real_number(value)
}

/// A token's value as a number, for an operand.
///
/// An integer beyond `i32` is not a text size, a spacing or a matrix element on any page, so
/// narrowing it before widening loses nothing a `/DA` can legitimately state.
fn as_number(token: &Token<'_>) -> Option<f32> {
    match token {
        Token::Integer(value) => i32::try_from(*value).ok().map(|value| narrow(value.into())),
        Token::Real(value) => Some(narrow(*value)),
        _ => None,
    }
}

/// A count of lines, characters or combs as a number to multiply a length by.
///
/// Saturating at `u16::MAX` rather than casting: past sixty-five thousand lines the layout is
/// off the page whatever the arithmetic says, and an exact conversion keeps every number in
/// this module free of a lossy cast.
pub(crate) fn count(value: usize) -> f32 {
    f32::from(u16::try_from(value).unwrap_or(u16::MAX))
}

pub(crate) fn narrow(value: f64) -> f32 {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a text size or coordinate outside f32's range cannot place anything on a page"
    )]
    {
        value as f32
    }
}

/// Reads an entry as a §7.9.2.2 text string, from the first dictionary that states one.
pub(crate) fn string(document: &Document, sources: &[&Dictionary], key: &str) -> Option<String> {
    sources.iter().find_map(|source| {
        document
            .get_key(source, key)
            .as_string()
            .map(pdf_syntax::text_string)
    })
}

/// Reads an entry as raw bytes, from the first dictionary that states one.
///
/// A `/DA` is a *string* rather than a text string (Table 228), so its bytes are content
/// stream syntax and are not decoded.
pub(crate) fn bytes(document: &Document, sources: &[&Dictionary], key: &str) -> Option<Vec<u8>> {
    sources.iter().find_map(|source| {
        document
            .get_key(source, key)
            .as_string()
            .map(<[u8]>::to_vec)
    })
}

/// Resolves an object to a text string, following an array's first element.
///
/// §12.7.5.4: a choice field's value "is a text string representing the selected item" and,
/// where more than one is selected, "an array of such strings".
///
/// **A stream is the second spelling of the same value**, and §12.7.5.3 states it in prose
/// rather than in a table's type cell:
///
/// Issue #392 (published on pdf-issues.pdfa.org, ISO approved) opens the sentence with a
/// condition, *If the field has a value other than null, the field's text shall be held* —
///
/// > field's text shall be held in a text string (or, beginning with PDF 1.5, a stre am) in the
/// > V (value) entry of the field dictionary. The contents of this text string or stream shall
/// > be used to construct an appearance stream for displaying the field
///
/// §7.9.3 says what the second form is — a stream "whose unencoded bytes shall meet the same
/// requirements as a text string … with respect to encoding, byte order, and lead bytes" — so
/// the filter runs first and §7.9.2.2's prefixes are looked for in the decoded data, which is
/// the order [`crate::popup::rich_text`] reads Table 172's `/RC` in. The stream's size is the
/// document's own [`pdf_syntax::Document::decoded_stream_data`] budget and nothing narrower:
/// a value longer than this module lays out is reported as [`Owed::Truncated`] rather than
/// silently shortened here.
///
/// The array is read one level deep, which is all the clause states: an item that is itself an array
/// is no text string, so it is passed over rather than followed, and an array that holds itself
/// states no value (ADR 9536).
pub(crate) fn value_text(document: &Document, value: &Object) -> Option<String> {
    match document.resolve(value) {
        Object::Array(items) => items
            .iter()
            .find_map(|item| stated_text(document, &document.resolve(item))),
        stated => stated_text(document, &stated),
    }
}

/// A resolved text string or text stream as text, or `None` for any other object.
fn stated_text(document: &Document, stated: &Object) -> Option<String> {
    match stated {
        Object::String(bytes) => Some(pdf_syntax::text_string(bytes)),
        Object::Stream(stream) => Some(pdf_syntax::text_string(
            &document.decoded_stream_data(stream)?,
        )),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{MACHINE_FACE, SubsetNames, for_a_file, machine_font};
    use pdf_syntax::{Dictionary, Name, Object};

    /// ISO 32000-2 §9.9.2: "different subsets of the same font in the same PDF file shall have
    /// different tags". A program named through the record keeps its name the second time it is
    /// written, moves to the next tag where another program took the name or the file states
    /// it, and a name with no tag is no subset's.
    #[test]
    fn a_program_named_through_the_record_passes_over_every_other_subsets_tag() {
        let document = pdf_syntax::Document::open(
            b"%PDF-1.7\n1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n2 0 obj\n<< /Type \
              /Pages /Kids [] /Count 0 /Stated << /BaseFont /AAAAAA+Stated >> >>\nendobj\n\
              trailer\n<< /Root 1 0 R >>\n%%EOF\n"
                .to_vec(),
        )
        .expect("the fixture opens");
        let mut names = SubsetNames::default();
        assert_eq!(
            names.name_program(&document, "AAAAAA+Face", b"one"),
            "AAAAAA+Face"
        );
        assert_eq!(
            names.name_program(&document, "AAAAAA+Face", b"one"),
            "AAAAAA+Face",
            "one subset written twice keeps its one name"
        );
        assert_eq!(
            names.name_program(&document, "AAAAAA+Face", b"two"),
            "AAAAAB+Face",
            "a different subset under the same tag moves to the next"
        );
        assert_eq!(
            names.name_program(&document, "AAAAAA+Stated", b"three"),
            "AAAAAB+Stated",
            "a tag the file states is passed over"
        );
        assert_eq!(names.name_program(&document, "Face", b"four"), "Face");
    }

    /// **A subset's program is decoded under the document's own limits when it is retagged**
    /// (review 2307 S15, ADR 3951): a host that opened the file under a tighter
    /// `max_stream_len` has that bound hold on this route as on every other. A program past the
    /// bound does not decode, so it is kept as it is (as [`super::retag_programs`] keeps any
    /// program it cannot read), while the same program under the default bound is restated.
    ///
    /// Calibrated per trap 13: decoding under `Limits::default()` restates the program under
    /// both bounds, and the first assertion fails.
    #[test]
    fn a_retagged_program_is_decoded_under_the_documents_limits() {
        let mut program = b"%!FontType1-1.0: AAAAAA+Face\n/FontName /AAAAAA+Face def\n".to_vec();
        program.resize(2 << 20, b' ');
        let font_file = super::deflated(Dictionary::new(), &program);
        let subset = |file: Object| {
            let mut descriptor = Dictionary::new();
            descriptor.insert(
                Name::new(&b"FontName"[..]),
                Object::Name(Name::new(&b"AAAAAA+Face"[..])),
            );
            descriptor.insert(Name::new(&b"FontFile"[..]), file);
            let mut font = Dictionary::new();
            font.insert(
                Name::new(&b"BaseFont"[..]),
                Object::Name(Name::new(&b"AAAAAA+Face"[..])),
            );
            font.insert(
                Name::new(&b"FontDescriptor"[..]),
                Object::Dictionary(descriptor),
            );
            font
        };
        for (max_stream_len, restated) in [
            (1 << 20, false),
            (pdf_syntax::Limits::default().max_stream_len, true),
        ] {
            let document = pdf_syntax::Document::open_with_limits(
                b"%PDF-1.7\n1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n2 0 obj\n<< \
                  /Type /Pages /Kids [] /Count 0 >>\nendobj\ntrailer\n<< /Root 1 0 R >>\n%%EOF\n"
                    .to_vec(),
                pdf_syntax::Limits {
                    max_stream_len,
                    ..pdf_syntax::Limits::default()
                },
            )
            .expect("the fixture opens");
            let mut names = SubsetNames::default();
            names.name(&mut subset(Object::Null), Some(&document));
            let mut second = subset(font_file.clone());
            names.name(&mut second, Some(&document));
            let written = second
                .get("FontDescriptor")
                .and_then(Object::as_dict)
                .and_then(|descriptor| descriptor.get("FontFile"))
                .expect("the descriptor keeps its program");
            assert_eq!(
                *written != font_file,
                restated,
                "under a max_stream_len of {max_stream_len}, the 2 MiB program is restated: {restated}"
            );
        }
    }

    /// A face's program and the characters a shaped value displays, each with what it means.
    type Face = (
        std::sync::Arc<[u8]>,
        std::collections::BTreeMap<char, String>,
    );

    /// A face on this machine covering `text` once shaped, and the characters it displays.
    fn machine_face(text: &str) -> Option<Face> {
        let paragraphs = pdf_font::shaping::Paragraphs::new(text);
        let glyphs = pdf_font::shaping::displayed_characters(text, paragraphs.as_ref())?;
        let wanted: Vec<char> = glyphs.keys().copied().collect();
        let request = pdf_font::substitute::Request {
            family: pdf_font::substitute::Family::SansSerif,
            bold: false,
            italic: false,
            standard: false,
        };
        Some((
            pdf_font::substitute::installed_covering(request, &wanted)?,
            glyphs,
        ))
    }

    /// Resources naming one font, as a constructed appearance's are.
    fn resources_of(font: Dictionary) -> Dictionary {
        let mut fonts = Dictionary::new();
        fonts.insert(Name::new(b"F0".to_vec()), Object::Dictionary(font));
        let mut resources = Dictionary::new();
        resources.insert(Name::new(b"Font".to_vec()), Object::Dictionary(fonts));
        resources
    }

    /// The face with its `OS/2` `fsType` restated, `None` where it has no such table.
    fn with_fs_type(program: &[u8], fs_type: u16) -> Option<Vec<u8>> {
        let be16 = |at: usize| {
            Some(u16::from_be_bytes([
                *program.get(at)?,
                *program.get(at.checked_add(1)?)?,
            ]))
        };
        let count = usize::from(be16(4)?);
        let entry = (0..count)
            .filter_map(|index| index.checked_mul(16)?.checked_add(12))
            .find(|at| program.get(*at..at.saturating_add(4)) == Some(b"OS/2".as_slice()))?;
        let offset_at = entry.checked_add(8)?;
        let offset = usize::try_from(u32::from_be_bytes(
            program
                .get(offset_at..offset_at.checked_add(4)?)?
                .try_into()
                .ok()?,
        ))
        .ok()?;
        let field = offset.checked_add(8)?;
        let mut out = program.to_vec();
        out.get_mut(field..field.checked_add(2)?)?
            .copy_from_slice(&fs_type.to_be_bytes());
        Some(out)
    }

    /// A machine face is written as §9.9.2's subset where its licence permits, and not at all where
    /// its `OS/2` `fsType` states restricted-licence embedding (ADR 1425).
    ///
    /// The restricted face is this machine's own face with that one field restated, because what is
    /// under test is the reading of the field and not which faces happen to be installed.
    #[test]
    fn a_face_whose_licence_forbids_embedding_stays_owed() {
        let Some((program, glyphs)) = machine_face("\u{633}\u{644}\u{627}\u{645}") else {
            println!(
                "skipped: no face on this machine covers the Arabic value's shaped characters"
            );
            return;
        };
        let (font, _) = machine_font(&program, &glyphs).expect("the face is written around");
        let written = for_a_file(&resources_of(font)).expect("the installed face may be embedded");
        let font = written
            .get("Font")
            .and_then(Object::as_dict)
            .and_then(|fonts| fonts.get("F0"))
            .and_then(Object::as_dict)
            .expect("the font is kept");
        let name = font
            .get("BaseFont")
            .and_then(Object::as_name)
            .expect("a name")
            .as_bytes()
            .to_vec();
        assert_ne!(name, MACHINE_FACE);
        assert_eq!(name.get(6), Some(&b'+'), "§9.9.2's tag");

        let Some(restricted) = with_fs_type(&program, 0x0002) else {
            println!("skipped: this machine's face has no OS/2 table to restate");
            return;
        };
        let (font, _) =
            machine_font(&restricted.into(), &glyphs).expect("the face is written around");
        let refused = for_a_file(&resources_of(font)).expect_err("restricted-licence embedding");
        assert!(refused.contains("licence"), "{refused}");
    }

    /// A `CFF ` face on this machine, by `fc-list`, the first in path order.
    fn machine_cff_face() -> Option<std::sync::Arc<[u8]>> {
        let listed = std::process::Command::new("fc-list")
            .args([":fontformat=CFF", "file"])
            .output()
            .ok()?;
        let mut paths: Vec<String> = String::from_utf8_lossy(&listed.stdout)
            .lines()
            .filter_map(|line| line.split(':').next().map(str::to_owned))
            .collect();
        paths.sort();
        paths
            .into_iter()
            .filter_map(|path| std::fs::read(path).ok())
            .find(|program| pdf_font::embed::has_cff_outlines(program))
            .map(std::sync::Arc::from)
    }

    /// The drawing path describes a `CFF ` machine face as what it is — a `CIDFontType0` under
    /// `/FontFile3` `/OpenType`, no `/CIDToGIDMap` (Table 117) — and it draws every glyph exactly
    /// as the `CIDFontType2` description it replaced did (ADR 1450).
    #[test]
    fn a_cff_machine_face_is_a_cid_font_type_0_in_memory_and_draws_as_before() {
        let Some(program) = machine_cff_face() else {
            println!("skipped: this machine offers no CFF face (ADR 1154)");
            return;
        };
        let glyphs: std::collections::BTreeMap<char, String> = "Aggregate"
            .chars()
            .map(|character| (character, character.to_string()))
            .collect();
        let (font, by_character) = machine_font(&program, &glyphs).expect("the face covers Latin");
        let descendant = |font: &Dictionary| {
            font.get("DescendantFonts")
                .and_then(Object::as_array)
                .and_then(|fonts| fonts.first())
                .and_then(Object::as_dict)
                .cloned()
                .expect("a descendant")
        };
        let now = descendant(&font);
        assert_eq!(
            now.get("Subtype")
                .and_then(Object::as_name)
                .map(Name::as_bytes),
            Some(b"CIDFontType0".as_slice())
        );
        assert!(now.get("CIDToGIDMap").is_none());
        let descriptor = now
            .get("FontDescriptor")
            .and_then(Object::as_dict)
            .expect("a descriptor");
        assert!(descriptor.get("FontFile2").is_none());
        let Some(Object::Stream(file)) = descriptor.get("FontFile3") else {
            panic!("a /FontFile3 stream");
        };
        assert_eq!(
            file.dict
                .get("Subtype")
                .and_then(Object::as_name)
                .map(Name::as_bytes),
            Some(b"OpenType".as_slice())
        );

        // The description this replaced, rebuilt: a `CIDFontType2` over the same program.
        let mut before_descriptor = descriptor.clone();
        before_descriptor.remove("FontFile3");
        let mut plain = (**file).clone();
        plain.dict.remove("Subtype");
        before_descriptor.insert(
            Name::new(b"FontFile2".to_vec()),
            Object::Stream(std::sync::Arc::new(plain)),
        );
        let mut before = now.clone();
        before.insert(
            Name::new(b"Subtype".to_vec()),
            Object::Name(Name::new(b"CIDFontType2".to_vec())),
        );
        before.insert(
            Name::new(b"CIDToGIDMap".to_vec()),
            Object::Name(Name::new(b"Identity".to_vec())),
        );
        before.insert(
            Name::new(b"FontDescriptor".to_vec()),
            Object::Dictionary(before_descriptor),
        );
        let mut before_font = font.clone();
        before_font.insert(
            Name::new(b"DescendantFonts".to_vec()),
            Object::Array(vec![Object::Dictionary(before)].into()),
        );

        let document = pdf_syntax::Document::empty();
        let loaded = pdf_font::LoadedFont::load(&document, &font, "now").expect("loads");
        let loaded_before =
            pdf_font::LoadedFont::load(&document, &before_font, "before").expect("loads");
        for glyph in by_character.values() {
            let code = loaded.decode(&glyph.to_be_bytes());
            let code = *code.first().expect("one code");
            assert_eq!(loaded.glyph_index(code), loaded_before.glyph_index(code));
            let outline = loaded.outline(code).expect("an outline");
            let outline_before = loaded_before.outline(code).expect("an outline");
            assert_eq!(
                outline.commands(),
                outline_before.commands(),
                "glyph {glyph}"
            );
            assert!(!outline.commands().is_empty() || *glyph == 0);
        }
    }
}

#[cfg(test)]
#[path = "variable_text_subset_audit.rs"]
mod subset_collision_audit;

#[cfg(test)]
#[path = "variable_text_subset_names.rs"]
mod subset_names_in_one_file;

#[path = "variable_text_imported.rs"]
mod imported;
