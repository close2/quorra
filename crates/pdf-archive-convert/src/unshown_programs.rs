//! A damaged font program no page shows text with, removed from the descriptor that names it.
//!
//! ISO 32000-2 §9.3.1 lets a content stream select a font with `Tf` and show nothing in it, and a
//! resource dictionary name one no stream selects. Where the program such a font embeds is held by
//! a stream whose data decodes only in part (§7.4), the file holds the front of a program and not
//! the program (ADR 2619): the format requirements — [`super::sfnt_format`],
//! [`super::compact_layout`], [`super::type1_format`] — fail at it, section 5.1's repair log
//! records it, and nothing any of those rows writes answers it, because what the rest of the
//! program held no byte of the file states.
//!
//! ISO 19005-2 section 6.2.11.4.1 and ISO 19005-4 section 6.2.10.4.1 ask for the programs of the
//! fonts *used for rendering*, and this font is not one. So the entry naming the program
//! (`/FontFile`, `/FontFile2` or `/FontFile3`) leaves the font descriptor, at the loss
//! `unshown-damaged-program` (`doc/questions/A2637`, ADR 9815). The font dictionary, its widths and
//! encoding, the rest of the descriptor and every content stream stay as they are, and the program
//! is not written because nothing in the output names it.
//!
//! **Only where the survey can say that nothing shows it.** A font that showed one string in any
//! text rendering mode keeps its program here, and so does every font sharing that program; a
//! survey that stopped short says nothing about what it did not reach, and removes nothing.
//!
//! **Not where a field's text waits for it.** §12.7.4.3 has a processor draw a field's value in the
//! font its default appearance `/DA` names in the form's `/DR`, whenever the value changes. No
//! content stream selects such a font before that, so its program has the answer it had.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use pdf_archive::survey::SelectedFont;
use pdf_archive::{Examination, Reach, Target};
use pdf_syntax::object::{Dictionary, Name, Object, ObjectId};
use pdf_syntax::{Document, Lexer, Token, repair};

/// The descriptor keys that name an embedded program (ISO 32000-2 §9.8.1, Table 120).
const PROGRAM_KEYS: [&str; 3] = ["FontFile", "FontFile2", "FontFile3"];

/// The requirements that hold a program to its format, each of which fails at the front of one.
const FORMAT_ROWS: [&str; 3] = [
    super::sfnt_format::ROW,
    super::compact_layout::ROW,
    super::type1_format::ROW,
];

/// One damaged font program removed, as the report and the file's history name it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnshownProgramRemoved {
    /// The program stream, by object number.
    pub object: u32,
    /// Its generation.
    pub generation: u16,
    /// The font dictionaries that embed it, each by object number and generation; empty where the
    /// font is written directly inside a resource dictionary.
    pub fonts: Vec<(u32, u16)>,
    /// The filter stage that reported the damage, by the name the stream states it under.
    pub stage: String,
    /// What that stage reported, in a few words.
    pub damage: &'static str,
    /// How many bytes the stream's data decoded to before the damage; 0 where it decoded to none.
    pub decoded: usize,
}

impl UnshownProgramRemoved {
    /// The report's and the history's sentence for this program.
    #[must_use]
    pub fn sentence(&self) -> String {
        let mut fonts = String::new();
        for (index, (object, generation)) in self.fonts.iter().enumerate() {
            let lead = if index == 0 { " of the font " } else { ", " };
            let _ = write!(fonts, "{lead}{object} {generation}");
        }
        format!(
            "the font program object {} {}{fonts}, which no page shows text with, is removed: its \
             {} stage stops after {} decoded bytes, {} (unshown-damaged-program)",
            self.object, self.generation, self.stage, self.decoded, self.damage
        )
    }
}

/// The damaged programs no page shows text with, by the stream each is.
#[derive(Debug, Default)]
pub(super) struct Unshown {
    /// Each program, with what the report says of it.
    programs: BTreeMap<ObjectId, UnshownProgramRemoved>,
    /// The programs that leave the file with a page kept as a picture.
    gone: BTreeSet<ObjectId>,
}

impl Unshown {
    /// Whether every place `judgement` failed is a program that leaves the file with a page kept as
    /// a picture, with the list whole.
    pub(super) fn all_gone(&self, judgement: &pdf_archive::report::Judgement) -> bool {
        let pdf_archive::report::Outcome::Failed { places, total } = &judgement.outcome else {
            return false;
        };
        FORMAT_ROWS.contains(&judgement.id)
            && !places.is_empty()
            && places.len() == *total
            && places.iter().all(|finding| {
                finding
                    .place
                    .object
                    .is_some_and(|program| self.gone.contains(&program))
            })
    }

    /// Whether the program `id` is removed.
    pub(super) fn contains(&self, id: ObjectId) -> bool {
        self.programs.contains_key(&id)
    }

    /// Whether none is.
    pub(super) fn is_empty(&self) -> bool {
        self.programs.is_empty()
    }

    /// What the report names, one entry per program.
    pub(super) fn removed(&self) -> Vec<UnshownProgramRemoved> {
        self.programs.values().cloned().collect()
    }

    /// The `xmpMM:History` parameters naming every program removed, with the clauses that ask for
    /// it (ADR 9278); `None` where none is.
    pub(super) fn history(&self, target: Target) -> Option<String> {
        let clauses = match target {
            Target::Four(_) => "ISO 19005-4 sections 6.2.10.2 and 6.2.10.4.1",
            Target::Two(_) => "ISO 19005-2 sections 6.2.11.2 and 6.2.11.4.1",
        };
        (!self.is_empty()).then(|| {
            let sentences: Vec<String> = self
                .programs
                .values()
                .map(UnshownProgramRemoved::sentence)
                .collect();
            format!("{clauses}: {}", sentences.join("; "))
        })
    }

    /// `dictionary` without the entries that name a removed program, at whatever depth its direct
    /// values hold a descriptor, and how many went; `None` where it names none.
    ///
    /// The depth is the parser's own bound on nested direct objects.
    pub(super) fn taken_from(&self, dictionary: &Dictionary) -> Option<(Dictionary, usize)> {
        let mut removed = 0_usize;
        let edited = self.edited(dictionary, &mut removed);
        (removed > 0).then_some((edited, removed))
    }

    fn edited(&self, dictionary: &Dictionary, removed: &mut usize) -> Dictionary {
        let mut out = dictionary.clone();
        for key in PROGRAM_KEYS {
            if let Some(Object::Reference(id)) = dictionary.get(key)
                && self.contains(*id)
            {
                out.remove(key);
                *removed = removed.saturating_add(1);
            }
        }
        for (key, value) in dictionary.iter() {
            let before = *removed;
            let edited = self.edited_value(value, removed);
            if *removed > before {
                out.insert(key.clone(), edited);
            }
        }
        out
    }

    fn edited_value(&self, value: &Object, removed: &mut usize) -> Object {
        match value {
            Object::Dictionary(inner) => Object::Dictionary(self.edited(inner, removed)),
            Object::Array(items) => Object::Array(
                items
                    .iter()
                    .map(|item| self.edited_value(item, removed))
                    .collect(),
            ),
            other => other.clone(),
        }
    }
}

/// The damaged programs no page shows text with that a failed requirement asks about: every one
/// the output would carry where section 5.1's repair log failed the file, and otherwise those the
/// format requirements name.
///
/// The survey and the object walk are made only where a stream's data was logged as damaged, so a
/// file whose streams decode whole costs a look at its log.
///
/// A program the output reaches only through a page kept as a picture leaves with that page's
/// `/Resources`, so nothing is taken out of a descriptor and it is no loss of this kind.
pub(super) fn found(
    document: &Document,
    input: &pdf_archive::Report,
    target: Target,
    photographed: Option<&super::fonts::Substitutes>,
) -> Unshown {
    let damaged = document.repairs().iter().any(|logged| {
        [
            repair::STREAM_DATA_DAMAGED.name,
            repair::STREAM_DATA_UNDECODABLE.name,
        ]
        .contains(&logged.class.name)
    });
    if !damaged {
        return Unshown::default();
    }
    let by_the_log = input
        .failures()
        .any(|judgement| judgement.id == pdf_archive::repairs::BASE_STANDARD);
    // not a repair: a list of failures cut short is refused by each row that reads it, so what it
    // does name is not acted on here.
    let named = super::sites::objects_named(input, &FORMAT_ROWS)
        .map_or_else(|_| BTreeSet::new(), |(named, _)| named);
    if !by_the_log && named.is_empty() {
        return Unshown::default();
    }
    let examination = Examination::new(document, target);
    let survey = examination.survey();
    if survey.stopped_short() || survey.content_unread() {
        return Unshown::default();
    }
    let shown: BTreeSet<ObjectId> = survey
        .fonts()
        .filter(|used| !shows_nothing(used))
        .flat_map(|used| programs_of(document, &used.dict))
        .collect();
    let awaited = awaited_by_a_field(document, examination.objects());
    let reach = Reach::of(&examination);
    let mut candidates: BTreeMap<ObjectId, Vec<(u32, u16)>> = BTreeMap::new();
    for (id, object) in examination.objects() {
        if !reach.reaches(*id) {
            continue;
        }
        if let Some(dictionary) = object.as_dict() {
            for program in programs_named(dictionary) {
                candidates.entry(program).or_default();
            }
            for program in programs_of_font(document, dictionary) {
                candidates
                    .entry(program)
                    .or_default()
                    .push((id.number, id.generation));
            }
        }
    }
    let mut out = Unshown {
        gone: photographed.map_or_default(|photographed| {
            super::fonts::taken_away(document, photographed, candidates.keys().copied())
        }),
        ..Unshown::default()
    };
    for (program, fonts) in candidates {
        if shown.contains(&program)
            || awaited.contains(&program)
            || out.gone.contains(&program)
            || !(by_the_log || named.contains(&program))
        {
            continue;
        }
        let Object::Stream(stream) = document.get(program) else {
            continue;
        };
        if pdf_archive::program_stream_stopping_short(document, &stream).is_none() {
            continue;
        }
        let (stage, damage) = super::base_standard::stage_of_the_cut(document, &stream);
        out.programs.insert(
            program,
            UnshownProgramRemoved {
                object: program.number,
                generation: program.generation,
                fonts,
                stage,
                damage,
                // not a repair: a stream no stage decodes hands over no byte, which is the count.
                decoded: document
                    .decoded_stream_data(&stream)
                    .map_or(0, |data| data.len()),
            },
        );
    }
    out
}

/// The programs of the fonts a variable text field's appearance may be drawn in: every font of the
/// interactive form's default resources (ISO 32000-2 §12.7.3, Table 224's `/DR`), and every font a
/// resource dictionary files under a name some `/DA` string states (§12.7.4.3).
///
/// Every name of a `/DA` is taken and not the operand of its `Tf` alone, so a string this cannot
/// read as §12.7.4.3 asks keeps a program rather than losing one.
fn awaited_by_a_field(document: &Document, objects: &[(ObjectId, Object)]) -> BTreeSet<ObjectId> {
    let mut awaited = BTreeSet::new();
    let mut names: BTreeSet<Name> = BTreeSet::new();
    if let Ok(catalog) = document.catalog()
        && let Some(form) = document.get_key(&catalog, "AcroForm").as_dict()
        && let Some(defaults) = document.get_key(form, "DR").as_dict()
        && let Some(fonts) = document.get_key(defaults, "Font").as_dict()
    {
        for (_, font) in fonts.iter() {
            if let Some(font) = document.resolve(font).as_dict() {
                awaited.extend(programs_of(document, font));
            }
        }
    }
    let every = || {
        objects
            .iter()
            .filter_map(|(_, object)| object.as_dict())
            .flat_map(with_its_direct_dictionaries)
    };
    for dictionary in every() {
        if let Object::String(stated) = document.get_key(dictionary, "DA") {
            names.extend(names_in(&stated));
        }
    }
    if names.is_empty() {
        return awaited;
    }
    for dictionary in every() {
        if let Some(fonts) = document.get_key(dictionary, "Font").as_dict() {
            for (_, font) in fonts.iter().filter(|(name, _)| names.contains(*name)) {
                if let Some(font) = document.resolve(font).as_dict() {
                    awaited.extend(programs_of(document, font));
                }
            }
        }
    }
    awaited
}

/// Every name a default appearance string states.
fn names_in(appearance: &[u8]) -> Vec<Name> {
    let mut lexer = Lexer::new(appearance);
    let mut names = Vec::new();
    while let Some(token) = lexer.next_token() {
        if let Token::Name(name) = token {
            names.push(Name::new(name));
        }
    }
    names
}

/// `dictionary` and every dictionary written directly inside it, at whatever depth.
fn with_its_direct_dictionaries(dictionary: &Dictionary) -> Vec<&Dictionary> {
    let mut found = vec![dictionary];
    let mut pending: Vec<&Object> = dictionary.iter().map(|(_, value)| value).collect();
    while let Some(value) = pending.pop() {
        match value {
            Object::Dictionary(inner) => {
                found.push(inner);
                pending.extend(inner.iter().map(|(_, value)| value));
            }
            Object::Array(items) => pending.extend(items.iter()),
            _ => {}
        }
    }
    found
}

/// Whether the content streams selected `used` and showed no string in it, in any text rendering
/// mode, with every string they showed kept.
fn shows_nothing(used: &SelectedFont) -> bool {
    !used.rendered && used.shown.is_empty() && used.shown_complete
}

/// The programs a font a content stream selected embeds: its own, or a Type 0 font's descendant's
/// (ISO 32000-2 §9.7.6.1, Table 119's `/DescendantFonts`).
fn programs_of(document: &Document, font: &Dictionary) -> Vec<ObjectId> {
    let mut programs = programs_of_font(document, font);
    if let Object::Array(descendants) = document.get_key(font, "DescendantFonts") {
        for descendant in descendants.iter() {
            if let Some(descendant) = document.resolve(descendant).as_dict() {
                programs.extend(programs_of_font(document, descendant));
            }
        }
    }
    programs
}

/// The programs the descriptor of `font` names.
fn programs_of_font(document: &Document, font: &Dictionary) -> Vec<ObjectId> {
    document
        .get_key(font, "FontDescriptor")
        .as_dict()
        .map_or_else(Vec::new, |descriptor| named_in(descriptor).collect())
}

/// The programs `dictionary` names, at whatever depth its direct values hold a descriptor.
fn programs_named(dictionary: &Dictionary) -> Vec<ObjectId> {
    with_its_direct_dictionaries(dictionary)
        .into_iter()
        .flat_map(named_in)
        .collect()
}

/// The programs one dictionary's own entries name.
fn named_in(dictionary: &Dictionary) -> impl Iterator<Item = ObjectId> + '_ {
    PROGRAM_KEYS
        .into_iter()
        .filter_map(|key| dictionary.get(key).and_then(Object::as_reference))
}
