//! A rich text string laid out into §12.7.4.3's appearance stream.
//!
//! The construction is §12.7.4.3's own wherever a rich text string leaves it standing — the
//! marks are clipped to the box, written inside the `/Tx BMC` … `EMC` pair, under the `/DA`'s
//! operators — and XFA 3.3 section 27's wherever the string states something the plain layout
//! cannot: a face, a size, a weight, a posture, a colour, an alignment, a margin, an indent, a
//! line height, a baseline shift, a decoration, a letter spacing or a glyph scale per run, and a
//! list item's tag. Each run is set in a face [`Faces`] chooses, its codes come out of the same
//! encoding a plain value goes through ([`variable_text::Face`]), and its advances are measured by
//! the formula that draws them, which is §9.4.4's: `(w0 × size + Tc + Tw) × Th`.
//!
//! # What is chosen here, and where the plain layout made the same choice
//!
//! The two texts hand a processor the positions — §12.7.4.3's "positioning values it determines
//! to be appropriate", and chapter 27's own description of its examples as informative — so
//! where a baseline sits and how far apart two lines are is chosen, once, and chosen to be what
//! [`variable_text`] already does: a single line centred in its box, several running down from
//! its top, the first baseline one ascent below it, and one line `13/12` of its tallest size
//! below the last ([`variable_text::LINE_HEIGHT`]). So a rich text string whose every run has
//! the `/DA`'s style lands where the plain value would. ADR 1634 section 5 lists the rest:
//! where an underline and a line through sit and how thick they are, which CSS2 section 16.3.1
//! leaves to the reader too, and the two list measurements chapter 27 fixes itself.

use std::fmt::Write as _;
use std::sync::Arc;

use pdf_syntax::write::NonFinite;
use pdf_syntax::{Dictionary, Document, Name, Object};

use super::markup::{ListIndent, Piece, RichText};
use super::style::{
    Align, Character, Kerning, Linear, NORMAL_STRETCH, STRETCHES, Spacing, TextDecoration,
    Underline, VerticalAlign,
};
use crate::variable_text::{
    self, Asked, Caret, DefaultAppearance, Face, Glyph, LaidOut, Order, Owed, Placed, Quadding,
    Resolution, operands,
};
use pdf_font::shaping::{Paragraphs as Levels, Shaped};

/// Chapter 27's single list indent: half an inch, which *List Layout* fixes (page 1218).
const LIST_INDENT: f32 = 36.0;

/// Chapter 27's tag gap: six points between a tag's right edge and the item's content.
const TAG_GAP: f32 = 6.0;

/// Where an underline sits below the baseline, in ems. **A choice**: chapter 27 says an underline
/// is drawn at the baseline in the text's colour (page 1208) and CSS2 section 16.3.1 leaves its
/// position and thickness to the reader; a tenth of an em clears the baseline of a Latin face and
/// stays above its descenders' depth.
pub(crate) const UNDERLINE_BELOW: f32 = 0.1;

/// How thick a decoration line is, in ems: the same choice's other number.
pub(crate) const DECORATION_THICKNESS: f32 = 0.05;

/// How far below the first a double underline's second line sits, in ems.
pub(crate) const SECOND_UNDERLINE_BELOW: f32 = 0.1;

/// Where a line through sits above the baseline, in ems: about half a Latin face's x-height,
/// which is where the line crosses the lower-case letters it strikes.
pub(crate) const LINE_THROUGH_ABOVE: f32 = 0.28;

/// One layout job.
pub(crate) struct Request<'a> {
    /// The string, read.
    pub(crate) rich: &'a RichText,
    /// The region the text is laid out in, in the appearance's own coordinates.
    pub(crate) box_: [f32; 4],
    /// Table 228's `/DA`, whose font, size and colour are the text's where nothing else states one.
    pub(crate) default_appearance: &'a [u8],
    /// Table 224's `/DR`, where the `/DA`'s font and every face a run names are looked for.
    pub(crate) resources: &'a Dictionary,
    /// Table 228's `/Q`, the alignment where the string states none.
    pub(crate) quadding: Quadding,
    /// Whether the text may run over several lines: Table 231 bit 13 for a field, and always for
    /// a free text annotation.
    pub(crate) multiline: bool,
    /// Table 231 bit 25's cells, where the field is a comb of this many.
    pub(crate) comb: Option<u32>,
    /// What a host asked of the layout beside the stream: a caret, a point, a range, the glyphs.
    pub(crate) asked: Asked,
    /// The characters the offsets in [`Self::asked`] index, and the answers' offsets index: the
    /// value a host edits, whose words [`Self::rich`] states (ADR 1635's comparison).
    pub(crate) value: &'a str,
    /// The text's natural language, §14.9.2's, which selects a face's language system for pair
    /// kerning (ADR 1708).
    pub(crate) language: pdf_font::pairs::Language,
    /// The faces asked last, where the caller holds some (ADR 10605).
    pub(crate) reserve: Option<&'a dyn variable_text::ReserveFaces>,
    /// Whether a character no face of the document's draws is set in another
    /// ([`variable_text::LayoutFonts::setting_whole`]).
    pub(crate) sets_whole: bool,
    /// Whether a face standing in for the `/DA`'s owes no report
    /// ([`variable_text::LayoutFonts::without_the_stand_in_report`]).
    pub(crate) stand_in_unreported: bool,
}

/// Lays the string out.
///
/// # Errors
///
/// What [`variable_text::lay_out`] refuses for its `/DA` — no `Tf`, or a font that will not load
/// — and [`Owed::InventedFontFellShort`] where a character no face of the string's draws would
/// have been left out of a face this program chose: the caller then lays the characters out in
/// the one-style layout, which reaches a machine face for them (ADR 1414).
pub(crate) fn lay_out(document: &Document, request: &Request) -> Result<LaidOut, Owed> {
    let appearance = DefaultAppearance::parse(request.default_appearance);
    let Some(base_name) = appearance.font.clone() else {
        return Err(Owed::NoFont);
    };
    let characters = request.rich.text();
    let reserve = request
        .reserve
        .map(|reserve| (reserve, characters.as_str()));
    let mut faces = Faces::new(document, request.resources, &base_name, reserve)?;
    let styles = Styles::collect(request.rich);
    let levels = Levels::new(&characters);
    let shaping = Shaping::of(&characters, levels.as_ref(), request.language);
    faces.sets_whole = request.sets_whole;
    let (paragraphs, completed) =
        encode_reaching(request, &styles, &mut faces, (&shaping, &characters));
    if faces.chosen_fell_short() {
        return Err(Owed::InventedFontFellShort {
            name: base_name,
            characters: paragraphs.missing,
        });
    }
    let measure = Measure {
        faces: &faces,
        styles: &styles,
        appearance: &appearance,
    };
    let area = Room::of(request.box_, request.rich);
    let root = match appearance.size_read(document) {
        Some(size) if size > 0.0 => size,
        // §12.7.4.3: "A zero value for size means that the font shall be auto-sized". The rule is
        // the plain layout's — the largest size at which the text fits — with every size the
        // string states relative to it following it, and every absolute one standing.
        _ => auto_size(&measure, &paragraphs.list, area, request),
    };
    let plan = plan(
        &measure,
        &paragraphs.list,
        root,
        area,
        request,
        levels.as_ref(),
    );

    let mut stream = String::new();
    let (width, height) = (
        (request.box_[2] - request.box_[0]).max(0.0),
        (request.box_[3] - request.box_[1]).max(0.0),
    );
    stream.push_str("/Tx BMC\nq\n");
    let _ = writeln!(
        stream,
        "{} re W n",
        operands(&[request.box_[0], request.box_[1], width, height])?
    );
    stream.push_str("BT\n");
    stream.push_str(&appearance.operators);
    let mut state = State::default();
    let mut decorations = String::new();
    for line in &plan.lines {
        write_line(
            &mut stream,
            &mut decorations,
            &mut state,
            &measure,
            line,
            root,
        )?;
    }
    stream.push_str("ET\n");
    stream.push_str(&decorations);
    stream.push_str("Q\nEMC\n");

    // In the plain layout's order: a stood-in name, then a program a substitute stood in for
    // (ADR 3121), then what the faces could not show, which either may explain.
    let owed = if faces.base_resolution == Resolution::StoodIn && !request.stand_in_unreported {
        Some(Owed::FontNotInResources(base_name))
    } else if let Some(characters) = completed.filter(|_| !request.stand_in_unreported) {
        Some(Owed::SetInAnotherFont {
            name: base_name,
            characters,
        })
    } else if let Some(detail) = faces.substituted() {
        Some(Owed::FontSubstituted(detail))
    } else {
        owed_by(paragraphs, request, &faces)
    };
    let answers = if request.asked == Asked::default() {
        Answers::default()
    } else {
        answer(&plan, request, &Alignment::of(&characters, request.value))
    };
    Ok(LaidOut {
        content: stream,
        owed,
        overflows: plan.overflows(request),
        caret: answers.caret,
        offset: answers.offset,
        selection: answers.selection,
        glyphs: answers.glyphs,
        advance: plan.advance,
        fonts: faces.invented(),
    })
}

/// What the layout could not show, most telling first: what was cut, what no face draws, what is
/// drawn in a form other than the one displayed, and what the string states that is not carried
/// out.
fn owed_by(paragraphs: Paragraphs, request: &Request, faces: &Faces) -> Option<Owed> {
    if paragraphs.truncated {
        return Some(Owed::Truncated(variable_text::MAX_CODES));
    }
    if !paragraphs.missing.is_empty() {
        return Some(Owed::CharactersNotInFont(paragraphs.missing));
    }
    if !paragraphs.unformed.is_empty() {
        return Some(Owed::FormsNotInFont(paragraphs.unformed));
    }
    // The layout answers `kerning-mode:pair` itself, run by run: what it could not kern is in
    // `unkerned`, with the reason.
    let mut unapplied = request.rich.unapplied.clone();
    unapplied.0.remove(super::style::PAIR_KERNING);
    for phrase in paragraphs.unkerned {
        unapplied.note(phrase);
    }
    for width in &faces.unmet_widths {
        unapplied.note(format!(
            "font-stretch:{width}, set in the nearest width its family's faces hold"
        ));
    }
    (!unapplied.is_empty()).then(|| Owed::RichTextUnapplied(unapplied.phrase()))
}

/// Every distinct character style the string uses, so a glyph names its style by index.
struct Styles(Vec<Character>);

impl Styles {
    fn collect(rich: &RichText) -> Self {
        let mut styles: Vec<Character> = Vec::new();
        let mut add = |style: &Character| {
            if !styles.contains(style) {
                styles.push(style.clone());
            }
        };
        for paragraph in &rich.paragraphs {
            add(&paragraph.strut);
            if let Some(tag) = &paragraph.tag {
                add(&tag.style);
            }
            for piece in &paragraph.pieces {
                if let Piece::Text(_, style) = piece {
                    add(style);
                }
            }
        }
        Self(styles)
    }

    fn index(&self, style: &Character) -> usize {
        self.0
            // not a repair: a style's position in this program's own list of known styles, which
            //   holds it, not a value the file states.
            .iter()
            .position(|known| known == style)
            .unwrap_or_default()
    }

    fn get(&self, index: usize) -> Option<&Character> {
        self.0.get(index)
    }
}

/// One face a run is set in, and the resource name the stream calls it by.
struct Held {
    name: Name,
    face: Face,
    /// Whether this program made the dictionary up, so that it has to reach the appearance's
    /// resources and may not fall short.
    invented: bool,
    /// Whether any glyph was set in it.
    used: std::cell::Cell<bool>,
    /// Whether a character of a run whose path holds it was drawn by no face of the path.
    fell_short: std::cell::Cell<bool>,
    /// The face's own pair kerning, read the first time a run set in it asks (ADR 1682).
    pairs: std::cell::OnceCell<Result<pdf_font::pairs::Pairs, pdf_font::pairs::NoPairs>>,
}

impl Held {
    /// The pairs the face's program states, read once.
    fn pairs(&self) -> Result<&pdf_font::pairs::Pairs, pdf_font::pairs::NoPairs> {
        self.pairs
            .get_or_init(|| self.face.font.pairs())
            .as_ref()
            .map_err(Clone::clone)
    }
}

/// What a search path is resolved from: the family list, bold, italic, and the width.
type StyleKey = (Arc<[String]>, bool, bool, u8);

/// The faces of one layout, and which of them a style's family list reaches.
///
/// # How a face is chosen
///
/// Chapter 27's `font-family` is a search path: a character is taken from the first face in the
/// list holding a glyph for it (page 1201). Each family in the list is resolved to a face, in this
/// order, with the run's weight and posture, and ADR 1634 section 2 is the argument:
///
/// 1. **The `/DA`'s own face**, where the family, the weight and the posture are its own — so a
///    string that restates the field's default style is drawn exactly as the plain value is.
/// 2. **A face Table 224's `/DR` holds**, matched by Table 120's `/FontFamily`, `/FontWeight`
///    and `/Flags` where the descriptor states them, and by `/BaseFont` otherwise — the document's
///    own faces before anything else, because they are what its producer had.
/// 3. **One of §9.6.2.2's fourteen**, for the three families they come in and the two faces
///    that have no family; this binary carries them, so those runs draw the same everywhere.
/// 4. **A stand-in named after the family and style**, `Family,Bold` in §9.6.3's spelling, which
///    `pdf_font`'s substitution places as it places any font a page names and does not embed.
///
/// The `/DA`'s own face is the last resort of every path, so a character no named face draws is
/// still drawn where the field's default face can.
struct Faces<'a> {
    document: &'a Document,
    resources: &'a Dictionary,
    held: Vec<Held>,
    /// The `/DA`'s face's family, weight, posture and width.
    base: (String, bool, bool, u8),
    base_resolution: Resolution,
    /// Each style's search path, by the key it is resolved from.
    paths: Vec<(StyleKey, Vec<usize>)>,
    /// The widths a run asked for and no face of its family was found in, by chapter 27's name.
    unmet_widths: std::collections::BTreeSet<&'static str>,
    /// The faces from this machine for characters no chosen face draws, once asked for.
    machine: Option<Vec<usize>>,
    /// The faces asked last, and the string's characters, which decide whether one is needed.
    reserve: Option<(&'a dyn variable_text::ReserveFaces, &'a str)>,
    /// Whether the document's own faces are searched past too ([`Request::sets_whole`]).
    sets_whole: bool,
}

impl<'a> Faces<'a> {
    fn new(
        document: &'a Document,
        resources: &'a Dictionary,
        base_name: &Name,
        reserve: Option<(&'a dyn variable_text::ReserveFaces, &'a str)>,
    ) -> Result<Self, Owed> {
        let (dict, resolution) = variable_text::resolve_font(document, resources, base_name);
        let base = family_of(document, &dict);
        // A face this program chose is given its codes where it falls short ([`Self::ask_machine`]).
        let stands_in = reserve.filter(|_| resolution == Resolution::Named);
        let face = Face::load_reaching(document, dict, base_name, stands_in)?;
        Ok(Self {
            document,
            resources,
            held: vec![Held {
                name: base_name.clone(),
                face,
                invented: resolution != Resolution::Named,
                used: std::cell::Cell::new(false),
                fell_short: std::cell::Cell::new(false),
                pairs: std::cell::OnceCell::new(),
            }],
            base,
            base_resolution: resolution,
            paths: Vec::new(),
            unmet_widths: std::collections::BTreeSet::new(),
            machine: None,
            reserve,
            sets_whole: false,
        })
    }

    /// Holds the faces from this machine covering `missing`, in the family of the first face this
    /// program chose that fell short, and makes them the last faces of every path holding a face
    /// it chose; `false` where the machine has none.
    fn ask_machine(&mut self, text: &str, missing: &str) -> bool {
        if self.machine.is_some() {
            return false;
        }
        let Some((stood_in, is_the_documents)) = self
            .held
            .iter()
            .find(|held| self.is_searched_past(held) && held.fell_short.get())
            .map(|held| (held.face.dict.clone(), !held.invented))
        else {
            return false;
        };
        let mut held = Vec::new();
        // Past a face of the document's own, the compiled-in ones have not been asked either.
        if is_the_documents
            && let Some(dict) = variable_text::standard_font(self.document, &stood_in, missing)
        {
            self.hold_if_it_draws(&mut held, dict, missing);
        }
        let rest = self.drawn_by_none(&held, missing);
        if !rest.is_empty() {
            for dict in variable_text::machine_faces_for(self.document, &stood_in, text, &rest) {
                self.hold_if_it_draws(&mut held, dict, "");
            }
        }
        if let Some((reserve, _)) = self.reserve {
            let rest = self.drawn_by_none(&held, missing);
            let name = self.fresh_name();
            let label = name.escaped();
            if !rest.is_empty()
                && let Some((dict, font)) =
                    variable_text::reserve_font(self.document, &stood_in, &label, (reserve, &rest))
                && let Ok(face) = Face::around(self.document, dict, &name, (font, None))
            {
                held.push(self.hold(name, face, true));
            }
        }
        if held.is_empty() {
            return false;
        }
        self.machine = Some(held);
        self.paths.clear();
        true
    }

    /// Holds the font `dict` describes among `held`, where it loads and, if `wanted` is not empty, draws
    /// one of those characters.
    fn hold_if_it_draws(&mut self, held: &mut Vec<usize>, dict: Dictionary, wanted: &str) {
        let name = self.fresh_name();
        if let Ok(face) = Face::load(self.document, dict, &name)
            && (wanted.is_empty() || wanted.chars().any(|one| face.code(one).is_some()))
        {
            held.push(self.hold(name, face, true));
        }
    }

    /// The characters of `missing` that none of the faces `held` draws.
    fn drawn_by_none(&self, held: &[usize], missing: &str) -> String {
        missing
            .chars()
            .filter(|character| {
                !held
                    .iter()
                    .filter_map(|index| self.held.get(*index))
                    .any(|held| held.face.code(*character).is_some())
            })
            .collect()
    }

    /// The faces a style's characters are looked for in, nearest first, the `/DA`'s last.
    fn path(&mut self, style: &Character) -> Vec<usize> {
        let key = (
            style.families.clone(),
            style.bold(),
            style.italic,
            style.stretch,
        );
        if let Some((_, path)) = self.paths.iter().find(|(known, _)| *known == key) {
            return path.clone();
        }
        let families = if style.families.is_empty() {
            [self.base.0.clone()].into()
        } else {
            style.families.clone()
        };
        let mut path = Vec::new();
        for family in families.iter() {
            if let Some(index) = self.resolve(family, style.bold(), style.italic, style.stretch)
                && !path.contains(&index)
            {
                path.push(index);
            }
        }
        if !path.contains(&0) {
            path.push(0);
        }
        if let Some(machine) = &self.machine
            && path
                .iter()
                .filter_map(|face| self.held.get(*face))
                .any(|held| self.is_searched_past(held))
        {
            path.extend(machine.iter().copied());
        }
        self.paths.push((key, path.clone()));
        path
    }

    fn resolve(&mut self, family: &str, bold: bool, italic: bool, stretch: u8) -> Option<usize> {
        let wanted = normalised(family);
        if wanted == normalised(&self.base.0)
            && bold == self.base.1
            && italic == self.base.2
            && stretch == self.base.3
        {
            return Some(0);
        }
        // Table 224's `/DR`, the document's own faces: the family's, in each width they state.
        let mut widths: Vec<(u8, Name, Dictionary)> = Vec::new();
        let fonts = self.document.get_key(self.resources, "Font");
        if let Some(fonts) = fonts.as_dict() {
            for (name, entry) in fonts.iter() {
                let Some(dict) = self.document.resolve(entry).as_dict().cloned() else {
                    continue;
                };
                let (stated, stated_bold, stated_italic, stated_stretch) =
                    family_of(self.document, &dict);
                if normalised(&stated) == wanted && stated_bold == bold && stated_italic == italic {
                    widths.push((stated_stretch, name.clone(), dict));
                }
            }
        }
        // A width the family's `/DR` faces do not state is set in the nearest one they do, and
        // said: CSS2 section 15.5 states no matching criterion for `font-stretch` and leaves the
        // best match it can find to the processor, and XFA 3.3's *Displaying and
        // Printing Rich Text* (page 222) makes the rendering heuristics application-dependent.
        // The order is the choice, ADR 1660's: narrower widths first for a condensed or normal
        // request, wider first for an expanded one, the nearest of each first.
        let exact = widths.iter().position(|(width, _, _)| *width == stretch);
        let chosen = exact.or_else(|| {
            (stretch != NORMAL_STRETCH)
                .then(|| nearest_width(stretch, widths.iter().map(|(width, _, _)| *width)))
                .flatten()
        });
        if exact.is_none()
            && stretch != NORMAL_STRETCH
            && let Some(name) = STRETCHES.get(usize::from(stretch))
        {
            self.unmet_widths.insert(name);
        }
        if let Some((_, name, dict)) = chosen.and_then(|at| widths.into_iter().nth(at)) {
            if let Some(index) = self.held.iter().position(|held| held.name == name) {
                return Some(index);
            }
            // not a repair: a `/DR` face that will not load even as its substitute declines the
            //   width (None), and `path` ends in the `/DA`'s face, which it always holds; the
            //   rendering heuristics page 222 leaves to the application choose among faces.
            let face = Face::load_reaching(self.document, dict, &name, self.reserve).ok()?;
            return Some(self.hold(name, face, false));
        }
        // §9.6.2.2's fourteen come in one width, and §9.6.3's spelling of a stand-in states none:
        // a family no face of `/DR` holds is drawn in its normal width.
        if stretch != NORMAL_STRETCH {
            return self.resolve(family, bold, italic, NORMAL_STRETCH);
        }
        let base_font = standard_face(&wanted, bold, italic)
            .map_or_else(|| stand_in_name(family, bold, italic), str::to_owned);
        if let Some(index) = self
            .held
            .iter()
            .position(|held| held.invented && base_font_of(&held.face.dict) == base_font)
        {
            return Some(index);
        }
        let name = self.fresh_name();
        let dict = variable_text::substituted_font(&Name::new(base_font.as_bytes()));
        // not a repair: the dictionary is this program's own stand-in, not the file's; a refusal
        //   declines the stand-in (None) and `path` ends in the `/DA`'s face, which it always holds.
        let face = Face::load(self.document, dict, &name).ok()?;
        Some(self.hold(name, face, true))
    }

    fn hold(&mut self, name: Name, face: Face, invented: bool) -> usize {
        self.held.push(Held {
            name,
            face,
            invented,
            used: std::cell::Cell::new(false),
            fell_short: std::cell::Cell::new(false),
            pairs: std::cell::OnceCell::new(),
        });
        self.held.len().saturating_sub(1)
    }

    /// A resource name no `/DR` font and no face already held uses.
    fn fresh_name(&self) -> Name {
        let fonts = self.document.get_key(self.resources, "Font");
        let taken = |name: &Name| {
            fonts
                .as_dict()
                .is_some_and(|fonts| fonts.get_by_name(name).is_some())
                || self.held.iter().any(|held| held.name == *name)
        };
        let mut number = self.held.len();
        loop {
            let name = Name::new(format!("RichText{number}").into_bytes());
            if !taken(&name) {
                return name;
            }
            number = number.saturating_add(1);
        }
    }

    fn get(&self, index: usize) -> Option<&Held> {
        self.held.get(index)
    }

    /// Whether a face this program chose is on the path of a character no face of it draws: a
    /// face this program chose may not fall short (ADR 1414), where a `/DR` face's shortfall is
    /// the document's and is reported as one.
    fn chosen_fell_short(&self) -> bool {
        self.held
            .iter()
            .any(|held| held.invented && held.fell_short.get())
    }

    /// Whether a character of a run set in the document's own faces alone was drawn by none of them,
    /// where a further face is asked for it ([`Request::sets_whole`]).
    fn documents_fell_short(&self) -> bool {
        self.held
            .iter()
            .any(|held| !held.invented && held.fell_short.get())
    }

    /// Whether a character `held` does not draw is looked for in the machine's faces and the
    /// caller's. A `/DR` face is the document's choice and is not searched past (ADR 1414), but
    /// for a writer that may not hold part of the string (ADR 11156).
    fn is_searched_past(&self, held: &Held) -> bool {
        held.invented || self.sets_whole
    }

    /// Clears [`Self::chosen_fell_short`]'s record, before the string is encoded again.
    fn forget_shortfalls(&self) {
        for held in &self.held {
            held.fell_short.set(false);
        }
    }

    /// The refusal of the first program a glyph was set in the substitute of: a face whose
    /// program would not read is drawn from the substitute its dictionary describes
    /// ([`Face::load`]), and a string none of whose glyphs it holds owes no report of it.
    fn substituted(&self) -> Option<String> {
        self.held
            .iter()
            .filter(|held| held.used.get())
            .find_map(|held| held.face.unreadable.clone())
    }

    /// The invented faces any glyph was set in, for the appearance's resources.
    fn invented(&self) -> Vec<(Name, Dictionary)> {
        self.held
            .iter()
            .filter(|held| held.invented && held.used.get())
            .map(|held| (held.name.clone(), held.face.dict.clone()))
            .collect()
    }
}

/// Which of `stated` widths stands in for `wanted`, as a place in the list: for a condensed or
/// normal request the narrower widths, nearest first, then the wider ones; for an expanded one
/// the wider first, then the narrower (ADR 1660).
fn nearest_width(wanted: u8, stated: impl Iterator<Item = u8>) -> Option<usize> {
    let expanded = wanted > NORMAL_STRETCH;
    stated
        .enumerate()
        .filter(|(_, width)| *width != wanted)
        .min_by_key(|(_, width)| {
            let on_the_preferred_side = if expanded {
                *width > wanted
            } else {
                *width < wanted
            };
            (!on_the_preferred_side, width.abs_diff(wanted))
        })
        .map(|(at, _)| at)
}

/// A family name as two spellings of it compare: folded, with white space, hyphens and the
/// `MT`, `PS` and `PSMT` a PostScript name carries after its family removed.
fn normalised(family: &str) -> String {
    let folded: String = family
        .chars()
        .filter(|character| !character.is_whitespace() && *character != '-')
        .flat_map(char::to_lowercase)
        .collect();
    for suffix in ["psmt", "mt", "ps"] {
        if let Some(stem) = folded.strip_suffix(suffix)
            && !stem.is_empty()
        {
            return stem.to_owned();
        }
    }
    folded
}

/// A font dictionary's family, whether it is bold and italic, and its width.
///
/// Table 120's `/FontFamily`, `/FontStretch` and `/FontWeight` (PDF 1.5, the version rich text
/// arrived in) and `/Flags` bit 7, Italic, where the descriptor states them; the `/BaseFont` read
/// the way §9.6.2.2's fourteen and §9.6.3's `,Bold`-suffixed names spell a style otherwise, with a
/// subset tag (§9.9.2's six letters and a plus) taken off first. A descriptor stating no
/// `/FontStretch` is taken as `Normal`, the width the fourteen and an unstyled run are set in.
fn family_of(document: &Document, dict: &Dictionary) -> (String, bool, bool, u8) {
    let base = base_font_of(dict);
    let base = match base.split_once('+') {
        Some((tag, rest)) if tag.len() == 6 && tag.chars().all(|c| c.is_ascii_uppercase()) => {
            rest.to_owned()
        }
        _ => base,
    };
    let (family, style) = base
        .split_once([',', '-'])
        .map_or((base.as_str(), ""), |(family, style)| (family, style));
    let lower = style.to_ascii_lowercase();
    let mut bold = lower.contains("bold");
    let mut italic = lower.contains("italic") || lower.contains("oblique");
    let mut family = match family {
        // `Times-Roman`'s family is Times: the fourteen's one name whose regular face is named.
        "Times" => "Times".to_owned(),
        other => other.to_owned(),
    };
    let mut stretch = NORMAL_STRETCH;
    let descriptor = variable_text::descriptor_of(document, dict);
    if let Some(descriptor) = descriptor.as_dict() {
        if let Some(stated) = document.get_key(descriptor, "FontFamily").as_string() {
            family = pdf_syntax::text_string(stated);
        }
        if let Some(weight) = document.get_key(descriptor, "FontWeight").as_number() {
            bold = weight > 500.0;
        }
        // Table 120: "It shall be one of these names (ordered from narrowest to widest):
        // UltraCondensed, ExtraCondensed, Condensed, SemiCondensed, Normal, SemiExpanded,
        // Expanded, ExtraExpanded or UltraExpanded".
        if let Some(name) = document.get_key(descriptor, "FontStretch").as_name() {
            let stated = String::from_utf8_lossy(name.as_bytes()).to_ascii_lowercase();
            if let Some(at) = STRETCHES
                .iter()
                .position(|width| width.replace('-', "") == stated)
            {
                // not a repair: an index into the table of nine widths, which always fits a byte,
                //   not a value the file states.
                stretch = u8::try_from(at).unwrap_or(NORMAL_STRETCH);
            }
        }
        // Table 121's bit 7, Italic; bit 19, ForceBold, says the face is drawn bold. A word that
        // is not §9.8.2's unsigned 32-bit integer states no flags, as it does for `pdf_font`.
        let flags = pdf_font::descriptor_flags(document, descriptor);
        italic = italic || flags & (1 << 6) != 0;
        bold = bold || flags & (1 << 18) != 0;
    }
    (family, bold, italic, stretch)
}

/// A font dictionary's `/BaseFont`, as text.
fn base_font_of(dict: &Dictionary) -> String {
    dict.get("BaseFont")
        .and_then(Object::as_name)
        .map_or_default(|name| String::from_utf8_lossy(name.as_bytes()).into_owned())
}

/// One of §9.6.2.2's fourteen, for a family and style, where the family is one of theirs.
fn standard_face(family: &str, bold: bool, italic: bool) -> Option<&'static str> {
    let faces: [&'static str; 4] = match family {
        "helvetica" => [
            "Helvetica",
            "Helvetica-Bold",
            "Helvetica-Oblique",
            "Helvetica-BoldOblique",
        ],
        "times" | "timesroman" => [
            "Times-Roman",
            "Times-Bold",
            "Times-Italic",
            "Times-BoldItalic",
        ],
        "courier" => [
            "Courier",
            "Courier-Bold",
            "Courier-Oblique",
            "Courier-BoldOblique",
        ],
        "symbol" => ["Symbol"; 4],
        "zapfdingbats" => ["ZapfDingbats"; 4],
        _ => return None,
    };
    let index = usize::from(bold) | (usize::from(italic) << 1);
    faces.get(index).copied()
}

/// §9.6.3's spelling of a face by family and style: the family with its spaces removed, and
/// `,Bold`, `,Italic` or `,BoldItalic` after it.
fn stand_in_name(family: &str, bold: bool, italic: bool) -> String {
    let stem: String = family.chars().filter(|c| !c.is_whitespace()).collect();
    match (bold, italic) {
        (false, false) => stem,
        (true, false) => format!("{stem},Bold"),
        (false, true) => format!("{stem},Italic"),
        (true, true) => format!("{stem},BoldItalic"),
    }
}

/// One glyph: its face, its code, the style it is set in, and where in the string's characters
/// it came from.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Atom {
    face: usize,
    code: pdf_font::Code,
    space: bool,
    style: usize,
    /// The byte of [`RichText::text`] its character starts at; `None` for a list tag's, which
    /// chapter 27 generates rather than states.
    byte: Option<usize>,
    /// How many tab stops this advances by: an `xfa-tab-count`, which draws nothing and is as
    /// wide as the way to its stop (*Tab Stops*, page 1206). Zero for a glyph.
    tab: u16,
    /// Whether the character is the radix a decimal tab stop aligns: the full stop, a choice the
    /// chapter leaves to the implementation (page 1207).
    radix: bool,
    /// The pair kerning added to the glyph's advance, in ems: the room between it and the glyph
    /// after it in logical order (ADR 1682). Zero where nothing kerns it.
    kern: f32,
    /// How far right of where it stands the pair kerning draws the glyph, in ems, the glyphs
    /// after it unmoved: OpenType's `XPlacement`.
    shift: f32,
    /// Whether the glyph reads right to left, so that the room [`Self::kern`] adds — between it
    /// and the glyph after it in logical order — stands on its left as it is displayed.
    kern_left: bool,
}

impl Atom {
    /// An advance of `count` tab stops, standing at `byte` of the string's characters, its leader
    /// set in `face` and `style`.
    fn tab(count: u16, (face, style): (usize, usize), byte: usize) -> Self {
        Self {
            face,
            code: pdf_font::Code::single_byte(0),
            space: false,
            style,
            byte: Some(byte),
            tab: count,
            radix: false,
            kern: 0.0,
            shift: 0.0,
            kern_left: false,
        }
    }
}

impl Atom {
    fn placed(self) -> Placed {
        if self.space {
            Placed::Space(self.code)
        } else {
            Placed::Shown(self.code)
        }
    }
}

/// One thing a paragraph holds, in order.
#[derive(Debug, Clone, Copy)]
enum Item {
    Glyph(Atom),
    /// XHTML's `br`, at the byte of [`RichText::text`] it stands at; `consumes` where that text
    /// spells it as a carriage return, which a paragraph's closing break it does not.
    Break {
        at: usize,
        consumes: bool,
    },
}

/// A paragraph as glyphs.
struct Encoded {
    items: Vec<Item>,
    /// The bytes of [`RichText::text`] the paragraph's characters occupy.
    span: (usize, usize),
    block: super::style::Block,
    strut: usize,
    tag: Option<Vec<Atom>>,
    list: ListIndent,
}

/// Every paragraph as glyphs, and what could not be encoded.
struct Paragraphs {
    list: Vec<Encoded>,
    missing: String,
    /// The letters drawn as stored where their joined form or mirror image has no code.
    unformed: String,
    truncated: bool,
    /// What `kerning-mode:pair` asked of a face and the face could not give, by phrase.
    unkerned: std::collections::BTreeSet<String>,
}

/// The string's characters, shaped once across every run.
///
/// Cursive joining is a property of the character sequence and not of its styling, so a word
/// set half in one colour joins across the boundary; and UAX #9's levels are the whole string's,
/// because a run's direction depends on its neighbours (ADR 1649).
struct Shaping<'a> {
    characters: Vec<(usize, char)>,
    shaped: Vec<Shaped>,
    levels: Option<&'a Levels<'a>>,
    /// Each character's script, resolved across the whole string the first time a run asks for
    /// pair kerning, since a neutral character takes its script from its neighbours (ADR 1696).
    scripts: std::cell::OnceCell<Vec<pdf_font::pairs::Script>>,
    /// The string's natural language, which selects each script table's language system
    /// (ADR 1708).
    language: pdf_font::pairs::Language,
}

impl<'a> Shaping<'a> {
    fn of(text: &str, levels: Option<&'a Levels<'a>>, language: pdf_font::pairs::Language) -> Self {
        let characters: Vec<(usize, char)> = text.char_indices().collect();
        let letters: Vec<char> = characters.iter().map(|(_, character)| *character).collect();
        Self {
            shaped: pdf_font::shaping::shape(&letters),
            characters,
            levels,
            scripts: std::cell::OnceCell::new(),
            language,
        }
    }

    /// The script of the character starting at `byte` of the string; no script where no
    /// character starts there.
    fn script(&self, byte: Option<usize>) -> pdf_font::pairs::Script {
        let scripts = self.scripts.get_or_init(|| {
            let letters: Vec<char> = self.characters.iter().map(|(_, c)| *c).collect();
            pdf_font::pairs::scripts(&letters)
        });
        byte.and_then(|byte| {
            // not a repair: a position found in this program's own table of characters, not a
            //   value the file states.
            self.characters
                .binary_search_by_key(&byte, |(at, _)| *at)
                .ok()
        })
        // not a repair: a script looked up for a character of this program's own table; a byte
        //   outside it has no script, which is no statement of the file's.
        .and_then(|index| scripts.get(index).copied())
        .unwrap_or_default()
    }
}

/// [`encode`], and once more with further faces where the first ones draw too little; with it, the
/// characters the document's own faces lacked, where the further ones were asked for those.
///
/// **A character no face this program chose draws, asked of the machine** (ADR 1414's rule, per
/// character): a face from this machine covering what was missing ends the path of every style set in
/// a chosen face, and the string is encoded again, so each run keeps its style and only the characters
/// its faces lack are set in the machine's (ADR 1660).
fn encode_reaching(
    request: &Request,
    styles: &Styles,
    faces: &mut Faces,
    (shaping, characters): (&Shaping, &str),
) -> (Paragraphs, Option<String>) {
    let mut paragraphs = encode(request, styles, faces, shaping);
    let has_the_document_fallen_short = faces.documents_fell_short();
    if !(faces.chosen_fell_short() || has_the_document_fallen_short)
        || !faces.ask_machine(characters, &paragraphs.missing)
    {
        return (paragraphs, None);
    }
    faces.forget_shortfalls();
    let lacking = std::mem::take(&mut paragraphs.missing);
    (
        encode(request, styles, faces, shaping),
        has_the_document_fallen_short.then_some(lacking),
    )
}

/// Turns each run into codes of the first face in its path that draws each character.
///
/// Walks the paragraphs in step with [`RichText::text`], so each glyph knows the byte of that
/// text its character came from — what a host's caret, point and range are answered in.
fn encode(request: &Request, styles: &Styles, faces: &mut Faces, shaping: &Shaping) -> Paragraphs {
    let mut out = Paragraphs {
        list: Vec::new(),
        missing: String::new(),
        unformed: String::new(),
        truncated: false,
        unkerned: std::collections::BTreeSet::new(),
    };
    let mut total = 0_usize;
    let mut cursor = 0_usize;
    let mut next = 0_usize;
    for (index, paragraph) in request.rich.paragraphs.iter().enumerate() {
        if index > 0 {
            cursor = cursor.saturating_add(1);
        }
        let begins = cursor;
        let mut items = Vec::new();
        let last = paragraph.pieces.len().saturating_sub(1);
        for (at, piece) in paragraph.pieces.iter().enumerate() {
            match piece {
                Piece::Tab(count) => {
                    // The face a leader's characters are looked for in first: the nearest of
                    // the paragraph style's path.
                    // not a repair: the first face of a style's path, an index into this program's
                    //   own list, not a value the file states.
                    let face = faces.path(&paragraph.strut).first().copied().unwrap_or(0);
                    items.push(Item::Glyph(Atom::tab(
                        *count,
                        (face, styles.index(&paragraph.strut)),
                        cursor,
                    )));
                }
                // A PDF field's rich text has no XFA form to resolve an embedded object in; the
                // reader notes it as unapplied, and the span's own content follows (ADR 1660).
                Piece::Embed(_) => {}
                Piece::Break => {
                    let consumes = at < last;
                    items.push(Item::Break {
                        at: cursor,
                        consumes,
                    });
                    cursor = cursor.saturating_add(usize::from(consumes));
                }
                Piece::Text(text, style) => {
                    let span = cursor..cursor.saturating_add(text.len());
                    cursor = span.end;
                    let index = styles.index(style);
                    while shaping
                        .shaped
                        .get(next)
                        .and_then(|item| shaping.characters.get(item.source))
                        .is_some_and(|(byte, _)| *byte < span.start)
                    {
                        next = next.saturating_add(1);
                    }
                    let from = next;
                    while shaping
                        .shaped
                        .get(next)
                        .and_then(|item| shaping.characters.get(item.source))
                        .is_some_and(|(byte, _)| *byte < span.end)
                    {
                        next = next.saturating_add(1);
                    }
                    let mut atoms = encode_items(
                        // not a repair: a range of this program's own shaped glyphs, not a value
                        //   the file states.
                        shaping.shaped.get(from..next).unwrap_or_default(),
                        &shaping.characters,
                        shaping.levels,
                        (style, index),
                        faces,
                        (&mut out.missing, &mut out.unformed),
                        true,
                    );
                    // Table 231 bit 25 divides a comb into "equally spaced positions", which
                    // leaves no room between two glyphs for a pair to adjust.
                    if style.kerning == Kerning::Pair && request.comb.is_none() {
                        kern(&mut atoms, faces, shaping, &mut out.unkerned);
                    }
                    if let Some(first_cut) = cut_at_the_bound(&mut atoms, &mut total) {
                        out.truncated = true;
                        // not a repair: where this program stops laying out, not a value the file
                        //   states.
                        cursor = first_cut.byte.unwrap_or(cursor);
                    }
                    items.extend(atoms.into_iter().map(Item::Glyph));
                    if out.truncated {
                        break;
                    }
                }
            }
        }
        let right_to_left = shaping
            .levels
            .is_some_and(|levels| levels.paragraph_level(begins) % 2 == 1);
        let tag = paragraph.tag.as_ref().map(|tag| {
            let language = shaping.language;
            encode_tag(tag, (right_to_left, language), styles, faces, &mut out)
        });
        out.list.push(Encoded {
            items,
            span: (begins, cursor),
            block: paragraph.block.clone(),
            strut: styles.index(&paragraph.strut),
            tag,
            list: paragraph.list,
        });
        if out.truncated {
            break;
        }
    }
    out
}

/// A list item's tag as glyphs, in its own display order.
///
/// A tag is generated text: a Hebrew numeral reads right to left within a tag whose full stop
/// follows it in the direction its paragraph reads — UAX #9 over the tag with the paragraph's
/// direction, rules L2 and L4. Its bytes index the tag rather than the string a host edits, so
/// none is carried. Its language is its paragraph's, which is the string's.
fn encode_tag(
    tag: &super::markup::Tag,
    (right_to_left, language): (bool, pdf_font::pairs::Language),
    styles: &Styles,
    faces: &mut Faces,
    out: &mut Paragraphs,
) -> Vec<Atom> {
    let tag_levels = Levels::with_direction(&tag.text, Some(right_to_left));
    let tag_shaping = Shaping::of(&tag.text, tag_levels.as_ref(), language);
    let mut atoms = encode_items(
        &tag_shaping.shaped,
        &tag_shaping.characters,
        tag_levels.as_ref(),
        (&tag.style, styles.index(&tag.style)),
        faces,
        (&mut out.missing, &mut out.unformed),
        true,
    );
    if tag.style.kerning == Kerning::Pair {
        kern(&mut atoms, faces, &tag_shaping, &mut out.unkerned);
    }
    let levels: Vec<u8> = atoms
        .iter()
        .map(|atom| {
            tag_levels
                .as_ref()
                .zip(atom.byte)
                .map_or(0, |(levels, byte)| levels.level(byte))
        })
        .collect();
    Order::from_levels(&levels)
        .visual
        .iter()
        .filter_map(|index| atoms.get(*index).copied())
        .map(|atom| Atom { byte: None, ..atom })
        .collect()
}

/// Adds a run's glyphs to `total`, the paragraphs' count so far, leaving out the ones that would
/// take it past the layout's bound; the first of those is what is answered.
fn cut_at_the_bound(atoms: &mut Vec<Atom>, total: &mut usize) -> Option<Atom> {
    let room = variable_text::MAX_CODES.saturating_sub(*total);
    let first_cut = atoms.get(room).copied();
    atoms.truncate(room);
    *total = total.saturating_add(atoms.len());
    first_cut
}

/// Shaped characters of one run, each from the first face of its style's path that has a code
/// for the stored character, asked for the form the joining rules and rule L4 display.
///
/// The same choice [`variable_text::encode`] makes for a plain value, per character: the
/// displayed form where the face has it, the stored letter where it has only that — said in
/// `unformed` — and nothing where it has neither, said in `missing`. `bytes` is whether the
/// characters are the string's own, so each glyph carries the byte it came from.
fn encode_items(
    items: &[Shaped],
    characters: &[(usize, char)],
    levels: Option<&Levels>,
    (style, index): (&Character, usize),
    faces: &mut Faces,
    (missing, unformed): (&mut String, &mut String),
    bytes: bool,
) -> Vec<Atom> {
    let path = faces.path(style);
    let mut atoms = Vec::with_capacity(items.len());
    for item in items {
        let Some(&(at, original)) = characters.get(item.source) else {
            continue;
        };
        let face = path.iter().copied().find(|face| {
            faces
                .get(*face)
                .is_some_and(|held| held.face.code(original).is_some())
        });
        let Some((face, held)) = face.and_then(|face| faces.get(face).map(|held| (face, held)))
        else {
            if !missing.contains(original) {
                missing.push(original);
            }
            let on_the_path = || path.iter().filter_map(|face| faces.get(*face));
            // Where a face this program chose is on the path, the shortfall is that one's.
            let is_the_documents = !on_the_path().any(|held| held.invented);
            for held in on_the_path() {
                if held.invented || (is_the_documents && faces.sets_whole) {
                    held.fell_short.set(true);
                }
            }
            continue;
        };
        let drawn = pdf_font::shaping::displayed(item.character, at, levels);
        let lookup = |character: char| held.face.code(character);
        let Some(code) =
            variable_text::code_of(&lookup, (drawn, original), item.unformed, unformed)
        else {
            if !missing.contains(original) {
                missing.push(original);
            }
            continue;
        };
        held.used.set(true);
        atoms.push(Atom {
            face,
            code,
            space: original == ' ',
            style: index,
            byte: bytes.then_some(at),
            tab: 0,
            radix: original == '.',
            kern: 0.0,
            shift: 0.0,
            kern_left: false,
        });
    }
    atoms
}

/// Kerns one run's glyphs by the pairs their face states: XFA 3.3 chapter 27's
/// `kerning-mode:pair` (*Kerning*, pages 1203 and 1204), kerning "based purely on the two
/// adjacent glyphs" (ADR 1682) — the face's own program's, or for §9.6.2.2's fourteen the pairs
/// Adobe published for the face (ADR 1916).
///
/// A pair is two glyphs of the run set in one face, adjacent in logical order — the order
/// OpenType's pairs are stated in — and the face is the one each glyph is drawn in, so a
/// character a later face of the search path draws pairs with nothing across the change. The
/// face's script table is the one the characters' script selects (ADR 1696), and its language
/// system the one the string's natural language selects (ADR 1708). A
/// face that states no pairs is said, with the reason, rather than kerned by numbers that are
/// not its own: a stand-in for a font the document names and does not embed, other than the
/// fourteen, among them.
fn kern(
    atoms: &mut [Atom],
    faces: &Faces,
    shaping: &Shaping,
    unkerned: &mut std::collections::BTreeSet<String>,
) {
    let levels = shaping.levels;
    for run in atoms.chunk_by_mut(|one, other| one.face == other.face) {
        let Some(held) = run.first().and_then(|first| faces.get(first.face)) else {
            continue;
        };
        let pairs = match held.pairs() {
            Ok(pairs) => pairs,
            Err(refused) => {
                unkerned.insert(format!("kerning-mode:pair, in {}", refused.phrase()));
                continue;
            }
        };
        let codes: Vec<pdf_font::Code> = run.iter().map(|atom| atom.code).collect();
        let scripts: Vec<pdf_font::pairs::Script> =
            run.iter().map(|atom| shaping.script(atom.byte)).collect();
        let right_to_left: Vec<bool> = run
            .iter()
            .map(|atom| {
                levels
                    .zip(atom.byte)
                    .is_some_and(|(levels, byte)| levels.level(byte) % 2 == 1)
            })
            .collect();
        let adjusted = held.face.font.pair_adjustments(
            pairs,
            &codes,
            &scripts,
            shaping.language,
            &right_to_left,
        );
        for ((atom, adjustment), reversed) in
            run.iter_mut().zip(&adjusted.glyphs).zip(&right_to_left)
        {
            atom.kern = adjustment.advance;
            atom.shift = adjustment.placement;
            atom.kern_left = *reversed;
        }
        if adjusted.vertical {
            unkerned.insert("kerning-mode:pair's vertical adjustments".to_owned());
        }
        if let Some(unread) = pairs.unread() {
            unkerned.insert(format!("kerning-mode:pair's {unread}"));
        }
    }
}

/// The box the text is laid out in, and the margins that frame the whole text.
#[derive(Debug, Clone, Copy)]
struct Room {
    left: f32,
    right: f32,
    top: f32,
    bottom: f32,
    /// The body's own top and bottom margins, which the vertical placement counts as text.
    margin_top: Linear,
    margin_bottom: Linear,
    valign: Option<VerticalAlign>,
}

impl Room {
    fn of(box_: [f32; 4], rich: &RichText) -> Self {
        let [top, _, bottom, _] = rich.body.margins.map(stated);
        Self {
            left: box_[0].min(box_[2]),
            right: box_[0].max(box_[2]),
            top: box_[1].max(box_[3]),
            bottom: box_[1].min(box_[3]),
            margin_top: top,
            margin_bottom: bottom,
            valign: rich
                .body
                .valign
                .or_else(|| rich.paragraphs.first().and_then(|first| first.block.valign)),
        }
    }

    fn height(self) -> f32 {
        (self.top - self.bottom).max(0.0)
    }
}

/// §9.4.4's displacement for one glyph, with the run's own size, spacing and scale.
struct Measure<'a> {
    faces: &'a Faces<'a>,
    styles: &'a Styles,
    appearance: &'a DefaultAppearance,
}

impl Measure<'_> {
    fn style(&self, index: usize) -> Option<&Character> {
        self.styles.get(index)
    }

    /// `Tc` for a run: the `/DA`'s, and the string's letter spacing beside it.
    fn character_spacing(&self, atom: Atom, root: f32) -> f32 {
        let Some(style) = self.style(atom.style) else {
            return self.appearance.character_spacing;
        };
        let size = size_at(style, root);
        let extra = match style.letter_spacing {
            Spacing::Length(length) => length.at(root),
            Spacing::OfSpace(share) => self
                .faces
                .get(atom.face)
                .and_then(|held| held.face.code(' ').map(|code| held.face.font.advance(code)))
                .map_or(0.0, |advance| advance * size * share),
        };
        self.appearance.character_spacing + extra
    }

    /// `Th` for a run: the `/DA`'s `Tz` and the string's horizontal glyph scale.
    fn horizontal_scale(&self, atom: Atom) -> f32 {
        self.appearance.horizontal_scaling
            * self
                .style(atom.style)
                .map_or(1.0, |style| style.horizontal_scale)
    }

    /// A glyph's advance; a tab's is its stop's, which [`tab_advance`] measures from where the
    /// tab stands, so it is nothing here.
    fn width(&self, atom: Atom, root: f32) -> f32 {
        if atom.tab > 0 {
            return 0.0;
        }
        let Some(style) = self.style(atom.style) else {
            return 0.0;
        };
        let Some(held) = self.faces.get(atom.face) else {
            return 0.0;
        };
        let word = if atom.code.takes_word_spacing() {
            self.appearance.word_spacing
        } else {
            0.0
        };
        ((held.face.font.advance(atom.code) + atom.kern)
            .mul_add(size_at(style, root), self.character_spacing(atom, root))
            + word)
            * self.horizontal_scale(atom)
    }

    /// The part of [`Self::width`] pair kerning adds: §9.4.4's `TJ` adjustment, scaled by the
    /// size and `Th` and by nothing else.
    fn kerning(&self, atom: Atom, root: f32) -> f32 {
        self.style(atom.style).map_or(0.0, |style| {
            atom.kern * size_at(style, root) * self.horizontal_scale(atom)
        })
    }

    fn widths(&self, atoms: &[Atom], root: f32) -> f32 {
        atoms.iter().map(|atom| self.width(*atom, root)).sum()
    }

    /// How far a glyph reaches above and below the line's baseline, and how tall its em is.
    fn extent(&self, atom: Atom, root: f32) -> (f32, f32, f32) {
        let Some(style) = self.style(atom.style) else {
            return (0.0, 0.0, 0.0);
        };
        let metrics = self.faces.get(atom.face).map_or(
            (
                variable_text::DEFAULT_ASCENT,
                variable_text::DEFAULT_DESCENT,
            ),
            |held| (held.face.metrics.ascent, held.face.metrics.descent),
        );
        let size = size_at(style, root) * style.vertical_scale;
        let rise = style.rise.at(root);
        (
            metrics.0.mul_add(size, rise),
            metrics.1.mul_add(size, rise),
            size,
        )
    }

    /// The extent an empty line takes, from its paragraph's own style and the first face it
    /// would be set in.
    fn strut(&self, style: usize, root: f32) -> (f32, f32, f32) {
        let Some(character) = self.style(style) else {
            return (0.0, 0.0, 0.0);
        };
        let size = size_at(character, root) * character.vertical_scale;
        let held = self.faces.get(0);
        let (ascent, descent) = held.map_or(
            (
                variable_text::DEFAULT_ASCENT,
                variable_text::DEFAULT_DESCENT,
            ),
            |held| (held.face.metrics.ascent, held.face.metrics.descent),
        );
        (ascent * size, descent * size, size)
    }
}

/// A run's size at a root size, never below zero.
fn size_at(style: &Character, root: f32) -> f32 {
    style.size.at(root).max(0.0)
}

/// One line, placed.
struct Line {
    /// The glyphs, in the order they are displayed: UAX #9's rule L2 over the logical order.
    atoms: Vec<Atom>,
    /// Which logical glyph each displayed one is, and back.
    order: Order,
    /// Where the line starts, after its alignment.
    x: f32,
    baseline: f32,
    /// How far the line reaches above and below its baseline, which is where a caret stands.
    ascent: f32,
    descent: f32,
    /// Extra space after each space on the line: a justified line's.
    gap: f32,
    tag: Option<(Vec<Atom>, f32)>,
    /// Where each displayed glyph is drawn from: Table 231 bit 25's cell centres, on a comb.
    cells: Option<Vec<f32>>,
    /// The boundaries between displayed glyphs, left to right, one more than there are glyphs:
    /// the advances the line is written with, or a comb's cell edges.
    edges: Vec<f32>,
    /// The bytes of [`RichText::text`] the line holds, a soft wrap's trailing spaces included.
    span: (usize, usize),
    /// Each displayed tab whose stop states a leader, by its place among [`Self::atoms`].
    leaders: Vec<(usize, super::style::Leader)>,
    /// The paragraph's left margin, which a leader's cycles are laid from.
    margin: f32,
}

/// The whole text, placed.
struct Plan {
    lines: Vec<Line>,
    fit: Fit,
    advance: f32,
}

/// Whether the text fits, on each of the axes Table 231 bit 24 asks about.
#[derive(Default)]
struct Fit {
    /// Whether some line is longer than the room it was given: a word longer than a line, or a
    /// single line's whole text.
    too_wide: bool,
    /// Whether the block is taller than the box.
    too_tall: bool,
    /// Whether a comb's characters outnumber its cells.
    too_many: bool,
}

impl Plan {
    /// Table 231 bit 24's question, on the axis the clause names for the shape: across the box
    /// for one line, down it for several, and in cells for a comb, as the plain layout asks it.
    fn overflows(&self, request: &Request) -> bool {
        if request.comb.is_some() {
            self.fit.too_many
        } else if request.multiline {
            self.fit.too_tall
        } else {
            self.fit.too_wide
        }
    }
}

/// A line before it is placed.
struct Broken {
    atoms: Vec<Atom>,
    /// The paragraph it belongs to.
    paragraph: usize,
    first: bool,
    last: bool,
    /// The bytes of [`RichText::text`] it holds.
    span: (usize, usize),
}

/// Breaks every paragraph into lines that fit its room.
fn break_lines(
    measure: &Measure,
    paragraphs: &[Encoded],
    root: f32,
    area: Room,
    (multiline, levels): (bool, Option<&Levels>),
) -> Vec<Broken> {
    let mut out = Vec::new();
    if !multiline {
        out.push(one_line(paragraphs));
        return out;
    }
    for (index, paragraph) in paragraphs.iter().enumerate() {
        let start_at = out.len();
        let (first_start, width) = horizontal(measure, paragraph, root, area, true);
        let (origin, rest_width) = horizontal(measure, paragraph, root, area, false);
        let mut from_margin = first_start - origin;
        let right_to_left = reads_right_to_left(paragraph, levels);
        let mut line: Vec<Atom> = Vec::new();
        let mut begins = paragraph.span.0;
        let mut reached = 0.0_f32;
        let mut last_space: Option<usize> = None;
        let mut limit = width;
        // A line's last glyph keeps no pair kerning, and neither does the last before the spaces
        // a line's end trims: the glyph it was kerned against is not drawn beside it.
        let push = |out: &mut Vec<Broken>, mut atoms: Vec<Atom>, span: (usize, usize)| {
            let shown = atoms.iter().rposition(|atom| !atom.space);
            for at in [shown, atoms.len().checked_sub(1)].into_iter().flatten() {
                if let Some(atom) = atoms.get_mut(at) {
                    atom.kern = 0.0;
                }
            }
            out.push(Broken {
                atoms,
                paragraph: index,
                first: false,
                last: false,
                span,
            });
        };
        for (at_item, item) in paragraph.items.iter().enumerate() {
            let atom = match item {
                Item::Glyph(atom) => atom,
                Item::Break { at, consumes } => {
                    push(&mut out, std::mem::take(&mut line), (begins, *at));
                    begins = at.saturating_add(usize::from(*consumes));
                    reached = 0.0;
                    last_space = None;
                    limit = rest_width;
                    from_margin = 0.0;
                    continue;
                }
            };
            reached += if atom.tab > 0 {
                let group = aligned_by(&paragraph.items, at_item);
                if right_to_left {
                    let cursor = from_margin + limit - reached;
                    tab_advance_leftward(
                        measure,
                        &paragraph.block,
                        (cursor, atom.tab),
                        &group,
                        root,
                    )
                } else {
                    let cursor = from_margin + reached;
                    tab_advance(measure, &paragraph.block, (cursor, atom.tab), &group, root)
                }
            } else {
                measure.width(*atom, root)
            };
            line.push(*atom);
            if atom.space {
                last_space = Some(line.len());
                // A space past the edge stays on the line it ends, where [`trimmed`] leaves it out,
                // rather than beginning the next one: CSS2 section 16.6.1 keeps none there either.
                continue;
            }
            // Whether the line fits ending here, where this glyph would keep no pair kerning.
            if reached - measure.kerning(*atom, root) <= limit || line.len() <= 1 {
                continue;
            }
            // Past the edge: break after the last space if there was one, else before this
            // glyph — the plain layout's rule ([`variable_text`]'s `wrap`).
            let at = last_space
                .filter(|at| *at < line.len())
                // not a repair: a break position among this line's own atoms, not a value the file
                //   states.
                .unwrap_or(line.len().saturating_sub(1));
            let carried = line.split_off(at);
            let wraps_at = carried.first().and_then(|atom| atom.byte).unwrap_or(begins);
            push(&mut out, std::mem::take(&mut line), (begins, wraps_at));
            begins = wraps_at;
            line = carried;
            from_margin = 0.0;
            reached = advances(measure, &paragraph.block, &line, root, Some(0.0))
                .last()
                .copied()
                // not a repair: the advance of the carried atoms, empty only when none carries,
                //   not a value the file states.
                .unwrap_or_default();
            last_space = None;
            limit = rest_width;
        }
        push(&mut out, line, (begins, paragraph.span.1.max(begins)));
        if let Some(first) = out.get_mut(start_at) {
            first.first = true;
        }
        if let Some(last) = out.last_mut() {
            last.last = true;
        }
    }
    out
}

/// The glyphs a tab at `at` aligns: those after it, up to the next tab or line break.
fn aligned_by(items: &[Item], at: usize) -> Vec<Atom> {
    // not a repair: the atoms after a tab at an index this program holds, not a value the file
    //   states.
    items
        .get(at.saturating_add(1)..)
        .unwrap_or_default()
        .iter()
        .map_while(|item| match item {
            Item::Glyph(next) if next.tab == 0 => Some(*next),
            Item::Glyph(_) | Item::Break { .. } => None,
        })
        .collect()
}

/// Table 231's Multiline clear: "the field's text shall be restricted to a single line".
/// Paragraphs and breaks join, as the plain layout's breaks draw nothing on one line.
fn one_line(paragraphs: &[Encoded]) -> Broken {
    let atoms: Vec<Atom> = paragraphs
        .iter()
        .flat_map(|paragraph| paragraph.items.iter())
        .filter_map(|item| match item {
            Item::Glyph(atom) => Some(*atom),
            Item::Break { .. } => None,
        })
        .collect();
    Broken {
        atoms,
        paragraph: 0,
        first: true,
        last: true,
        span: (
            paragraphs.first().map_or(0, |first| first.span.0),
            paragraphs.last().map_or(0, |last| last.span.1),
        ),
    }
}

/// A length the markup states, or none where it states none: a field and a note have no container
/// element whose own would stand in its place.
fn stated(length: Option<Linear>) -> Linear {
    // not a repair: CSS2 section 8.3's and 16.1's initial value of a margin and of `text-indent`.
    length.unwrap_or_default()
}

/// Where a paragraph's line may start, and how long it may be: the box less the paragraph's
/// margins, a list's indent, and on its first line the paragraph's indent.
fn horizontal(
    measure: &Measure,
    paragraph: &Encoded,
    root: f32,
    area: Room,
    first: bool,
) -> (f32, f32) {
    let [_, right, _, left] = paragraph.block.margins.map(stated);
    let list = match paragraph.list {
        ListIndent::None => 0.0,
        ListIndent::Levels(levels) => LIST_INDENT * f32::from(levels),
        ListIndent::Minimal => {
            paragraph
                .tag
                .as_ref()
                .map_or(0.0, |tag| measure.widths(tag, root))
                + TAG_GAP
        }
    };
    // *List Support*'s `text-indent` row: a list item's first-line indent is ignored, because
    // the tag stands where it would go (page 1214).
    let indent = if first && paragraph.tag.is_none() {
        stated(paragraph.block.indent).at(root)
    } else {
        0.0
    };
    let start = area.left + left.at(root) + list + indent;
    let end = area.right - right.at(root);
    (start, (end - start).max(0.0))
}

/// The atoms of a line that are drawn and measured for its alignment: CSS2 section 16.6.1 keeps
/// no space at a line's end.
fn trimmed(atoms: &[Atom]) -> &[Atom] {
    let end = atoms
        .iter()
        .rposition(|atom| !atom.space)
        .map_or(0, |at| at.saturating_add(1));
    // not a repair: a prefix of this program's own atoms, not a value the file states.
    atoms.get(..end).unwrap_or_default()
}

/// Each line's baseline below the top of the box, and how tall the whole block is.
///
/// The lines run down from the top, each one its own ascent below the last one's depth plus the
/// leading — or a paragraph's `line-height` apart — with the paragraphs' margins between them;
/// the block's place in the box is the caller's.
fn stack(
    measure: &Measure,
    paragraphs: &[Encoded],
    broken: &[Broken],
    root: f32,
    area: Room,
) -> (Vec<f32>, f32) {
    // Vertical positions relative to the top of the room, first; the block's placement after.
    let mut baselines = Vec::with_capacity(broken.len());
    let mut y = -area.margin_top.at(root);
    let mut previous: Option<(f32, usize)> = None;
    let mut last_descent = 0.0_f32;
    for line in broken {
        let paragraph = paragraphs.get(line.paragraph);
        let (ascent, descent, tall) = line_extent(measure, line, paragraphs, root);
        let line_height = paragraph
            .and_then(|paragraph| paragraph.block.line_height)
            .map(|height| height.at(root));
        match previous {
            None => {
                let top_margin =
                    paragraph.map_or(0.0, |paragraph| stated(paragraph.block.margins[0]).at(root));
                y -= top_margin + ascent;
            }
            Some((previous_descent, previous_paragraph)) => {
                if line.first && previous_paragraph != line.paragraph {
                    // CSS2 section 8.3.1: adjoining vertical margins collapse to the larger.
                    let bottom = paragraphs
                        .get(previous_paragraph)
                        .map_or(0.0, |paragraph| stated(paragraph.block.margins[2]).at(root));
                    let top = paragraph
                        .map_or(0.0, |paragraph| stated(paragraph.block.margins[0]).at(root));
                    y -= bottom.max(top);
                }
                // not a repair: the specification's own default for an absent line height, the
                //   tallest thing on the line (*Line Spacing*, page 1191).
                let step = line_height.unwrap_or_else(|| {
                    // *Line Spacing*'s default, the tallest thing on the line (page 1191): the
                    // plain layout's 13/12 of the size for a line of one size, made of the
                    // previous line's depth, this one's height and the leading between them.
                    let leading = (tall * variable_text::LINE_HEIGHT - (ascent - descent)).max(0.0);
                    -previous_descent + ascent + leading
                });
                y -= step;
            }
        }
        baselines.push(y);
        previous = Some((descent, line.paragraph));
        last_descent = descent;
    }
    let bottom_margin = broken
        .last()
        .and_then(|line| paragraphs.get(line.paragraph))
        .map_or(0.0, |paragraph| stated(paragraph.block.margins[2]).at(root));
    // not a repair: the last baseline of lines this program stacked, absent only when there is no
    //   line, not a value the file states.
    let total = -(baselines.last().copied().unwrap_or(0.0) + last_descent)
        + bottom_margin
        + area.margin_bottom.at(root);
    (baselines, total)
}

/// Places every line.
fn plan(
    measure: &Measure,
    paragraphs: &[Encoded],
    root: f32,
    area: Room,
    request: &Request,
    levels: Option<&Levels>,
) -> Plan {
    let multiline = request.multiline && request.comb.is_none();
    let broken = break_lines(measure, paragraphs, root, area, (multiline, levels));
    let (baselines, total) = stack(measure, paragraphs, &broken, root, area);
    // not a repair: a string stating no `text-valign` (chapter 27's extension, page 1197) is
    //   placed as the plain value is, by `variable_text`'s documented choice (`Stack::first`): a
    //   single line centred, several from the top.
    let valign = area.valign.unwrap_or(if multiline {
        VerticalAlign::Top
    } else {
        VerticalAlign::Middle
    });
    let offset = match valign {
        VerticalAlign::Top => area.top,
        VerticalAlign::Middle => area.top - (area.height() - total) * 0.5,
        VerticalAlign::Bottom => area.top - (area.height() - total),
    };

    let mut lines = Vec::with_capacity(broken.len());
    let mut advance = 0.0_f32;
    let mut fit = Fit {
        too_tall: total > area.height(),
        ..Fit::default()
    };
    for (line, baseline) in broken.into_iter().zip(baselines) {
        lines.extend(place_line(
            measure,
            (paragraphs, line, offset + baseline),
            (root, area, request, levels),
            (&mut fit, &mut advance),
        ));
    }
    Plan {
        lines,
        fit,
        advance,
    }
}

/// One broken line placed: its glyphs in display order at their boundaries, by [`tab_line`] where
/// a tab shares the line with text read right to left, by [`comb_line`] on a comb, and by
/// [`aligned`] otherwise; what it needs of the box is added to `fit` and `advance`.
fn place_line(
    measure: &Measure,
    (paragraphs, line, baseline): (&[Encoded], Broken, f32),
    (root, area, request, levels): (f32, Room, &Request, Option<&Levels>),
    (fit, advance): (&mut Fit, &mut f32),
) -> Option<Line> {
    let paragraph = paragraphs.get(line.paragraph)?;
    let (ascent, descent, _) = line_extent(measure, &line, paragraphs, root);
    let (start, width) = horizontal(measure, paragraph, root, area, line.first);
    let (origin, _) = horizontal(measure, paragraph, root, area, false);
    let (order, shown, reversed) = displayed(trimmed(&line.atoms), line.span, levels);
    let right_to_left = reads_right_to_left(paragraph, levels);
    let tag = |x: f32| {
        line.first
            .then(|| {
                paragraph.tag.as_ref().map(|tag| {
                    let tag_width = measure.widths(tag, root);
                    (tag.clone(), x - TAG_GAP - tag_width)
                })
            })
            .flatten()
    };
    // A tab divides its line into groups, each in its own display order, placed group by
    // group from the edge the paragraph starts at (ADR 1660): wherever a run reads right to
    // left, the whole line's reordering would carry a tab across the text it separates.
    if request.comb.is_none()
        && (reversed || right_to_left)
        && shown.iter().any(|atom| atom.tab > 0)
    {
        let placed = tab_line(
            measure,
            &paragraph.block,
            (trimmed(&line.atoms), line.span, levels),
            root,
            (origin, start, width),
            (right_to_left, request.quadding),
        );
        *advance = advance.max(placed.used);
        fit.too_wide |= placed.used > width;
        return Some(Line {
            atoms: placed.shown,
            order: placed.order,
            x: placed.x,
            baseline,
            ascent,
            descent,
            gap: 0.0,
            tag: tag(start),
            cells: None,
            edges: placed.edges,
            span: line.span,
            leaders: placed.leaders,
            margin: origin,
        });
    }
    let shown = shown.as_slice();
    if let Some(cells) = request.comb {
        let (placed, many) = comb_line(measure, shown, root, (start, width), cells, request);
        // Auto-sizing a comb asks the plain layout's question, the whole advance against the
        // box; whether it overflows is asked in cells.
        fit.too_wide |= measure.widths(shown, root) > width;
        fit.too_many |= many;
        // not a repair: the last edge of a line this program laid out, not a value the file
        //   states.
        *advance = advance.max(placed.edges.last().copied().unwrap_or(start) - start);
        return Some(Line {
            atoms: shown.to_vec(),
            order,
            x: start,
            baseline,
            ascent,
            descent,
            gap: 0.0,
            tag: None,
            cells: Some(placed.cells),
            edges: placed.edges,
            span: line.span,
            leaders: Vec::new(),
            margin: origin,
        });
    }
    let (x, gap, edges, leaders) = aligned(
        measure,
        (paragraph, &line),
        shown,
        root,
        (start, width, (!reversed).then_some(start - origin)),
        request,
    );
    // not a repair: the last edge of a line this program laid out, not a value the file states.
    let used = edges.last().copied().unwrap_or(x)
        - x
        - gap * variable_text::count(shown.iter().filter(|atom| atom.space).count());
    *advance = advance.max(used);
    if used > width {
        fit.too_wide = true;
    }
    let tag = tag(start);
    Some(Line {
        atoms: shown.to_vec(),
        order,
        x,
        baseline,
        ascent,
        descent,
        gap,
        tag,
        cells: None,
        edges,
        span: line.span,
        leaders,
        margin: origin,
    })
}

/// Whether a paragraph reads right to left: the level UAX #9's rules P2 and P3 gave it.
fn reads_right_to_left(paragraph: &Encoded, levels: Option<&Levels>) -> bool {
    levels.is_some_and(|levels| levels.paragraph_level(paragraph.span.0) % 2 == 1)
}

/// A line divided by its tabs, placed: [`tab_line`]'s answer.
struct TabLine {
    shown: Vec<Atom>,
    order: Order,
    edges: Vec<f32>,
    leaders: Vec<(usize, super::style::Leader)>,
    x: f32,
    used: f32,
}

/// A line holding a tab, placed group by group: the text between two tabs is a group, shown in
/// rule L2's order over its own glyphs, and the groups follow one another from the edge the
/// paragraph starts at — the left in a paragraph read left to right, the right in one read right
/// to left, where chapter 2's *Tab Stops* has each tab move to the next stop on the left (page
/// 61) and a default stop right-align what follows it (chapter 27, page 1205). UAX #9 gives the
/// same order: a tab is a segment separator, which rule L1 resets to the paragraph's level, so no
/// reordering carries text across one. The paragraph's alignment then moves the placed line the
/// way [`aligned`] moves a line read left to right, mirrored: room left over goes before the start
/// edge for an alignment toward the other edge, half of it for a centred one (ADR 1660).
fn tab_line(
    measure: &Measure,
    block: &super::style::Block,
    (logical, span, levels): (&[Atom], (usize, usize), Option<&Levels>),
    root: f32,
    (origin, start, width): (f32, f32, f32),
    (right_to_left, quadding): (bool, Quadding),
) -> TabLine {
    // not a repair: an absent text alignment in the markup is the field's own quadding, read
    //   elsewhere; no value is made up.
    let align = block.align.unwrap_or(match quadding {
        Quadding::Left => Align::Left,
        Quadding::Centred => Align::Centre,
        Quadding::Right => Align::Right,
    });
    let line_levels = line_levels(logical, span, levels);
    let groups = tab_groups(logical, &line_levels);
    let begin = start - origin;
    let placed = place_groups(
        measure,
        block,
        (logical, &groups),
        root,
        (begin, width),
        right_to_left,
    );
    // Displayed left to right: in a right-to-left paragraph the last group first, each followed by
    // the tab that opened it; otherwise each group preceded by its tab.
    let mut visual: Vec<usize> = Vec::with_capacity(logical.len());
    let mut widths: Vec<f32> = Vec::with_capacity(logical.len());
    let mut leaders = Vec::new();
    let order_of_groups: Vec<usize> = if right_to_left {
        (0..groups.len()).rev().collect()
    } else {
        (0..groups.len()).collect()
    };
    let first_left = order_of_groups
        .first()
        .and_then(|at| placed.get(*at))
        .map_or(begin, |group| group.left);
    for at in order_of_groups {
        let (Some((tab, members)), Some(group)) = (groups.get(at), placed.get(at)) else {
            continue;
        };
        let mut push_tab = |visual: &mut Vec<usize>, widths: &mut Vec<f32>| {
            if let Some(index) = tab {
                if let Some(leader) = group.leader {
                    leaders.push((visual.len(), leader.clone()));
                }
                visual.push(*index);
                widths.push((group.room.1 - group.room.0).max(0.0));
            }
        };
        if !right_to_left {
            push_tab(&mut visual, &mut widths);
        }
        for index in members {
            visual.push(*index);
            widths.push(
                logical
                    .get(*index)
                    .map_or(0.0, |atom| measure.width(*atom, root)),
            );
        }
        if right_to_left {
            push_tab(&mut visual, &mut widths);
        }
    }
    let spare = (width - widths.iter().sum::<f32>()).max(0.0);
    let shift = match (align, right_to_left) {
        (Align::Centre, true) => -spare * 0.5,
        (Align::Centre, false) => spare * 0.5,
        (Align::Left, true) => -spare,
        (Align::Right, false) => spare,
        _ => 0.0,
    };
    let x = origin + first_left + shift;
    let mut edges = Vec::with_capacity(widths.len().saturating_add(1));
    let mut at = x;
    edges.push(at);
    for width in &widths {
        at += width;
        edges.push(at);
    }
    let shown = visual
        .iter()
        .filter_map(|index| logical.get(*index).copied())
        .collect();
    TabLine {
        shown,
        order: Order::from_visual(visual, &line_levels),
        used: at - x,
        edges,
        leaders,
        x,
    }
}

/// One group of a tab line: the tab that opens it, and its glyphs' logical indices in display
/// order.
type TabGroup = (Option<usize>, Vec<usize>);

/// A line's groups: the tab that opens each, and its glyphs' logical indices in rule L2's order
/// over their own levels. The first group has no tab.
fn tab_groups(logical: &[Atom], line_levels: &[u8]) -> Vec<TabGroup> {
    let mut groups: Vec<TabGroup> = vec![(None, Vec::new())];
    for (index, atom) in logical.iter().enumerate() {
        if atom.tab > 0 {
            groups.push((Some(index), Vec::new()));
        } else if let Some((_, members)) = groups.last_mut() {
            members.push(index);
        }
    }
    for (_, members) in &mut groups {
        let group_levels: Vec<u8> = members
            .iter()
            // not a repair: a level looked up by an index of this program's own lines, not a value
            //   the file states.
            .map(|index| line_levels.get(*index).copied().unwrap_or_default())
            .collect();
        if group_levels.iter().any(|level| level % 2 == 1) {
            let visual = pdf_font::shaping::visual_order(&group_levels);
            *members = visual
                .iter()
                .filter_map(|at| members.get(*at).copied())
                .collect();
        }
    }
    groups
}

/// One group of a tab line, placed: its left edge and the room its tab advances, both from the
/// margin, and the leader that room is filled with.
struct PlacedGroup<'a> {
    left: f32,
    room: (f32, f32),
    leader: Option<&'a super::style::Leader>,
}

/// Places each group from the edge the paragraph starts at, each tab meeting its stop as
/// [`tab_advance`] and [`tab_advance_leftward`] measure it; a stop the group would have to start
/// behind the cursor to meet is met as near as the cursor allows.
fn place_groups<'a>(
    measure: &Measure,
    block: &'a super::style::Block,
    (logical, groups): (&[Atom], &[TabGroup]),
    root: f32,
    (begin, width): (f32, f32),
    right_to_left: bool,
) -> Vec<PlacedGroup<'a>> {
    let mut cursor = if right_to_left { begin + width } else { begin };
    let mut placed = Vec::with_capacity(groups.len());
    for (tab, members) in groups {
        let atoms: Vec<Atom> = members
            .iter()
            .filter_map(|index| logical.get(*index).copied())
            .collect();
        let whole = measure.widths(&atoms, root);
        let count = tab
            .and_then(|index| logical.get(index))
            .map_or(0, |atom| atom.tab);
        if right_to_left {
            let (right, leader) = match reached_stop_leftward(block, (cursor, count), root) {
                Some((align, stop, leader)) if count > 0 => (
                    (stop - lead(measure, align, true, &atoms, root) + whole).min(cursor),
                    leader,
                ),
                _ => (cursor, None),
            };
            placed.push(PlacedGroup {
                left: right - whole,
                room: (right, cursor),
                leader,
            });
            cursor = right - whole;
        } else {
            let (left, leader) = match reached_stop(block, (cursor, count), root) {
                Some((align, stop, leader)) if count > 0 => (
                    (stop - lead(measure, align, false, &atoms, root)).max(cursor),
                    leader,
                ),
                _ => (cursor, None),
            };
            placed.push(PlacedGroup {
                left,
                room: (cursor, left),
                leader,
            });
            cursor = left + whole;
        }
    }
    placed
}

/// Where a line starts after its alignment, the extra room after each space a justified line
/// takes, the boundaries between its displayed glyphs, and the leader each tab's stop states.
fn aligned(
    measure: &Measure,
    (paragraph, line): (&Encoded, &Broken),
    shown: &[Atom],
    root: f32,
    (start, width, from_margin): (f32, f32, Option<f32>),
    request: &Request,
) -> (f32, f32, Vec<f32>, Vec<(usize, super::style::Leader)>) {
    let advanced = advances(measure, &paragraph.block, shown, root, from_margin);
    let leaders = from_margin.map_or_default(|from_margin| {
        shown
            .iter()
            .zip(&advanced)
            .enumerate()
            .filter(|(_, (atom, _))| atom.tab > 0)
            .filter_map(|(at, (atom, before))| {
                let (_, _, leader) =
                    reached_stop(&paragraph.block, (from_margin + before, atom.tab), root)?;
                Some((at, leader?.clone()))
            })
            .collect()
    });
    // not a repair: the last advance of a line this program laid out, not a value the file states.
    let used = advanced.last().copied().unwrap_or_default();
    // not a repair: an absent text alignment in the markup is the field's own quadding, read
    //   elsewhere; no value is made up.
    let align = paragraph.block.align.unwrap_or(match request.quadding {
        Quadding::Left => Align::Left,
        Quadding::Centred => Align::Centre,
        Quadding::Right => Align::Right,
    });
    let spaces = shown.iter().filter(|atom| atom.space).count();
    let justified = match align {
        Align::Justify => !line.last,
        Align::JustifyAll => true,
        Align::Left | Align::Centre | Align::Right => false,
    } && spaces > 0
        && used < width;
    let (x, gap) = match align {
        _ if justified => (start, (width - used) / variable_text::count(spaces)),
        Align::Centre => (start + (width - used) * 0.5, 0.0),
        Align::Right => (start + width - used, 0.0),
        Align::Left | Align::Justify | Align::JustifyAll => (start, 0.0),
    };
    let mut edges = Vec::with_capacity(shown.len().saturating_add(1));
    let mut extra = 0.0_f32;
    edges.push(x);
    for (atom, at) in shown.iter().zip(advanced.iter().skip(1)) {
        if atom.space {
            extra += gap;
        }
        edges.push(x + at + extra);
    }
    (x, gap, edges, leaders)
}

/// The running advance at each boundary of a line's glyphs, from zero, a tab as wide as the way
/// to its stop. `from_margin` is how far the line starts from the paragraph's left margin, which
/// is where *Tab Stops* measures every stop from (page 1207); `None` for a line read right to left
/// in part, which holds no tab here because [`tab_line`] places every such line that does.
fn advances(
    measure: &Measure,
    block: &super::style::Block,
    atoms: &[Atom],
    root: f32,
    from_margin: Option<f32>,
) -> Vec<f32> {
    let mut out = Vec::with_capacity(atoms.len().saturating_add(1));
    let mut at = 0.0_f32;
    out.push(at);
    for (index, atom) in atoms.iter().enumerate() {
        at += match from_margin {
            Some(from_margin) if atom.tab > 0 => {
                // not a repair: the atoms after the one at this index of this program's own line,
                //   not a value the file states.
                let group: Vec<Atom> = atoms
                    .get(index.saturating_add(1)..)
                    .unwrap_or_default()
                    .iter()
                    .take_while(|next| next.tab == 0)
                    .copied()
                    .collect();
                tab_advance(measure, block, (from_margin + at, atom.tab), &group, root)
            }
            _ => measure.width(*atom, root),
        };
        out.push(at);
    }
    out
}

/// How far a tab at `position` from the left margin advances, by `count` stops, before `group` —
/// the text it aligns, up to the next tab or the line's end.
///
/// *Tab Stops* (pages 1205 to 1207): the stated stops first, then the default ones at every
/// multiple of `tab-interval` beyond the last stated; each tab moves to the next stop past the
/// cursor, and the last one reached aligns the group — its left edge at a left stop, its right
/// edge at a right one, its middle at a centred one, and its first radix at a decimal one, or its
/// right edge where it has none. A stop the group would have to start behind the cursor to meet
/// is met as near as the cursor allows, and no stop past the cursor is no advance: the chapter
/// sets none where neither property states one.
fn tab_advance(
    measure: &Measure,
    block: &super::style::Block,
    (position, count): (f32, u16),
    group: &[Atom],
    root: f32,
) -> f32 {
    let Some((align, stop, _)) = reached_stop(block, (position, count), root) else {
        return 0.0;
    };
    let lead = lead(measure, align, false, group, root);
    (stop - lead - position).max(0.0)
}

/// How far right of a group's left edge its stop stands, for the stop's alignment in a paragraph
/// read left to right or right to left; `group` is in display order.
fn lead(
    measure: &Measure,
    align: super::style::TabAlign,
    right_to_left: bool,
    group: &[Atom],
    root: f32,
) -> f32 {
    use super::style::TabAlign;
    let whole = measure.widths(group, root);
    match align {
        TabAlign::Left => 0.0,
        TabAlign::Centre => whole * 0.5,
        TabAlign::Right => whole,
        TabAlign::After => {
            if right_to_left {
                whole
            } else {
                0.0
            }
        }
        TabAlign::Before => {
            if right_to_left {
                0.0
            } else {
                whole
            }
        }
        TabAlign::Decimal => group
            .iter()
            .position(|atom| atom.radix)
            .map_or(whole, |radix| {
                // not a repair: a range of this program's own atoms, not a value the file states.
                measure.widths(group.get(..radix).unwrap_or_default(), root)
            }),
    }
}

/// [`tab_advance`] in a paragraph read right to left, where `position` is the cursor's distance
/// from the left margin and the tab moves it leftwards: how far, to the right edge of `group`.
fn tab_advance_leftward(
    measure: &Measure,
    block: &super::style::Block,
    (position, count): (f32, u16),
    group: &[Atom],
    root: f32,
) -> f32 {
    let Some((align, stop, _)) = reached_stop_leftward(block, (position, count), root) else {
        return 0.0;
    };
    let whole = measure.widths(group, root);
    let right = stop - lead(measure, align, true, group, root) + whole;
    (position - right).max(0.0)
}

/// [`reached_stop`] for a paragraph read right to left. Chapter 2's *Tab Stops* makes the next
/// stop the one on the left where the text flows that way (page 61): the nearest stated stop left
/// of the cursor, then the default ones at multiples of `tab-interval` from the left margin,
/// which chapter 27 puts in effect beyond the stated ones (page 1205) — read in the direction the
/// text flows, so left of the leftmost — and right-aligned in such a paragraph, [`TabAlign::After`].
///
/// [`TabAlign::After`]: super::style::TabAlign::After
fn reached_stop_leftward(
    block: &super::style::Block,
    (position, count): (f32, u16),
    root: f32,
) -> Option<(super::style::TabAlign, f32, Option<&super::style::Leader>)> {
    use super::style::TabAlign;
    let interval = block
        .tab_interval
        .map(|interval| interval.at(root))
        .filter(|interval| *interval > 0.0);
    let first_stated = block
        .tab_stops
        .iter()
        .map(|stop| stop.at.at(root))
        .fold(f32::INFINITY, f32::min);
    let mut cursor = position;
    let mut reached = None;
    for _ in 0..count {
        let next = block
            .tab_stops
            .iter()
            .filter(|stop| stop.at.at(root) < cursor - f32::EPSILON)
            .max_by(|one, other| one.at.at(root).total_cmp(&other.at.at(root)))
            .map(|stop| (stop.align, stop.at.at(root), stop.leader.as_ref()))
            .or_else(|| {
                let interval = interval?;
                let below = cursor.min(first_stated);
                let steps = (below / interval).ceil() - 1.0;
                (steps >= 1.0).then_some((TabAlign::After, steps * interval, None))
            });
        let Some(stop) = next else {
            break;
        };
        cursor = stop.1;
        reached = Some(stop);
    }
    reached
}

/// The stop a tab at `position` from the left margin reaches by `count` stops, with its alignment
/// and its leader: the stated stops first, then the default ones every `tab-interval` beyond the
/// last stated, which are left-aligned and blank. `None` where no stop lies past the cursor.
fn reached_stop(
    block: &super::style::Block,
    (position, count): (f32, u16),
    root: f32,
) -> Option<(super::style::TabAlign, f32, Option<&super::style::Leader>)> {
    use super::style::TabAlign;
    let interval = block
        .tab_interval
        .map(|interval| interval.at(root))
        .filter(|interval| *interval > 0.0);
    let last_stated = block
        .tab_stops
        .iter()
        .map(|stop| stop.at.at(root))
        .fold(0.0_f32, f32::max);
    let mut cursor = position;
    let mut reached = None;
    for _ in 0..count {
        let next = block
            .tab_stops
            .iter()
            .find(|stop| stop.at.at(root) > cursor + f32::EPSILON)
            .map(|stop| (stop.align, stop.at.at(root), stop.leader.as_ref()))
            .or_else(|| {
                let interval = interval?;
                let from = cursor.max(last_stated);
                let steps = (from / interval).floor() + 1.0;
                Some((TabAlign::After, steps * interval, None))
            });
        let Some(stop) = next else {
            break;
        };
        cursor = stop.1;
        reached = Some(stop);
    }
    reached
}

/// A line's glyphs in display order, the order itself, and whether any reads right to left.
fn displayed(
    logical: &[Atom],
    span: (usize, usize),
    levels: Option<&Levels>,
) -> (Order, Vec<Atom>, bool) {
    let levels = line_levels(logical, span, levels);
    let reversed = levels.iter().any(|level| level % 2 == 1);
    let order = Order::from_levels(&levels);
    let shown = order
        .visual
        .iter()
        .filter_map(|index| logical.get(*index).copied())
        .collect();
    (order, shown, reversed)
}

/// Each glyph's level, by UAX #9 over the whole string with rule L1 applied at this line's ends;
/// every level 0 where the string has no right-to-left character.
fn line_levels(atoms: &[Atom], span: (usize, usize), levels: Option<&Levels>) -> Vec<u8> {
    let Some(levels) = levels else {
        return vec![0; atoms.len()];
    };
    let by_byte = levels.line_levels(span.0..span.1.max(span.0));
    atoms
        .iter()
        .map(|atom| {
            atom.byte
                .and_then(|byte| by_byte.get(byte.saturating_sub(span.0)).copied())
                // not a repair: a lookup by a byte offset of this program's own map, not a value
                //   the file states.
                .unwrap_or_default()
        })
        .collect()
}

/// A comb's line: where each displayed glyph is drawn, and the cell edges between them.
struct CombLine {
    cells: Vec<f32>,
    edges: Vec<f32>,
}

/// Table 231 bit 25: the box divided into `cells` equal positions and one character in each,
/// left to right in display order, each glyph centred in its cell at its own size — the plain
/// comb's placement (`variable_text`'s `comb`), run by run. The second answer is whether the
/// characters outnumber the cells.
fn comb_line(
    measure: &Measure,
    shown: &[Atom],
    root: f32,
    (start, width): (f32, f32),
    cells: u32,
    request: &Request,
) -> (CombLine, bool) {
    // not a repair: a cell count widened to a count, not a value the file states.
    let count = variable_text::count(usize::try_from(cells).unwrap_or(usize::MAX)).max(1.0);
    let used = variable_text::count(shown.len());
    let first = match request.quadding {
        Quadding::Left => 0.0,
        Quadding::Centred => ((count - used) * 0.5).max(0.0).floor(),
        Quadding::Right => (count - used).max(0.0),
    };
    let cell = width / count;
    let edge = |slot: f32| cell.mul_add(slot.min(count), start);
    let mut placed = CombLine {
        cells: Vec::with_capacity(shown.len()),
        edges: vec![edge(first)],
    };
    for (index, atom) in shown.iter().enumerate() {
        let slot = first + variable_text::count(index);
        let advance = measure.width(*atom, root);
        placed
            .cells
            .push(cell.mul_add(slot, (cell - advance) * 0.5) + start);
        placed.edges.push(edge(slot + 1.0));
    }
    (placed, used > count)
}

/// A line's ascent, descent and tallest em, from its glyphs or, for an empty line, its
/// paragraph's own style.
fn line_extent(
    measure: &Measure,
    line: &Broken,
    paragraphs: &[Encoded],
    root: f32,
) -> (f32, f32, f32) {
    let mut extent: Option<(f32, f32, f32)> = None;
    let tag = if line.first {
        paragraphs
            .get(line.paragraph)
            .and_then(|paragraph| paragraph.tag.as_deref())
            // not a repair: the tag of a paragraph this program built, absent for one with no list
            //   marker, not a value the file states.
            .unwrap_or_default()
    } else {
        &[]
    };
    for atom in line.atoms.iter().chain(tag) {
        let (ascent, descent, tall) = measure.extent(*atom, root);
        extent = Some(extent.map_or((ascent, descent, tall), |(a, d, t)| {
            (a.max(ascent), d.min(descent), t.max(tall))
        }));
    }
    // not a repair: an empty line measures as its paragraph's strut, this program's own measure,
    //   not a value the file states.
    extent.unwrap_or_else(|| {
        paragraphs
            .get(line.paragraph)
            .map_or((0.0, 0.0, 0.0), |paragraph| {
                measure.strut(paragraph.strut, root)
            })
    })
}

/// §12.7.4.3's auto-size over the whole string: the largest root size at which every line fits
/// its room and the block fits the box, found by the same bounded halving the plain layout uses.
fn auto_size(measure: &Measure, paragraphs: &[Encoded], area: Room, request: &Request) -> f32 {
    let fits = |root: f32| {
        // The order a line is displayed in moves nothing that fits or does not, so the levels
        // are not asked for here.
        let planned = plan(measure, paragraphs, root, area, request, None);
        !planned.fit.too_wide && !planned.fit.too_tall
    };
    let mut low = variable_text::MIN_AUTO_SIZE;
    let mut high = area.height().max(variable_text::MIN_AUTO_SIZE);
    if fits(high) {
        return high;
    }
    for _ in 0..variable_text::AUTO_SIZE_STEPS {
        let middle = f32::midpoint(low, high);
        if fits(middle) {
            low = middle;
        } else {
            high = middle;
        }
    }
    low
}

/// What the stream has set so far, so a run states only what changes.
#[derive(Default)]
struct State {
    font: Option<(usize, u32)>,
    colour: Option<Ink>,
    spacing: Option<u32>,
    scale: Option<u32>,
}

/// A run's colour as the stream sets it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ink {
    /// The `/DA`'s own, by replaying its operators.
    Default,
    /// An sRGB colour, as the three bytes `#rrggbb` states.
    Rgb([u8; 3]),
}

/// A number as the stream writes it.
fn bits(value: f32) -> u32 {
    value.to_bits()
}

/// A colour as the stream compares it: three bytes, which is what `#rrggbb` states.
fn colour_key(colour: Option<[f32; 3]>) -> Ink {
    colour.map_or(Ink::Default, |components| {
        Ink::Rgb(components.map(|component| {
            // not a repair: components are bytes over 255 from `style::colour`, so already inside
            //   0..=1; the clamp guards the cast below, not a value the file states.
            let scaled = (component.clamp(0.0, 1.0) * 255.0).round();
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "clamped to 0..=255 and rounded the line above"
            )]
            {
                scaled as u8
            }
        }))
    })
}

/// Writes one line: its tag, then its glyphs grouped by face and style, and its decorations into
/// a second stream that follows the text object.
fn write_line(
    stream: &mut String,
    decorations: &mut String,
    state: &mut State,
    measure: &Measure,
    line: &Line,
    root: f32,
) -> Result<(), NonFinite> {
    // A tag is written a face at a time: its characters can be drawn by more than one, a
    // generated numeral in a machine's face and its full stop in the run's.
    if let Some((atoms, x)) = &line.tag {
        let mut at = *x;
        for group in atoms.chunk_by(|one, other| one.face == other.face) {
            write_group(
                stream,
                decorations,
                state,
                measure,
                group,
                at,
                line.baseline,
                root,
            )?;
            at += measure.widths(group, root);
        }
    }
    // Table 231 bit 25: a glyph to a cell, each written where its cell centres it.
    if let Some(cells) = &line.cells {
        for (atom, x) in line.atoms.iter().zip(cells) {
            write_group(
                stream,
                decorations,
                state,
                measure,
                std::slice::from_ref(atom),
                *x,
                line.baseline,
                root,
            )?;
        }
        return Ok(());
    }
    let mut start = 0_usize;
    while start < line.atoms.len() {
        let Some(first) = line.atoms.get(start) else {
            break;
        };
        // A tab draws its stop's leader, if it states one, across the room it advances: the
        // boundary after it is where the next group starts.
        if first.tab > 0 {
            if let Some((_, leader)) = line.leaders.iter().find(|(at, _)| *at == start) {
                // not a repair: edges of a line this program laid out, not values the file states.
                let from = line.edges.get(start).copied().unwrap_or(line.x);
                let to = line
                    .edges
                    .get(start.saturating_add(1))
                    .copied()
                    .unwrap_or(from);
                write_leader(
                    stream,
                    decorations,
                    state,
                    measure,
                    (*first, leader),
                    (from, to, line.margin),
                    line.baseline,
                    root,
                )?;
            }
            start = start.saturating_add(1);
            continue;
        }
        // A group is the longest run of one face and one style, and on a justified line it ends
        // after each space, where the extra room is inserted; a tab ends it too.
        let mut end = start.saturating_add(1);
        if !(line.gap > 0.0 && first.space) {
            while let Some(next) = line.atoms.get(end) {
                if next.face != first.face || next.style != first.style || next.tab > 0 {
                    break;
                }
                end = end.saturating_add(1);
                if line.gap > 0.0 && next.space {
                    break;
                }
            }
        }
        // not a repair: a range of this program's own atoms and the edge it starts at, not values
        //   the file states.
        let group = line.atoms.get(start..end).unwrap_or_default();
        // Each group is written at the boundary the line was placed with, so the stream and a
        // host's answers read one set of positions.
        let x = line.edges.get(start).copied().unwrap_or(line.x);
        write_group(
            stream,
            decorations,
            state,
            measure,
            group,
            x,
            line.baseline,
            root,
        )?;
        start = end;
    }
    Ok(())
}

/// The share of a leader's room a dot or a dash of a rule takes in each cycle, and the cycle's
/// length in thicknesses: chapter 2 states neither, so both are this tree's (ADR 1660).
pub(crate) const DASH_CYCLE: f32 = 4.0;
/// A dotted rule's cycle, in thicknesses: a square dot and its own width of gap.
pub(crate) const DOT_CYCLE: f32 = 2.0;

/// Draws one tab leader across `from` to `to`: chapter 2's *Tab Leader Pattern* (pages 63 to 65).
///
/// The cycles are laid on a grid from the paragraph's left margin, so leaders on different lines
/// line up as the chapter's `leaderAlignment` wants them to — `none` leaves the alignment to the
/// processor, and this is its choice — and the chapter has a processor leave a partial cycle
/// unrendered, so a cycle the room cannot hold whole is left blank. A cycle is the
/// larger of `leaderPatternWidth` and the pattern's own width. Dots and content are the run's own
/// glyphs, set at the baseline; a rule is drawn in the text's colour, centred on it, a
/// dashed or dotted one as filled pieces (ADR 1660).
#[expect(
    clippy::too_many_arguments,
    reason = "write_group's inputs, and the leader and the room it fills"
)]
fn write_leader(
    stream: &mut String,
    decorations: &mut String,
    state: &mut State,
    measure: &Measure,
    (tab, leader): (Atom, &super::style::Leader),
    (from, to, margin): (f32, f32, f32),
    baseline: f32,
    root: f32,
) -> Result<(), NonFinite> {
    use super::style::{LeaderPattern, RuleStyle};
    let Some(style) = measure.style(tab.style) else {
        return Ok(());
    };
    let size = size_at(style, root);
    let stated_width = leader.width.map_or(0.0, |width| width.at(root));
    let cycles = |inherent: f32| -> Vec<f32> {
        let cycle = inherent.max(stated_width);
        if cycle <= 0.0 || to <= from {
            return Vec::new();
        }
        let first = ((from - margin) / cycle).ceil();
        let mut out = Vec::new();
        let mut index = first;
        while margin + (index + 1.0) * cycle <= to + f32::EPSILON
            && out.len() < variable_text::MAX_CODES
        {
            out.push(margin + index * cycle);
            index += 1.0;
        }
        out
    };
    match &leader.pattern {
        LeaderPattern::Dots | LeaderPattern::Content(_) => {
            let text = match &leader.pattern {
                LeaderPattern::Content(content) => content.as_str(),
                _ => ".",
            };
            let Some(atoms) = leader_atoms(measure, tab, text) else {
                return Ok(());
            };
            let inherent = measure.widths(&atoms, root);
            for x in cycles(inherent) {
                write_group(
                    stream,
                    decorations,
                    state,
                    measure,
                    &atoms,
                    x,
                    baseline,
                    root,
                )?;
            }
        }
        LeaderPattern::Rule {
            style: rule,
            thickness,
        } => {
            let thickness = thickness
                .map_or(DECORATION_THICKNESS * size, |thickness| thickness.at(root))
                .max(0.0);
            if thickness <= 0.0 || to <= from {
                return Ok(());
            }
            let y = baseline - thickness * 0.5;
            let pieces: Vec<(f32, f32)> = match rule {
                RuleStyle::Solid => vec![(from, to - from)],
                RuleStyle::Dashed => cycles(DASH_CYCLE * thickness)
                    .into_iter()
                    .map(|x| (x, DASH_CYCLE * thickness * 0.5))
                    .collect(),
                RuleStyle::Dotted => cycles(DOT_CYCLE * thickness)
                    .into_iter()
                    .map(|x| (x, thickness))
                    .collect(),
            };
            decorations.push_str("q\n");
            if let Some([r, g, b]) = style.colour {
                let _ = writeln!(decorations, "{} rg", operands(&[r, g, b])?);
            } else {
                decorations.push_str(&measure.appearance.operators);
            }
            for (x, width) in pieces {
                let _ = writeln!(decorations, "{} re", operands(&[x, y, width, thickness])?);
            }
            decorations.push_str("f\nQ\n");
        }
    }
    Ok(())
}

/// A leader's characters as glyphs of the tab's own face, or of the `/DA`'s where that one lacks
/// one; `None` where neither draws them all, which leaves the room blank.
fn leader_atoms(measure: &Measure, tab: Atom, text: &str) -> Option<Vec<Atom>> {
    [tab.face, 0].into_iter().find_map(|face| {
        let held = measure.faces.get(face)?;
        let atoms: Option<Vec<Atom>> = text
            .chars()
            .map(|character| {
                held.face.code(character).map(|code| Atom {
                    face,
                    code,
                    space: character == ' ',
                    style: tab.style,
                    byte: None,
                    tab: 0,
                    radix: false,
                    kern: 0.0,
                    shift: 0.0,
                    kern_left: false,
                })
            })
            .collect();
        let atoms = atoms?;
        held.used.set(true);
        Some(atoms)
    })
}

/// Writes one group of glyphs of one face and one style at a position.
#[expect(
    clippy::too_many_arguments,
    reason = "the two streams, the state between groups, and the group's place are one call's \
              inputs; bundling them would name a struct used once"
)]
fn write_group(
    stream: &mut String,
    decorations: &mut String,
    state: &mut State,
    measure: &Measure,
    group: &[Atom],
    x: f32,
    baseline: f32,
    root: f32,
) -> Result<(), NonFinite> {
    let Some(first) = group.first().copied() else {
        return Ok(());
    };
    let (Some(style), Some(held)) = (measure.style(first.style), measure.faces.get(first.face))
    else {
        return Ok(());
    };
    let size = size_at(style, root);
    if state.font != Some((first.face, bits(size))) {
        let _ = writeln!(stream, "/{} {} Tf", held.name.escaped(), operands(&[size])?);
        state.font = Some((first.face, bits(size)));
    }
    let colour = colour_key(style.colour);
    if state.colour != Some(colour) {
        if let Some([r, g, b]) = style.colour {
            let _ = writeln!(stream, "{} rg", operands(&[r, g, b])?);
        } else {
            // The `/DA`'s own colour, by replaying its operators: they are what set it.
            stream.push_str(&measure.appearance.operators);
            state.spacing = None;
            state.scale = None;
        }
        state.colour = Some(colour);
    }
    let spacing = measure.character_spacing(first, root);
    if state.spacing != Some(bits(spacing)) {
        let _ = writeln!(stream, "{} Tc", operands(&[spacing])?);
        state.spacing = Some(bits(spacing));
    }
    let scale = measure.horizontal_scale(first) * 100.0;
    if state.scale != Some(bits(scale)) {
        let _ = writeln!(stream, "{} Tz", operands(&[scale])?);
        state.scale = Some(bits(scale));
    }
    let rise = style.rise.at(root);
    let _ = writeln!(
        stream,
        "1 0 0 {} Tm",
        operands(&[style.vertical_scale, x, baseline + rise])?
    );
    show_group(stream, group)?;

    // Chapter 27's underline and line through, in the run's own colour (page 1208).
    // not a repair: text whose markup states no decoration has none (page 1208).
    let TextDecoration {
        underline,
        line_through,
    } = style.decoration.unwrap_or_default();
    if underline == Underline::None && !line_through {
        return Ok(());
    }
    let thickness = DECORATION_THICKNESS * size;
    let mut spans: Vec<(f32, f32)> = Vec::new();
    let mut at = x;
    let mut open: Option<f32> = None;
    for atom in group {
        let width = measure.width(*atom, root);
        if atom.space && underline.by_word() {
            if let Some(from) = open.take() {
                spans.push((from, at));
            }
        } else if open.is_none() {
            open = Some(at);
        }
        at += width;
    }
    if let Some(from) = open {
        spans.push((from, at));
    }
    let whole = (x, at);
    decorations.push_str("q\n");
    if let Some([r, g, b]) = style.colour {
        let _ = writeln!(decorations, "{} rg", operands(&[r, g, b])?);
    } else {
        decorations.push_str(&measure.appearance.operators);
    }
    let base = baseline + rise;
    for line in 0..underline.lines() {
        let depth = UNDERLINE_BELOW + SECOND_UNDERLINE_BELOW * f32::from(line);
        let y = depth.mul_add(-size, base) - thickness;
        let parts = if underline.by_word() {
            spans.clone()
        } else {
            vec![whole]
        };
        for (from, to) in parts {
            let _ = writeln!(
                decorations,
                "{} re",
                operands(&[from, y, to - from, thickness])?
            );
        }
    }
    if line_through {
        let y = LINE_THROUGH_ABOVE.mul_add(size, base);
        let _ = writeln!(
            decorations,
            "{} re",
            operands(&[whole.0, y, whole.1 - whole.0, thickness])?
        );
    }
    decorations.push_str("f\nQ\n");
    Ok(())
}

/// A group's codes, as `Tj` where nothing kerns them and as `TJ` with the adjustments where
/// pair kerning does.
fn show_group(stream: &mut String, group: &[Atom]) -> Result<(), NonFinite> {
    let placed: Vec<Placed> = group.iter().map(|atom| atom.placed()).collect();
    if group
        .iter()
        .any(|atom| atom.kern != 0.0 || atom.shift != 0.0)
    {
        variable_text::show_adjusted(stream, &placed, &adjustments(group))?;
    } else {
        variable_text::show(stream, &placed);
    }
    Ok(())
}

/// The `TJ` number before each displayed glyph of a group, which pair kerning puts there:
/// §9.4.3's adjustment is "expressed in thousandths of a unit of text space" and is subtracted
/// from the position, so a glyph moved right by an em has −1000 before it.
///
/// A glyph's kerned room stands after it as it is displayed, or before it where it reads right
/// to left ([`Atom::kern_left`]); its placement moves it alone, so what it adds before it is
/// taken back after. The room after a group's last glyph is the next group's start, which the
/// line's edges already hold; the room before a first glyph read right to left is inside its own
/// box, so it is written before it.
fn adjustments(group: &[Atom]) -> Vec<f32> {
    let mut out = Vec::with_capacity(group.len());
    let mut owed = 0.0_f32;
    for atom in group {
        let before = if atom.kern_left { atom.kern } else { 0.0 };
        out.push(-1000.0 * (owed + before + atom.shift));
        owed = -atom.shift + if atom.kern_left { 0.0 } else { atom.kern };
    }
    out
}

/// The style of text nothing styles: the `/DA`'s face, in that face's own weight and posture.
///
/// A rich text string that states no `font-weight` sets its text in the face the field's `/DA`
/// names, bold where that face is bold — so the root of the cascade is read from the face, and a
/// span asking for `font-weight:normal` under a bold `/DA` reaches the regular one.
pub(crate) fn root_style(
    document: &Document,
    resources: &Dictionary,
    default_appearance: &[u8],
) -> Character {
    let mut root = Character::root();
    if let Some(name) = DefaultAppearance::parse(default_appearance).font {
        let (dict, _) = variable_text::resolve_font(document, resources, &name);
        let (_, bold, italic, stretch) = family_of(document, &dict);
        root.weight = if bold { 700 } else { 400 };
        root.italic = italic;
        root.stretch = stretch;
    }
    root
}

/// A rich text string's first style as a `/DA` the one-style layout reads, with the face it
/// names where this program chose it.
pub(crate) struct OneStyle {
    /// The `/DA`'s own operators, then the face, size and colour of the string's first run.
    pub(crate) default_appearance: Vec<u8>,
    /// The face, where it is not one `/DR` holds under that name.
    pub(crate) font: Option<(Name, Dictionary)>,
    /// The first paragraph's alignment, where the string states one.
    pub(crate) quadding: Option<Quadding>,
}

/// The one-style form of a string: what a string none of whose run faces draws a character, in a
/// face this program chose, is laid out with — the plain layout reaches a machine face for it
/// (ADR 1414) and the runs' faces do not.
///
/// # Errors
///
/// What [`lay_out`] refuses for the `/DA` itself.
pub(crate) fn one_style(document: &Document, request: &Request) -> Result<OneStyle, Owed> {
    let appearance = DefaultAppearance::parse(request.default_appearance);
    let Some(base_name) = appearance.font.clone() else {
        return Err(Owed::NoFont);
    };
    let characters = request.rich.text();
    let reserve = request
        .reserve
        .map(|reserve| (reserve, characters.as_str()));
    let mut faces = Faces::new(document, request.resources, &base_name, reserve)?;
    let first = request.rich.paragraphs.first();
    let style = first
        .and_then(|paragraph| {
            paragraph.pieces.iter().find_map(|piece| match piece {
                Piece::Text(_, style) => Some(style.clone()),
                Piece::Break | Piece::Tab(_) | Piece::Embed(_) => None,
            })
        })
        .or_else(|| first.map(|paragraph| paragraph.strut.clone()))
        // not a repair: the paragraph's own first style or this program's root style, and a face
        //   index of its own list, not values the file states.
        .unwrap_or_else(Character::root);
    let index = faces.path(&style).first().copied().unwrap_or_default();
    let mut default_appearance = request.default_appearance.to_vec();
    let mut font = None;
    if let Some(held) = faces.get(index) {
        // A `Tf` stating no size is auto-sized as zero is, and logged by `size_read` as
        // `FIELD_ENTRY_UNUSABLE`.
        let stated = appearance.size_read(document);
        let auto = stated.is_none_or(|size| size <= 0.0);
        let size = if auto && style.size.points.abs() < f32::EPSILON {
            0.0
        } else {
            style.size.at(stated.unwrap_or_default()).max(0.0)
        };
        let _ = write!(
            ByteWriter(&mut default_appearance),
            " /{} {} Tf",
            held.name.escaped(),
            operands(&[size])?
        );
        if let Some([r, g, b]) = style.colour {
            let _ = write!(
                ByteWriter(&mut default_appearance),
                " {} rg",
                operands(&[r, g, b])?
            );
        }
        if index != 0 && held.invented {
            font = Some((held.name.clone(), held.face.dict.clone()));
        }
    }
    let quadding = first
        .and_then(|paragraph| paragraph.block.align)
        .map(|align| match align {
            Align::Centre => Quadding::Centred,
            Align::Right => Quadding::Right,
            Align::Left | Align::Justify | Align::JustifyAll => Quadding::Left,
        });
    Ok(OneStyle {
        default_appearance,
        font,
        quadding,
    })
}

/// What a host asked, answered from the lines as they were placed.
#[derive(Default)]
struct Answers {
    caret: Option<Caret>,
    offset: Option<usize>,
    selection: Vec<[f32; 8]>,
    glyphs: Vec<Glyph>,
}

/// How the bytes of a rich text string's characters ([`RichText::text`]) meet the bytes of the
/// value a host edits.
///
/// The two state the same words — ADR 1635 draws a rich text string only where they do — and
/// differ only in white space: chapter 27 compresses a run of it to one space and keeps none at a
/// paragraph's ends (page 1194), and a paragraph is one carriage return where the value may spell
/// a line end as two characters. So the characters that are not white space correspond one to
/// one, in order, and a run of white space in one is the run between the same two characters in
/// the other. Where the two are one text, as for a value a person is typing, this is the identity.
struct Alignment {
    /// For each byte of the characters, and their end, the value's byte.
    to_value: Vec<usize>,
    /// For each byte of the value, and its end, the characters' byte.
    to_rich: Vec<usize>,
}

impl Alignment {
    fn of(rich: &str, value: &str) -> Self {
        let mut to_value = vec![value.len(); rich.len().saturating_add(1)];
        let mut to_rich = vec![rich.len(); value.len().saturating_add(1)];
        let letters: Vec<(usize, char)> = rich.char_indices().collect();
        let stated: Vec<(usize, char)> = value.char_indices().collect();
        let byte = |at: usize| stated.get(at).map_or(value.len(), |(byte, _)| *byte);
        let white = |at: usize| {
            stated
                .get(at)
                .is_some_and(|(_, letter)| letter.is_whitespace())
        };
        let fill = |map: &mut Vec<usize>, range: std::ops::Range<usize>, to: usize| {
            // not a repair: a range of this program's own map, not a value the file states.
            for slot in map.get_mut(range).unwrap_or_default() {
                *slot = to;
            }
        };
        let mut next = 0_usize;
        for (index, &(at, letter)) in letters.iter().enumerate() {
            let ends = at.saturating_add(letter.len_utf8());
            let from = byte(next);
            if letter.is_whitespace() {
                fill(&mut to_value, at..ends, from);
                let more = letters
                    .get(index.saturating_add(1))
                    .is_some_and(|(_, after)| after.is_whitespace());
                if more {
                    // One of several the string keeps: one of the value's, a CR LF being one.
                    let pair = stated.get(next).is_some_and(|(_, first)| *first == '\r')
                        && stated
                            .get(next.saturating_add(1))
                            .is_some_and(|(_, second)| *second == '\n');
                    if white(next) {
                        next = next.saturating_add(if pair { 2 } else { 1 });
                    }
                } else {
                    while white(next) {
                        next = next.saturating_add(1);
                    }
                }
                fill(&mut to_rich, from..byte(next), at);
            } else {
                while white(next) {
                    next = next.saturating_add(1);
                }
                fill(&mut to_rich, from..byte(next), at);
                let here = byte(next);
                fill(&mut to_value, at..ends, here);
                if next < stated.len() {
                    next = next.saturating_add(1);
                    fill(&mut to_rich, here..byte(next), at);
                }
            }
        }
        let rest = byte(next);
        fill(
            &mut to_rich,
            rest..value.len().saturating_add(1),
            rich.len(),
        );
        Self { to_value, to_rich }
    }

    /// The value's byte for a byte of the characters.
    fn value(&self, rich: usize) -> usize {
        self.to_value
            .get(rich)
            .or_else(|| self.to_value.last())
            .copied()
            // not a repair: an index of this program's own position map, clamped to its last
            //   entry, not a value the file states.
            .unwrap_or_default()
    }

    /// The characters' byte for a byte of the value.
    fn rich(&self, value: usize) -> usize {
        self.to_rich
            .get(value)
            .or_else(|| self.to_rich.last())
            .copied()
            // not a repair: an index of this program's own position map, clamped to its last
            //   entry, not a value the file states.
            .unwrap_or_default()
    }
}

/// The caret, the point, the range and the glyphs a host asked about, from the placed lines.
///
/// **None of this is ISO 32000-2's**, as none of the plain layout's answers is (ADRs 0211, 0225);
/// what makes them right is that they are read off the lines the stream was written from — the
/// same edges, the same baselines, the same order — so a caret stands where the next glyph of
/// *this* layout goes, in its own run's face and size. The conventions are the plain layout's:
/// a caret on the first line whose end the offset reaches, between the line's descent and ascent;
/// a point nearest a line vertically and then a boundary along it; a range as one box per run of
/// the line it covers; and on a comb, cells in place of advances (ADR 1649).
fn answer(plan: &Plan, request: &Request, alignment: &Alignment) -> Answers {
    let asked = request.asked;
    // Each line's glyph bytes in logical order, so a boundary is a count of glyphs before a byte.
    // A tab stands at the byte of the run it advances to and counts as before it, so a caret at
    // that run's first byte stands past the tab, where the run is drawn.
    let logical: Vec<Vec<Stood>> = plan
        .lines
        .iter()
        .map(|line| {
            let mut bytes = vec![
                Stood {
                    byte: line.span.0,
                    tab: false
                };
                line.atoms.len()
            ];
            for (shown_at, index) in line.order.visual.iter().enumerate() {
                if let (Some(slot), Some(atom)) = (bytes.get_mut(*index), line.atoms.get(shown_at))
                {
                    *slot = Stood {
                        // not a repair: a byte offset of this program's own atoms, not a value the
                        //   file states.
                        byte: atom.byte.unwrap_or(line.span.0),
                        tab: atom.tab > 0,
                    };
                }
            }
            bytes
        })
        .collect();
    let lines: Vec<(&Line, &[Stood])> = plan
        .lines
        .iter()
        .zip(logical.iter().map(Vec::as_slice))
        .collect();
    let mut out = Answers {
        caret: asked
            .caret
            .and_then(|caret| caret_at(&lines, alignment.rich(caret))),
        offset: asked
            .point
            .and_then(|point| byte_at(&lines, point))
            .map(|byte| alignment.value(byte)),
        ..Answers::default()
    };
    if let Some((from, to)) = asked.selection {
        let (from, to) = (alignment.rich(from), alignment.rich(to));
        for (line, bytes) in &lines {
            let (bottom, top) = (line.baseline + line.descent, line.baseline + line.ascent);
            for (first, last) in line.order.runs(before(bytes, from)..before(bytes, to)) {
                let (x0, x1) = (edge(line, first), edge(line, last));
                if x1 > x0 {
                    out.selection
                        .push([x0, top, x1, top, x1, bottom, x0, bottom]);
                }
            }
        }
    }
    if asked.glyphs {
        for (index, (line, bytes)) in lines.iter().enumerate() {
            let (bottom, top) = (line.baseline + line.descent, line.baseline + line.ascent);
            for (shown_at, at) in line.order.visual.iter().enumerate() {
                if line.atoms.get(shown_at).is_some_and(|atom| atom.tab > 0) {
                    continue;
                }
                let start = bytes.get(*at).map_or(line.span.0, |stood| stood.byte);
                let end = bytes
                    .get(at.saturating_add(1))
                    .map_or(line.span.1, |stood| stood.byte);
                let (x0, x1) = (edge(line, shown_at), edge(line, shown_at.saturating_add(1)));
                out.glyphs.push(Glyph {
                    line: index,
                    bytes: alignment.value(start)..alignment.value(end),
                    quad: [x0, top, x1, top, x1, bottom, x0, bottom],
                });
            }
        }
    }
    out
}

/// Where in the string's characters a placed glyph or tab stands.
#[derive(Debug, Clone, Copy)]
struct Stood {
    byte: usize,
    /// A tab stands at the byte of the run it advances to and counts as before it, so a caret at
    /// that run's first byte stands past the tab, where the run is drawn.
    tab: bool,
}

/// How many of a line's glyphs and tabs, in logical order, stand before a byte.
fn before(bytes: &[Stood], at: usize) -> usize {
    bytes
        .iter()
        .filter(|stood| stood.byte < at || (stood.tab && stood.byte <= at))
        .count()
}

/// The `shown`-th boundary of a line from its left, clamped to its last.
fn edge(line: &Line, shown: usize) -> f32 {
    line.edges
        .get(shown)
        .or_else(|| line.edges.last())
        .copied()
        // not a repair: an edge of a line this program laid out, not a value the file states.
        .unwrap_or(line.x)
}

/// Where a caret at a byte of the characters stands: on the first line whose end it reaches.
fn caret_at(lines: &[(&Line, &[Stood])], at: usize) -> Option<Caret> {
    let found = lines
        .iter()
        .find(|(line, _)| line.span.0 <= at && at <= line.span.1)
        .or_else(|| lines.last())?;
    let (line, bytes) = found;
    let x = edge(line, line.order.visual_boundary(before(bytes, at)));
    Some(Caret {
        from: [x, line.baseline + line.descent],
        to: [x, line.baseline + line.ascent],
    })
}

/// The byte of the characters a point is nearest: the nearest line vertically, then the nearest
/// boundary along it.
fn byte_at(lines: &[(&Line, &[Stood])], [px, py]: [f32; 2]) -> Option<usize> {
    let mut nearest: Option<(f32, f32, usize)> = None;
    for (line, bytes) in lines {
        let (bottom, top) = (line.baseline + line.descent, line.baseline + line.ascent);
        let dy = if py < bottom {
            bottom - py
        } else if py > top {
            py - top
        } else {
            0.0
        };
        let mut best = (f32::INFINITY, 0_usize);
        for (shown, x) in line.edges.iter().enumerate() {
            let distance = (px - x).abs();
            if distance < best.0 {
                best = (distance, shown);
            }
        }
        let at = line.order.logical_boundary(best.1);
        let byte = bytes.get(at).map_or(line.span.1, |stood| stood.byte);
        if nearest
            .is_none_or(|(best_y, best_x, _)| dy < best_y || (dy <= best_y && best.0 < best_x))
        {
            nearest = Some((dy, best.0, byte));
        }
    }
    nearest.map(|(_, _, byte)| byte)
}

/// `fmt::Write` onto a byte buffer, for the `/DA` string [`one_style`] extends.
struct ByteWriter<'a>(&'a mut Vec<u8>);

impl std::fmt::Write for ByteWriter<'_> {
    fn write_str(&mut self, text: &str) -> std::fmt::Result {
        self.0.extend_from_slice(text.as_bytes());
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{Alignment, Atom, adjustments};

    fn kerned(kern: f32, shift: f32, kern_left: bool) -> Atom {
        Atom {
            tab: 0,
            kern,
            shift,
            kern_left,
            ..Atom::tab(0, (0, 0), 0)
        }
    }

    /// A glyph's kerned room is written after it where it reads left to right and before it where
    /// it reads right to left, and a placement moves one glyph and is taken back after it
    /// (ADR 1682): the numbers are §9.4.3's thousandths, subtracted from the position.
    #[test]
    fn a_pair_adjustment_stands_on_the_side_the_glyph_reads_toward() {
        let left_to_right = [kerned(-0.1, 0.0, false), kerned(0.0, 0.0, false)];
        assert_eq!(adjustments(&left_to_right), [0.0, 100.0]);
        // Read right to left, each glyph's room stands on its left, so it is written before it —
        // the first glyph's too, which moves it within the box its kerned advance gives it.
        let right_to_left = [kerned(-0.2, 0.0, true), kerned(-0.1, 0.0, true)];
        assert_eq!(adjustments(&right_to_left), [200.0, 100.0]);
        let placed = [
            kerned(0.0, 0.0, false),
            kerned(0.0, 0.05, false),
            kerned(0.0, 0.0, false),
        ];
        assert_eq!(adjustments(&placed), [0.0, -50.0, 50.0]);
    }

    /// The same text is the identity, both ways.
    #[test]
    fn one_text_aligns_with_itself() {
        let alignment = Alignment::of("ab c", "ab c");
        for at in 0..=4 {
            assert_eq!(alignment.value(at), at);
            assert_eq!(alignment.rich(at), at);
        }
    }

    /// A run of the value's white space the string compresses to one space, and a CR LF the
    /// string spells as one carriage return, each meet at their ends (chapter 27, page 1194).
    #[test]
    fn compressed_white_space_meets_at_its_ends() {
        let alignment = Alignment::of("a b\rc", " a   b\r\nc");
        assert_eq!(alignment.value(0), 1, "a");
        assert_eq!(alignment.value(1), 2, "the space");
        assert_eq!(alignment.value(2), 5, "b");
        assert_eq!(alignment.value(4), 8, "c");
        assert_eq!(alignment.value(5), 9, "the end");
        assert_eq!(alignment.rich(5), 2, "b's own byte");
        assert_eq!(alignment.rich(3), 1, "inside the run is the space");
        assert_eq!(alignment.rich(8), 4, "c");
        assert_eq!(alignment.rich(9), 5, "the end");
    }

    /// Spaces the string keeps (`xfa-spacerun:yes`) are the value's one for one, and a line end
    /// between two kept breaks is one of the value's.
    #[test]
    fn kept_white_space_meets_one_for_one() {
        let alignment = Alignment::of("a  b\r\rc", "a  b\r\n\r\nc");
        assert_eq!(alignment.value(2), 2);
        assert_eq!(alignment.value(3), 3);
        assert_eq!(alignment.value(4), 4);
        assert_eq!(alignment.value(5), 6);
        assert_eq!(alignment.value(6), 8);
    }
}
