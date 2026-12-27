//! The colour spaces a page's `cs` and `CS` operators name, each read once for as long as nothing it
//! was read from has changed (ADR 10123).
//!
//! # Why this exists, with the count
//!
//! ISO 32000-2 §8.6.8 has `cs` name an entry of the resource dictionary's `/ColorSpace` table, and
//! reading that entry is not free: a `Separation`'s tint transform is a function whose samples are
//! unpacked or whose program is compiled, an `Indexed` space's table is converted to numbers, and
//! each allocates. A producer that sets the colour of every object names one space thousands of
//! times. `turn_path`'s `named_space_kinstructions` counts a page of 4 000 such operators.
//!
//! What it costs a reader of `set_colour_space` is this file: one more place a space can come from.
//!
//! # What an answer is a function of, and so what the key is
//!
//! `ColourSpace::parse_under` reads a name against three things, and an answer is given again only
//! where all three are the same ones:
//!
//! - **The resource dictionary**, by its own map and not by what it holds
//!   ([`Dictionary::is_the_same_map`]). Never the name alone: two forms may give one name to two
//!   spaces (§7.8.3), and a space's base or a `/DefaultRGB` is a name looked up in the same
//!   dictionary, so not even the object the entry states decides the answer. The dictionary is held
//!   beside its answers, so no other map can come to sit at its address, and a map is never written
//!   while a second handle holds it (ADR 4413).
//! - **The name.**
//! - **What the space is read under** ([`Under`]): the output intent, the `ICCBased` CMYK group
//!   around it, the meaning of `DeviceGray` and §10.8.3's simulation. The two profiles are compared
//!   by allocation, because `DeviceCmykReadings` asks afterwards whether a selected space *is* one of
//!   those allocations.
//!
//! **What was said of a space is held with it** and said again at each `cs`: the report is a set, so
//! the page says it once, and a run whose report the page took back leaves the next one the same news
//! (ADR 10476). A space that could not be read at all is not held.
//!
//! **What the page's output intent decides of a space an image or a shading states** is held beside it
//! ([`NamedSpaces::of_the_intent`]): it is asked at each place one is drawn, and asking reads the space
//! (ADR 10523).
//!
//! **It lives one interpretation**, never an open document's: `pdf_colour::function::watching`'s
//! scope finds the faults of the functions *parsed inside it*, so a function handed on to another
//! interpretation would meet §7.10.5.3's errors in silence.

use std::collections::BTreeMap;
use std::sync::Arc;

use pdf_syntax::{Dictionary, Name, Object};

use crate::colour::{ColourSpace, GreyReading, Separations};
use crate::icc::Profile;
use crate::refusal::Told;

/// How many resource dictionaries have answers held. A page draws under its own dictionary and those
/// of its forms, and the search is one address compared per dictionary.
const DICTIONARIES: usize = 32;

/// What the held spaces may weigh together, in bytes. One sampled tint transform may hold 32 MiB
/// (`pdf_colour::function::MAX_HELD_VALUES`) and a file may name it under any number of names, each
/// read into samples of its own; a producer's own table of a few thousand entries is a few tens of
/// kibibytes.
const HELD_BYTES: usize = 32 * 1024 * 1024;

/// For how many `/ColorSpace` entries of one resource dictionary's images and shadings what the output
/// intent decides is held, each a handle on a value the document holds. Past it the oldest goes.
const ENTRIES: usize = 64;

/// A named space as `cs` selects it.
#[derive(Debug, Clone)]
pub(super) struct NamedSpace {
    /// The space the name was read as.
    pub(super) space: ColourSpace,
    /// §8.6.8's initial colour for the family the name selects, which is not always the space's own
    /// ([`ColourSpace::initial_colour_of`]).
    pub(super) initial: Vec<f32>,
    /// What reading it had to say to the page, shared with each `cs` that names it again; `None` where
    /// it had nothing to say, as of every sound space, so that such a `cs` copies no list.
    pub(super) told: Option<Arc<[Told]>>,
}

impl NamedSpace {
    /// What holding it costs, its own size included.
    fn bytes(&self) -> usize {
        size_of::<Self>()
            .saturating_add(self.space.resident_bytes())
            .saturating_add(self.initial.len().saturating_mul(size_of::<f32>()))
            .saturating_add(self.told.as_deref().map_or(0, size_of_val))
    }
}

/// What a space is read under, held so that it can be told from another.
#[derive(Debug, Clone)]
pub(super) struct Under {
    intent: Option<Arc<Profile>>,
    cmyk_group: Option<Arc<Profile>>,
    grey: GreyReading,
    separations: Separations,
}

impl Under {
    /// The reading in force, or `None` where a profile's place is taken by a space that is no
    /// profile, which has no allocation to be told apart by.
    pub(super) fn of(
        intent: Option<&ColourSpace>,
        cmyk_group: Option<&ColourSpace>,
        grey: GreyReading,
        separations: Separations,
    ) -> Option<Self> {
        let allocation = |space: Option<&ColourSpace>| match space {
            None => Some(None),
            Some(ColourSpace::Icc { profile }) => Some(Some(Arc::clone(profile))),
            Some(_) => None,
        };
        Some(Self {
            intent: allocation(intent)?,
            cmyk_group: allocation(cmyk_group)?,
            grey,
            separations,
        })
    }

    fn is(&self, other: &Self) -> bool {
        let same = |one: &Option<Arc<Profile>>, two: &Option<Arc<Profile>>| match (one, two) {
            (None, None) => true,
            (Some(one), Some(two)) => Arc::ptr_eq(one, two),
            _ => false,
        };
        same(&self.intent, &other.intent)
            && same(&self.cmyk_group, &other.cmyk_group)
            && self.grey == other.grey
            && self.separations == other.separations
    }
}

/// The answers one resource dictionary gave under one reading.
#[derive(Debug)]
struct Answers {
    resources: Dictionary,
    under: Under,
    spaces: BTreeMap<Name, NamedSpace>,
    /// What there is to say of the output intent where a mark is painted in the space an image or a
    /// shading states, by that entry as it is written: oldest first.
    of_the_intent: Vec<(Object, Arc<[Told]>)>,
}

impl Answers {
    fn are_of(&self, resources: &Dictionary, under: &Under) -> bool {
        self.resources.is_the_same_map(resources) && self.under.is(under)
    }
}

/// The spaces an interpretation has read by name.
#[derive(Debug, Default)]
pub(super) struct NamedSpaces {
    /// Oldest first.
    answers: Vec<Answers>,
    /// The sum of [`NamedSpace::bytes`] over all of them.
    bytes: usize,
}

impl NamedSpaces {
    /// The space `name` was read as in `resources` under `under`, where it was.
    pub(super) fn get(
        &self,
        resources: &Dictionary,
        under: &Under,
        name: &Name,
    ) -> Option<&NamedSpace> {
        // Newest first: a form's own dictionary was added after its page's.
        self.answers
            .iter()
            .rev()
            .find(|answers| answers.are_of(resources, under))?
            .spaces
            .get(name)
    }

    /// Holds `space` as what `name` is in `resources` under `under`.
    ///
    /// Past [`HELD_BYTES`] everything held is let go first, and past [`DICTIONARIES`] the oldest
    /// dictionary is: what was dropped is read again when it is next named, which is what every `cs`
    /// cost before anything was held.
    pub(super) fn keep(
        &mut self,
        resources: &Dictionary,
        under: &Under,
        name: Name,
        space: NamedSpace,
    ) {
        let bytes = space.bytes();
        if bytes > HELD_BYTES {
            return;
        }
        if self.bytes.saturating_add(bytes) > HELD_BYTES {
            *self = Self::default();
        }
        let Some(answers) = self.answers_of(resources, under) else {
            return;
        };
        let before = answers.spaces.insert(name, space);
        self.bytes = self.bytes.saturating_add(bytes);
        if let Some(before) = before {
            self.bytes = self.bytes.saturating_sub(before.bytes());
        }
    }

    /// What there is to say of the output intent where a mark is painted in the space `entry` states,
    /// `entry` being a `/ColorSpace` read against `resources` under `under`; `None` where it was not
    /// asked before.
    ///
    /// The intent's own news is one interpretation's, as this table is, so it is no part of the key.
    pub(super) fn of_the_intent(
        &self,
        resources: &Dictionary,
        under: &Under,
        entry: &Object,
    ) -> Option<Arc<[Told]>> {
        self.answers
            .iter()
            .rev()
            .find(|answers| answers.are_of(resources, under))?
            .of_the_intent
            .iter()
            .rev()
            .find(|(asked, _)| asked == entry)
            .map(|(_, told)| Arc::clone(told))
    }

    /// Holds `told` as [`Self::of_the_intent`]'s answer for `entry`.
    pub(super) fn keep_of_the_intent(
        &mut self,
        resources: &Dictionary,
        under: &Under,
        entry: Object,
        told: Arc<[Told]>,
    ) {
        if let Some(answers) = self.answers_of(resources, under) {
            if answers.of_the_intent.len() >= ENTRIES {
                answers.of_the_intent.remove(0);
            }
            answers.of_the_intent.push((entry, told));
        }
    }

    /// The answers `resources` gave under `under`, made where there are none: past [`DICTIONARIES`]
    /// the oldest dictionary's go.
    fn answers_of(&mut self, resources: &Dictionary, under: &Under) -> Option<&mut Answers> {
        let at = self
            .answers
            .iter()
            .position(|answers| answers.are_of(resources, under));
        if let Some(at) = at {
            self.answers.get_mut(at)
        } else {
            if self.answers.len() >= DICTIONARIES {
                let gone = self.answers.remove(0);
                self.bytes = gone
                    .spaces
                    .values()
                    .fold(self.bytes, |left, space| left.saturating_sub(space.bytes()));
            }
            self.answers.push(Answers {
                resources: resources.clone(),
                under: under.clone(),
                spaces: BTreeMap::new(),
                of_the_intent: Vec::new(),
            });
            self.answers.last_mut()
        }
    }
}

#[cfg(test)]
pub(super) mod tests {
    use std::cell::Cell;

    use super::{DICTIONARIES, HELD_BYTES, NamedSpace, NamedSpaces, Under};
    use crate::colour::{ColourSpace, GreyReading, Separations};
    use pdf_syntax::{Dictionary, Name, Object};

    /// A resource dictionary of its own, equal in content to every other one made here.
    fn resources() -> Dictionary {
        let mut dictionary = Dictionary::new();
        dictionary.insert(Name::new(b"ColorSpace".to_vec()), Object::Null);
        dictionary
    }

    fn under(grey: GreyReading) -> Under {
        Under::of(None, None, grey, Separations::Alternate).expect("no profile to tell apart")
    }

    fn indexed(entries: usize) -> NamedSpace {
        NamedSpace {
            space: ColourSpace::Indexed {
                base: Box::new(ColourSpace::Gray),
                lookup: vec![0.0; entries],
                high: 0,
            },
            initial: vec![0.0],
            told: None,
        }
    }

    thread_local! {
        /// How many spaces the operators run on this thread have read rather than remembered.
        static READ: Cell<usize> = const { Cell::new(0) };
    }

    /// Counts one.
    pub(in crate::content) fn count_a_read() {
        READ.with(|read| read.set(read.get().saturating_add(1)));
    }

    /// Review 3384's C02: a space read past a repair was read again at each `cs`, its function, its
    /// table and its alternate with it, and so was a refused one. Two pages, each naming its space
    /// four times: one read each, and the page is told what that read had to say.
    #[test]
    fn a_space_read_past_a_departure_is_read_once() {
        for (space, repaired, refused) in [
            ("[/Indexed /DeviceRGB 1 <FF0000>]", 1, 0),
            ("[/Separation /Spot /NoSuchSpace null]", 0, 1),
        ] {
            let content = "/C cs 1 sc 0 0 9 9 re f ".repeat(4);
            let bytes = format!(
                "%PDF-2.0\n1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
                 2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
                 3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 9 9] /Contents 4 0 R \
                 /Resources << /ColorSpace << /C {space} >> >> >>\nendobj\n\
                 4 0 obj\n<< /Length {} >>\nstream\n{content}\nendstream\nendobj\n\
                 trailer\n<< /Root 1 0 R >>\n",
                content.len()
            );
            let document = pdf_syntax::Document::open(bytes.into_bytes()).expect("it opens");
            let page = crate::Pages::new(&document).get(0).expect("page one");
            READ.with(|read| read.set(0));
            let drawn = crate::interpret(&document, &page);
            assert_eq!(READ.with(Cell::get), 1, "{space}");
            assert_eq!(
                drawn.repaired.len(),
                repaired,
                "{space}: {:?}",
                drawn.repaired
            );
            assert_eq!(drawn.unsupported.len(), refused, "{space}");
        }
    }

    /// Finding 3408-C04: under an intent with something to say, the space of an image was read again at
    /// each place it is drawn, to ask whether the intent decides it. It is read once, however it is
    /// written, and the page is told where the intent decides it (§14.11.5).
    #[test]
    fn what_an_intent_decides_of_an_images_space_is_asked_once() {
        let tint = "<< /FunctionType 2 /Domain [0 1] /C0 [0 0 0 0] /C1 [0 1 1 0] /N 1 >>";
        for (space, components, told) in [
            (format!("[/Separation /Spot /DeviceCMYK {tint}]"), 3, 0),
            (format!("[/Separation /Spot /DeviceCMYK {tint}]"), 4, 1),
            ("7 0 R".to_owned(), 4, 1),
        ] {
            for times in [1_usize, 20] {
                let content = "/Im Do ".repeat(times);
                let bytes = format!(
                    "%PDF-2.0\n1 0 obj\n<< /Type /Catalog /Pages 2 0 R /OutputIntents [<< /S \
                     /GTS_PDFX /DestOutputProfile 6 0 R >>] >>\nendobj\n\
                     2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
                     3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 9 9] /Contents 4 0 R \
                     /Resources << /XObject << /Im 5 0 R >> >> >>\nendobj\n\
                     4 0 obj\n<< /Length {} >>\nstream\n{content}\nendstream\nendobj\n\
                     5 0 obj\n<< /Type /XObject /Subtype /Image /Width 1 /Height 1 \
                     /BitsPerComponent 8 /ColorSpace {space} /Length 1 >>\nstream\nA\nendstream\n\
                     endobj\n\
                     6 0 obj\n<< /N {components} /Length 4 >>\nstream\nnone\nendstream\nendobj\n\
                     7 0 obj\n[/Separation /Spot /DeviceCMYK {tint}]\nendobj\n\
                     trailer\n<< /Root 1 0 R >>\n",
                    content.len()
                );
                let document = pdf_syntax::Document::open(bytes.into_bytes()).expect("it opens");
                let page = crate::Pages::new(&document).get(0).expect("page one");
                READ.with(|read| read.set(0));
                let drawn = crate::interpret(&document, &page);
                assert_eq!(READ.with(Cell::get), 1, "{space} {components} {times}");
                assert_eq!(
                    drawn.repaired.len(),
                    told,
                    "{space} {components} {times}: {:?}",
                    drawn.repaired
                );
            }
        }
    }

    fn name(of: &str) -> Name {
        Name::new(of.as_bytes().to_vec())
    }

    /// One name in two dictionaries is two questions, however alike the dictionaries are, and so is
    /// one name under two readings; a second handle on one dictionary is the same question.
    #[test]
    fn an_answer_is_the_dictionarys_and_the_readings_and_not_the_names() {
        let (one, two) = (resources(), resources());
        assert_eq!(one, two);
        let (device, ink) = (under(GreyReading::Device), under(GreyReading::IntentBlack));
        let mut held = NamedSpaces::default();
        held.keep(&one, &device, name("CS0"), indexed(4));
        assert!(held.get(&one.clone(), &device, &name("CS0")).is_some());
        assert!(held.get(&two, &device, &name("CS0")).is_none());
        assert!(held.get(&one, &ink, &name("CS0")).is_none());
        assert!(held.get(&one, &device, &name("CS1")).is_none());
    }

    /// The bound holds whatever a file names, and what is dropped is only read again.
    #[test]
    fn what_is_held_is_bounded_in_bytes_and_in_dictionaries() {
        let device = under(GreyReading::Device);
        let quarter = HELD_BYTES / size_of::<f32>() / 4;
        let one = resources();
        let mut held = NamedSpaces::default();
        for index in 0..9 {
            held.keep(&one, &device, name(&index.to_string()), indexed(quarter));
            assert!(held.bytes <= HELD_BYTES);
        }
        assert!(held.get(&one, &device, &name("8")).is_some());
        assert!(held.get(&one, &device, &name("0")).is_none());
        held.keep(&one, &device, name("whole"), indexed(quarter * 4));
        assert!(held.get(&one, &device, &name("whole")).is_none());

        let mut held = NamedSpaces::default();
        let many: Vec<Dictionary> = (0..=DICTIONARIES).map(|_| resources()).collect();
        for dictionary in &many {
            held.keep(dictionary, &device, name("CS0"), indexed(4));
        }
        assert_eq!(held.answers.len(), DICTIONARIES);
        assert_eq!(held.bytes, indexed(4).bytes() * DICTIONARIES);
        assert!(held.get(&many[0], &device, &name("CS0")).is_none());
        assert!(held.get(&many[1], &device, &name("CS0")).is_some());
        // A name kept again replaces its answer and is counted once.
        held.keep(&many[1], &device, name("CS0"), indexed(4));
        assert_eq!(held.bytes, indexed(4).bytes() * DICTIONARIES);
    }
}
