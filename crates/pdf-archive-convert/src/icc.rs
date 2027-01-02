//! An `ICCBased` space whose profile lacks a tag its ICC edition requires, answered by what this
//! reader drew through it (`doc/adr/1979`, `doc/adr/1990`, `doc/adr/2006`).
//!
//! # Two parts, two readings, one set of answers
//!
//! Both parts ask in section 6.2.4.2 for a profile that carries what an ICC edition requires, and
//! they choose the edition differently. ISO 19005-2 names four and a profile need satisfy one —
//! `graphics/icc-profiles-carry-the-tags-a-permitted-edition-requires`, read for one profile by
//! `pdf_archive::icc_tag_shortfall`. ISO 19005-4 defers to ISO 32000-2 §8.6.5.5, which holds a
//! profile to the version its own header names — `graphics/icc-profiles-carry-the-tags-their-
//! version-requires`, read by `pdf_archive::icc_version_tag_shortfall`. [`Reading`] is the choice
//! between the two; everything after it is the same, because what a converter may do about a short
//! profile depends on what this reader drew rather than on which text found the tag missing.
//!
//! # Three kinds of profile, and three answers
//!
//! What the converter may do about a short profile is decided by whether this reader draws through
//! it, which `pdf_model::icc::Profile::parse` answers:
//!
//! - **Drawn through, short only of text tags.** `desc` and `cprt` are text no transform reads, so
//!   writing them in moves no colour — but what they say is not in the file. A `supply`: the
//!   operator's `description` and `copyright` keys, written as ICC.1:1998-09's `textDescriptionType`
//!   and `textType` into a version 2 profile and as ICC.1:2001-12's `multiLocalizedUnicodeType`
//!   into a later one, every byte of the colour data kept.
//! - **Not drawn through.** ISO 32000-2 §8.6.5.5's Table 65 gives the `Alternate` entry as the
//!   space "used in case the one specified in the stream data is not supported", and where it is
//!   omitted the device space of `N`. That is what the page already showed, so writing the
//!   alternate where the array was is a statement.
//! - **Drawn through, short of a tag its transform needs.** Refused by name: supplying a white
//!   point or a curve would be inventing the producer's colour.
//!
//! # A space that names no stream
//!
//! Such an array states no profile, no `N` and no `Alternate`, so Table 65 has nothing to say of it.
//! This reader draws each colour set in the space as the device space of as many numbers as the
//! operator gives, and where every operator gives the same number that space is written in the
//! array's place ([`family_of`], ADR 11649). As the value of a default colour space entry it stands
//! in for nothing, and the entry goes. Where the operators disagree, or something else than an
//! operator uses the space, no one space is what the page showed, and the requirement is refused.
//!
//! A stream that is there and whose data its filter refuses is an unreadable profile like any other
//! ([`undecodable`]); only the row that finds it is another one.
//!
//! A file holding profiles of the first and second kinds together is refused as well, because the
//! two answers are two decisions — the operator's and the converter's — and this version carries
//! out one per requirement.

use std::collections::{BTreeMap, BTreeSet};

use pdf_archive::survey::{DeviceFamily, MissingProfile, Survey, UsedWithoutAProfile};
use pdf_archive::{IccTagShortfall, Part, Target};
use pdf_model::icc::{Profile, computed_id, stated_id};
use pdf_syntax::Document;
use pdf_syntax::object::{Dictionary, Name, Object, ObjectId, Stream};
use pdf_syntax::serialize::flate_encode;

use super::decision::Because;
use super::sites::MAX_ENTRY_DEPTH;

/// The part 2 requirement this file answers.
pub(super) const SITE: &str = "graphics/icc-profiles-carry-the-tags-a-permitted-edition-requires";

/// The part 4 requirement this file answers, by the same three answers (`doc/adr/2006`).
pub(super) const SITE_FOUR: &str = "graphics/icc-profiles-carry-the-tags-their-version-requires";

/// The part 2 requirement on the specification a profile's header claims, answered by the
/// alternate where this reader does not draw through the profile (`doc/adr/3914`).
pub(super) const SITE_EDITION: &str = "graphics/icc-profiles-claim-a-permitted-edition";

/// Which text a profile's tags are held to: the part's own choice of ICC edition.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Reading {
    /// ISO 19005-2 section 6.2.4.2: any of the editions the part names will do.
    PermittedEdition,
    /// ISO 19005-4 section 6.2.4.2, through ISO 32000-2 §8.6.5.5: the edition the header names.
    OwnVersion,
    /// ISO 19005-2 section 6.2.4.2 again, for the specification the header claims: a version of
    /// 5 or more names ICC.2's iccMAX, which is none of the four editions the part names.
    ClaimedEdition,
}

/// What one reading finds wrong with one profile.
enum Failure {
    /// Tags its edition requires and it lacks.
    Tags(IccTagShortfall),
    /// A header claiming a specification the part does not name.
    Edition,
}

impl Reading {
    /// The readings a target's part states whose requirement the input failed, each of them
    /// answered by the alternate route.
    pub(super) fn failed_of(target: Target, failed: &BTreeSet<&str>) -> Vec<Self> {
        let all: &[Self] = match target.part() {
            Part::Two => &[Self::PermittedEdition, Self::ClaimedEdition],
            Part::Four => &[Self::OwnVersion],
        };
        all.iter()
            .copied()
            .filter(|reading| failed.contains(reading.site()))
            .collect()
    }

    /// The reading a requirement is, where it is one of the two this file answers.
    pub(super) fn of_site(site: &str) -> Option<Self> {
        match site {
            SITE => Some(Self::PermittedEdition),
            SITE_FOUR => Some(Self::OwnVersion),
            _ => None,
        }
    }

    /// The requirement the validator reports this reading's failures under.
    pub(super) const fn site(self) -> &'static str {
        match self {
            Self::PermittedEdition => SITE,
            Self::OwnVersion => SITE_FOUR,
            Self::ClaimedEdition => SITE_EDITION,
        }
    }

    /// What this reading finds wrong with one profile, by the row's own reading of it.
    fn failure(self, data: &[u8]) -> Option<Failure> {
        match self {
            Self::PermittedEdition => pdf_archive::icc_tag_shortfall(data).map(Failure::Tags),
            Self::OwnVersion => pdf_archive::icc_version_tag_shortfall(data).map(Failure::Tags),
            // The validator's own test: `graphics/icc-profiles-claim-a-permitted-edition` fails
            // a profile whose header's major version is 5 or more.
            Self::ClaimedEdition => pdf_model::icc::Identification::read(data)
                .filter(|stated| stated.version.0 >= 5)
                .map(|_| Failure::Edition),
        }
    }
}

/// Why a profile short of a transform tag is not answered.
const TRANSFORM_TAG_MISSING: &str = "an ICCBased colour space's profile is short of a tag its \
     colour transform needs - a white point, a curve, a matrix or a lookup table - and this \
     reader draws the space through the profile all the same. Supplying the tag would be \
     inventing the producer's colour, and falling back on the Alternate entry would move every \
     colour drawn through it, so the requirement is refused (doc/adr/1979)";

/// Why a profile claiming iccMAX that this reader draws through is not answered.
const DRAWN_THROUGH_BEYOND_THE_EDITIONS: &str = "an ICCBased colour space's profile states a \
     version of 5 or more, which names ICC.2's iccMAX rather than one of the four ICC editions \
     ISO 19005-2 section 6.2.4.2 admits, and this reader draws the space through the profile. \
     Writing the Alternate entry would move every colour drawn through it, and restating the \
     version would claim an edition nobody has shown the profile conforms to, so the \
     requirement is refused (doc/adr/3914)";

/// Why a profile short only of text tags is not answered without the operator.
const TEXT_NOT_SUPPLIED: &str = "an ICCBased colour space's profile lacks only a text tag - its \
     description or its copyright notice - which no colour transform reads, so writing one in \
     moves nothing on the page. What the text says is not in the file, so it is the operator's \
     to state: answer the site with remedy = \"supply\" and a `copyright` or `description` key \
     (doc/adr/1990)";

/// Why a space that names no stream is not written as the device space of its operands.
const NO_ONE_FAMILY: &str = "an ICCBased colour space in this file names no stream, so the file \
     states neither its profile nor how many components it has (ISO 32000-2 8.6.5.5). This reader \
     draws each colour set in such a space as the device space of as many numbers as the operator \
     gives, and here that is no one space: the operators give different numbers of them, or a \
     number no device space has, or an image, a shading, a transparency group or another colour \
     space uses the space and states no number. So no space is what every page showed, and the \
     requirement is refused; a profile may keep the pages as pictures with the step picture:page \
     (doc/adr/11649)";

/// Why the two answers are not taken together.
const TWO_KINDS: &str = "this file holds an ICCBased space this reader draws through no profile, \
     and another it draws through one that lacks only a text tag. The first is answered by its \
     Alternate space and the second by text the operator supplies, and this version carries out \
     one answer per requirement, so neither is taken (doc/adr/1990)";

/// Why an unreadable profile in a default colour space is not replaced.
const IN_A_DEFAULT_SPACE: &str = "an ICCBased profile this reader does not draw through is the \
     value of a DefaultGray, DefaultRGB or DefaultCMYK entry, and writing its Alternate there \
     would make a device space substitute for itself, which ISO 32000-2 8.6.5.6 does not \
     describe. The requirement is refused (doc/adr/1990)";

/// Why an unreadable profile stating no space to fall back on is not answered.
const NO_ALTERNATE: &str = "an ICCBased profile this reader does not draw through states no \
     Alternate entry and no N of 1, 3 or 4, so ISO 32000-2 8.6.5.5's Table 65 names no space for \
     it, and the space this reader guessed is not one the file states. The requirement is \
     refused (doc/adr/1990)";

/// Why an alternate device space this file's output intent cannot license is not written.
const NO_INTENT_FOR_THE_ALTERNATE: &str = "an ICCBased profile this reader does not draw through \
     falls back on a device space, and writing that space puts device colour in the output where \
     the input had a managed space. ISO 19005-2 section 6.2.4.3 licenses DeviceRGB and DeviceCMYK \
     only through a PDF/A output intent of their own family, and the intent this conversion \
     holds or would write is of another, or none could be prepared (doc/adr/1990); ISO 19005-4 \
     section 6.2.4.3 states the same licence";

/// Why a failure this walk did not find is not answered.
const NOT_REACHED: &str = "the requirement failed at an ICCBased space this conversion's walk \
     of the file's objects did not reach - one past its depth bound, or in an object of a \
     generation other than 0 - so a rewrite of the ones it found would leave the failure in \
     place (doc/adr/1990)";

/// Every short profile in the file, by the stream that holds it.
#[derive(Debug, Default)]
pub(super) struct ShortProfiles {
    /// Profiles this reader draws through that lack only text tags.
    pub(super) text_only: BTreeMap<ObjectId, IccTagShortfall>,
    /// Profiles this reader does not draw through, with the space Table 65 draws instead.
    pub(super) unreadable: BTreeMap<ObjectId, Object>,
    /// Why a profile this reader draws through cannot be answered, where one cannot: it lacks a
    /// tag its transform needs, or it claims a specification the part does not name. The first
    /// is the stronger refusal and is kept over the second.
    drawn_refusal: Option<&'static str>,
    /// Whether an unreadable profile is the value of a `Default` colour space entry.
    in_a_default_space: bool,
    /// Whether an unreadable profile states neither an `Alternate` nor an `N` of 1, 3 or 4.
    no_alternate: bool,
    /// Every space that names no stream, with what its array names.
    missing: BTreeSet<MissingProfile>,
    /// The families a default colour space entry names such a space for.
    missing_defaults: BTreeSet<DeviceFamily>,
    /// Whether such a space is a transparency group's own.
    missing_in_a_group: bool,
}

impl ShortProfiles {
    /// Every `ICCBased` array in the file, its profile read once and judged by `reading`.
    pub(super) fn of(document: &Document, reading: Reading) -> Self {
        let mut out = Self::default();
        for number in document.xref().object_numbers() {
            let object = document.get(document.defined_id(number));
            out.visit(document, reading, &object, None, 0);
        }
        out
    }

    /// Whether this walk found nothing the requirement could have failed at.
    fn is_empty(&self) -> bool {
        self.text_only.is_empty()
            && self.unreadable.is_empty()
            && self.drawn_refusal.is_none()
            && !self.no_alternate
            && self.missing.is_empty()
    }

    /// Why the operator's text cannot answer the requirement, where it cannot.
    pub(super) fn supply_obstacle(&self) -> Option<Because> {
        if self.is_empty() {
            return Some(Because::NotBuiltYet(NOT_REACHED));
        }
        if let Some(sentence) = self.drawn_refusal {
            return Some(Because::NotBuiltYet(sentence));
        }
        if !self.unreadable.is_empty() || self.no_alternate || !self.missing.is_empty() {
            return Some(Because::NotBuiltYet(TWO_KINDS));
        }
        None
    }

    /// Why the alternate route cannot answer the requirement, where it cannot.
    pub(super) fn alternate_obstacle(&self) -> Option<Because> {
        if self.is_empty() {
            return Some(Because::NotBuiltYet(NOT_REACHED));
        }
        if let Some(sentence) = self.drawn_refusal {
            return Some(Because::NotBuiltYet(sentence));
        }
        if !self.text_only.is_empty() {
            return Some(Because::NotBuiltYet(
                if self.unreadable.is_empty() && self.missing.is_empty() {
                    TEXT_NOT_SUPPLIED
                } else {
                    TWO_KINDS
                },
            ));
        }
        if self.in_a_default_space {
            return Some(Because::NotBuiltYet(IN_A_DEFAULT_SPACE));
        }
        if self.no_alternate {
            return Some(Because::NotBuiltYet(NO_ALTERNATE));
        }
        None
    }

    /// One value, `key` being the dictionary entry it is the value of.
    fn visit(
        &mut self,
        document: &Document,
        reading: Reading,
        object: &Object,
        key: Option<&[u8]>,
        depth: usize,
    ) {
        if depth >= MAX_ENTRY_DEPTH {
            return;
        }
        let deeper = depth.saturating_add(1);
        match object {
            Object::Array(items) => {
                if reading != Reading::ClaimedEdition
                    && let Some(missing) = MissingProfile::of(document, items)
                {
                    self.missing.insert(missing);
                } else if let Some(at) = icc_profile_of(document, items) {
                    let in_default = key.is_some_and(is_default_space_key);
                    self.judge(document, reading, at, in_default);
                }
                for item in items.iter() {
                    self.visit(document, reading, item, None, deeper);
                }
            }
            Object::Dictionary(dict) => self.visit_entries(document, reading, dict, deeper),
            Object::Stream(stream) => self.visit_entries(document, reading, &stream.dict, deeper),
            _ => {}
        }
    }

    /// Each entry of one dictionary, its default colour spaces and a group's own read first: the two
    /// places where a space that names no stream is no colour's space.
    fn visit_entries(
        &mut self,
        document: &Document,
        reading: Reading,
        dict: &Dictionary,
        depth: usize,
    ) {
        for (name, value) in dict.iter() {
            let key = name.as_bytes();
            if let Some(family) = default_family(key)
                && names_no_stream(document, value).is_some()
            {
                self.missing_defaults.insert(family);
            }
            self.missing_in_a_group |= key == b"CS"
                && document.get_key(dict, "S").as_name() == Some(&Name::new(&b"Transparency"[..]))
                && names_no_stream(document, value).is_some();
            self.visit(document, reading, value, Some(key), depth);
        }
    }

    /// The device space each space that names no stream is written as, or `None` where one of them
    /// is not one device space wherever the content uses it ([`family_of`]).
    fn families_without_a_stream(
        &self,
        document: &Document,
    ) -> Option<BTreeMap<MissingProfile, DeviceFamily>> {
        if self.missing.is_empty() {
            return Some(BTreeMap::new());
        }
        // A walk of its own, which no file pays for that has a stream behind every space.
        let survey = Survey::of(document);
        if survey.stopped_short() || self.missing_in_a_group {
            return None;
        }
        let uses = survey.spaces_without_a_profile();
        self.missing
            .iter()
            .map(|missing| {
                let family = uses
                    .get(missing)
                    .map_or(Some(DeviceFamily::Gray), family_of)?;
                Some((*missing, family))
            })
            .collect()
    }

    /// One profile, judged by the requirement's own reading and by whether this reader draws it.
    ///
    /// *Drawn through* is `pdf_model::colour`'s own condition for an `ICCBased` space: the stream
    /// decodes whole and the profile parses. A profile decoded only as far as its damage is drawn
    /// in its alternate there, so it is an unreadable one here too.
    fn judge(&mut self, document: &Document, reading: Reading, at: ObjectId, in_default: bool) {
        let Object::Stream(stream) = document.get(at) else {
            return;
        };
        let Ok(decoded) = document.decoded_stream_data_reported(&stream) else {
            return;
        };
        let Some(failure) = reading.failure(&decoded.data) else {
            return;
        };
        if decoded
            .damage
            .is_some_and(pdf_syntax::Damage::questions_the_bytes)
            || Profile::parse(&decoded.data).is_none()
        {
            self.in_a_default_space |= in_default;
            match alternate_of(document, &stream) {
                Some(alternate) => {
                    self.unreadable.insert(at, alternate);
                }
                None => self.no_alternate = true,
            }
        } else {
            match failure {
                Failure::Tags(shortfall) if shortfall.only_text() => {
                    self.text_only.insert(at, shortfall);
                }
                Failure::Tags(_) => self.drawn_refusal = Some(TRANSFORM_TAG_MISSING),
                Failure::Edition => {
                    self.drawn_refusal
                        .get_or_insert(DRAWN_THROUGH_BEYOND_THE_EDITIONS);
                }
            }
        }
    }
}

/// The device space this reader drew every colour of a space without a stream in, where it is one.
///
/// A colour set there is drawn in the device space of as many numbers as its operator gives
/// (`pdf_model::content`, ADR 3541). A space selected and never given a colour paints §8.6.8's
/// black, which is `DeviceGray`'s.
fn family_of(used: &UsedWithoutAProfile) -> Option<DeviceFamily> {
    if used.elsewhere {
        return None;
    }
    let mut counts = used.operands.iter();
    let family = match counts.next() {
        None | Some(1) => DeviceFamily::Gray,
        Some(3) => DeviceFamily::Rgb,
        Some(4) => DeviceFamily::Cmyk,
        Some(_) => return None,
    };
    counts.next().is_none().then_some(family)
}

/// What an `ICCBased` array that leads to no stream names, where `value` is one or refers to one.
fn names_no_stream(document: &Document, value: &Object) -> Option<MissingProfile> {
    MissingProfile::of(document, document.resolve(value).as_array()?)
}

/// The unreadable profiles whose data their own filter refuses, with the space each is drawn in.
///
/// No row of ISO 19005 section 6.2.4.2 finds one, because there are no bytes to judge; the base
/// standard's row does, and nothing else of this converter takes the stream out of the file. One
/// that states no space, or that a default colour space entry names, is left to that row.
fn undecodable(document: &Document) -> BTreeMap<ObjectId, Object> {
    let mut found = BTreeMap::new();
    let mut defaults = BTreeSet::new();
    let mut waiting: Vec<(Object, bool, usize)> = document
        .xref()
        .object_numbers()
        .map(|number| (document.get(document.defined_id(number)), false, 0))
        .collect();
    while let Some((object, in_default, depth)) = waiting.pop() {
        if depth >= MAX_ENTRY_DEPTH {
            continue;
        }
        let deeper = depth.saturating_add(1);
        let dict = match &object {
            Object::Array(items) => {
                if let Some(at) = icc_profile_of(document, items)
                    && let Object::Stream(stream) = document.get(at)
                    && super::base_standard::refused_as_corrupt(document, &stream)
                    && let Some(alternate) = alternate_of(document, &stream)
                {
                    if in_default {
                        defaults.insert(at);
                    }
                    found.insert(at, alternate);
                }
                waiting.extend(items.iter().map(|item| (item.clone(), false, deeper)));
                continue;
            }
            Object::Dictionary(dict) => dict,
            Object::Stream(stream) => &stream.dict,
            _ => continue,
        };
        for (name, value) in dict.iter() {
            let in_default = is_default_space_key(name.as_bytes());
            // A default is read through its reference, which the walk above meets without its key.
            let value = if in_default {
                document.resolve(value)
            } else {
                value.clone()
            };
            waiting.push((value, in_default, deeper));
        }
    }
    found.retain(|at, _| !defaults.contains(at));
    found
}

/// The profile stream an `[/ICCBased stream]` array names, where the array is one.
fn icc_profile_of(document: &Document, items: &[Object]) -> Option<ObjectId> {
    let family = document.resolve(items.first()?);
    if family.as_name()?.as_bytes() != b"ICCBased" {
        return None;
    }
    items.get(1)?.as_reference()
}

/// Whether a dictionary key is one of §8.6.5.6's three default colour space entries.
fn is_default_space_key(key: &[u8]) -> bool {
    default_family(key).is_some()
}

/// The device family whose default colour space a dictionary key states (§8.6.5.6).
fn default_family(key: &[u8]) -> Option<DeviceFamily> {
    match key {
        b"DefaultGray" => Some(DeviceFamily::Gray),
        b"DefaultRGB" => Some(DeviceFamily::Rgb),
        b"DefaultCMYK" => Some(DeviceFamily::Cmyk),
        _ => None,
    }
}

/// ISO 32000-2 §8.6.5.5's Table 65: the `Alternate` entry as written, or the device space of `N`.
///
/// `None` where neither is stated in a form the table admits, which leaves the profile with no
/// space this conversion could state for it.
fn alternate_of(document: &Document, stream: &Stream) -> Option<Object> {
    if let Some(alternate) = stream.dict.get("Alternate") {
        return Some(alternate.clone());
    }
    let device: &[u8] = match document.get_key(&stream.dict, "N").as_integral()? {
        1 => b"DeviceGray",
        3 => b"DeviceRGB",
        4 => b"DeviceCMYK",
        _ => return None,
    };
    Some(Object::Name(Name::new(device)))
}

/// What an `ICCBased` array names, and the space it is written as: `None` is an array that names no
/// object.
pub(super) type Spaces = BTreeMap<Option<ObjectId>, Object>;

/// What the alternate route writes: the space each unreadable profile's arrays become, and the
/// device families among them.
#[derive(Debug)]
pub(super) struct Alternates {
    /// The space each unreadable profile's `ICCBased` arrays are written as, by what they name.
    pub(super) at: Spaces,
    /// The device families those spaces name, and those whose default colour space entry goes.
    pub(super) families: BTreeSet<DeviceFamily>,
    /// Each profile whose data its filter refuses, by object, with the space it is written as.
    pub(super) undecodable: Vec<String>,
    /// Whether one of the arrays names no stream.
    pub(super) without_a_stream: bool,
    /// Each reading the route cannot answer, and why: its own requirement is refused with that
    /// reason, and its profiles are in neither `at` nor `families`.
    pub(super) refused: Vec<(Reading, Because)>,
}

impl Alternates {
    /// The alternate route under every one of `readings` that can take it, and the reason each
    /// other one cannot.
    ///
    /// One route rather than one per reading, because a profile both readings fail is one
    /// `ICCBased` array written once, and the device families the output intent has to license
    /// are those of every array written. One reading's obstacle is its own: it does not answer
    /// for the other's requirement, whose profiles the route still writes (2391-Y18).
    ///
    /// Where the base standard's row failed, the profiles whose data does not decode are written the
    /// same way ([`undecodable`]).
    pub(super) fn of(document: &Document, target: Target, failed: &BTreeSet<&str>) -> Self {
        let mut at = Spaces::new();
        let mut refused = Vec::new();
        let mut defaults = BTreeSet::new();
        let mut without_a_stream = false;
        for reading in Reading::failed_of(target, failed) {
            let short = ShortProfiles::of(document, reading);
            if let Some(because) = short.alternate_obstacle() {
                refused.push((reading, because));
                continue;
            }
            let Some(missing) = short.families_without_a_stream(document) else {
                refused.push((reading, Because::NotBuiltYet(NO_ONE_FAMILY)));
                continue;
            };
            without_a_stream |= !missing.is_empty();
            defaults.extend(short.missing_defaults);
            at.extend(missing.into_iter().map(|(MissingProfile(named), family)| {
                (named, Object::Name(Name::new(family.name().as_bytes())))
            }));
            at.extend(named(short.unreadable));
        }
        let mut described = Vec::new();
        if failed.contains(pdf_archive::repairs::BASE_STANDARD) {
            let undecodable = undecodable(document);
            described.extend(undecodable.iter().map(|(at, space)| {
                let device = match document.resolve(space) {
                    Object::Name(name) => format!("/{}", String::from_utf8_lossy(name.as_bytes())),
                    _ => "the space its /Alternate states".to_owned(),
                };
                format!("{} {}: {device}", at.number, at.generation)
            }));
            at.extend(named(undecodable));
        }
        let mut families = device_families(document, &at);
        families.extend(defaults);
        Self {
            at,
            families,
            undecodable: described,
            without_a_stream,
            refused,
        }
    }

    /// Why the route cannot answer `requirement`, where it is one of the readings it was asked
    /// for and that reading's obstacle stands.
    pub(super) fn refused_for(&self, requirement: &str) -> Option<Because> {
        self.refused
            .iter()
            .find(|(reading, _)| reading.site() == requirement)
            .map(|(_, because)| because.clone())
    }

    /// Why the output intent in hand does not license these families, where it does not: grey
    /// takes an intent of any family, and RGB and CMYK one of their own (ISO 19005-2 section
    /// 6.2.4.3).
    pub(super) fn unlicensed_by(&self, intent: Option<DeviceFamily>) -> Option<Because> {
        let needs_one = self
            .families
            .iter()
            .any(|family| *family != DeviceFamily::Gray);
        match intent {
            None if self.families.is_empty() => None,
            None => Some(Because::NotBuiltYet(NO_INTENT_FOR_THE_ALTERNATE)),
            Some(held) if needs_one => self
                .families
                .iter()
                .any(|family| *family != DeviceFamily::Gray && *family != held)
                .then_some(Because::NotBuiltYet(NO_INTENT_FOR_THE_ALTERNATE)),
            Some(_) => None,
        }
    }
}

/// The same spaces, each by the object its arrays name.
fn named(spaces: BTreeMap<ObjectId, Object>) -> impl Iterator<Item = (Option<ObjectId>, Object)> {
    spaces.into_iter().map(|(at, space)| (Some(at), space))
}

/// The device spaces the alternates name, which the output then uses where the input did not.
///
/// ISO 19005-2 section 6.2.4.3 licenses a device space through a PDF/A output intent, so a
/// conversion writing one needs an intent of that family (any family, for grey) — which is why
/// the preparation asks for the intent as the input's own device rows would have.
pub(super) fn device_families(document: &Document, alternates: &Spaces) -> BTreeSet<DeviceFamily> {
    let mut out = BTreeSet::new();
    // A device name, or one inside an array such as an `Indexed` space's base. Each object is read
    // once: an array naming one array many times names no more families than that array does, and
    // the values waiting are then no more than the file writes, whatever its arrays name (ADR 9622).
    let mut read: BTreeSet<ObjectId> = BTreeSet::new();
    let mut waiting: Vec<Object> = alternates.values().cloned().collect();
    while let Some(value) = waiting.pop() {
        if value.as_reference().is_some_and(|id| !read.insert(id)) {
            continue;
        }
        match document.resolve(&value) {
            Object::Name(name) => match name.as_bytes() {
                b"DeviceGray" => {
                    out.insert(DeviceFamily::Gray);
                }
                b"DeviceRGB" => {
                    out.insert(DeviceFamily::Rgb);
                }
                b"DeviceCMYK" => {
                    out.insert(DeviceFamily::Cmyk);
                }
                _ => {}
            },
            Object::Array(items) => waiting.extend(items.iter().cloned()),
            _ => {}
        }
    }
    out
}

/// The value with every `ICCBased` array naming an unreadable profile written as its alternate.
///
/// Returns how many arrays were replaced. `value` itself is replaced where it is such an array,
/// which is the shape of a colour space written as an object of its own.
pub(super) fn write_alternates(
    document: &Document,
    value: &mut Object,
    alternates: &Spaces,
    depth: usize,
) -> usize {
    if depth >= MAX_ENTRY_DEPTH {
        return 0;
    }
    let deeper = depth.saturating_add(1);
    match value {
        Object::Array(items) => {
            let named = MissingProfile::of(document, items).map_or_else(
                || icc_profile_of(document, items).map(Some),
                |missing| Some(missing.0),
            );
            if let Some(alternate) = named.and_then(|named| alternates.get(&named)) {
                *value = alternate.clone();
                return 1;
            }
            std::sync::Arc::make_mut(items)
                .iter_mut()
                .map(|item| write_alternates(document, item, alternates, deeper))
                .sum()
        }
        Object::Dictionary(dict) => write_alternates_in(document, dict, alternates, deeper),
        _ => 0,
    }
}

/// [`write_alternates`] over each entry of a dictionary, the entries it changed written back.
pub(super) fn write_alternates_in(
    document: &Document,
    dict: &mut Dictionary,
    alternates: &Spaces,
    depth: usize,
) -> usize {
    let mut written: usize = 0;
    let entries: Vec<(Name, Object)> = dict
        .iter()
        .map(|(name, value)| (name.clone(), value.clone()))
        .collect();
    for (name, mut value) in entries {
        // A default that names no stream stands in for nothing, and a device space there would stand
        // in for itself (§8.6.5.6).
        if let Some(family) = default_family(name.as_bytes())
            && names_no_stream(document, &value)
                .is_some_and(|missing| alternates.contains_key(&missing.0))
        {
            dict.remove(family.default_key());
            written = written.saturating_add(1);
            continue;
        }
        let here = write_alternates(document, &mut value, alternates, depth);
        if here > 0 {
            dict.insert(name, value);
            written = written.saturating_add(here);
        }
    }
    written
}

/// The operator's two texts, for the tags ICC.1 calls the profile's description and copyright.
#[derive(Debug, Clone, Copy)]
pub(super) struct Texts<'a> {
    /// What a profile lacking `desc` is made to call itself.
    pub(super) description: Option<&'a str>,
    /// What a profile lacking `cprt` is made to state as its copyright information.
    pub(super) copyright: Option<&'a str>,
}

/// The profile stream with the missing text tags written in, or `None` where the operator stated
/// no text for one of them or the profile's tag table cannot be extended.
pub(super) fn supplied_profile(
    stream: &Stream,
    data: &[u8],
    shortfall: &IccTagShortfall,
    texts: Texts<'_>,
) -> Option<Object> {
    let version_2 = *data.get(8)? < 4;
    let mut tags: Vec<([u8; 4], Vec<u8>)> = Vec::new();
    if shortfall.description {
        let text = texts.description?;
        tags.push((
            *b"desc",
            if version_2 {
                text_description_type(text)?
            } else {
                multi_localized_unicode_type(text)?
            },
        ));
    }
    if shortfall.copyright {
        let text = texts.copyright?;
        tags.push((
            *b"cprt",
            if version_2 {
                text_type(text)?
            } else {
                multi_localized_unicode_type(text)?
            },
        ));
    }
    let profile = with_tags(data, &tags)?;
    let encoded = flate_encode(&profile, super::COMPRESSION_LEVEL)?;
    let mut dict = stream.dict.clone();
    dict.remove("DecodeParms");
    dict.remove("Length");
    dict.insert(
        Name::new(&b"Filter"[..]),
        Object::Name(Name::new(&b"FlateDecode"[..])),
    );
    Some(Object::Stream(std::sync::Arc::new(Stream {
        dict,
        data: encoded.into(),
        decryption_failed: false,
    })))
}

/// The length of the profile header, ICC.1 section 6.1.
const HEADER: usize = 128;

/// Where the tag table's first entry starts, after its four-byte count, ICC.1 section 6.2.
const TABLE: usize = 132;

/// The bytes of one tag table entry: signature, offset and size, ICC.1 section 6.2.
const ENTRY: usize = 12;

/// The profile with tags appended: the table grown by one entry per tag, every existing tag's
/// offset moved by what the table grew, the new tags placed after the old data on the 4-byte
/// boundary ICC.1 section 6.2.2 requires, and the header's size and any stated profile ID
/// restated.
///
/// `None` for a profile whose table names data inside the table or past the profile's end — a
/// table this cannot move without guessing what the producer meant.
fn with_tags(data: &[u8], tags: &[([u8; 4], Vec<u8>)]) -> Option<Vec<u8>> {
    let size = usize::try_from(be32(data, 0)?).ok()?;
    let profile = data.get(..size)?;
    let count = usize::try_from(be32(profile, HEADER)?).ok()?;
    let table_end = HEADER
        .checked_add(4)?
        .checked_add(count.checked_mul(ENTRY)?)?;
    let grown = tags.len().checked_mul(ENTRY)?;
    let shift = u32::try_from(grown).ok()?;
    let mut out = Vec::with_capacity(size.checked_add(grown)?.checked_add(256)?);
    out.extend_from_slice(profile.get(..HEADER)?);
    out.extend_from_slice(
        &u32::try_from(count.checked_add(tags.len())?)
            .ok()?
            .to_be_bytes(),
    );
    for index in 0..count {
        let at = index.checked_mul(ENTRY)?.checked_add(TABLE)?;
        let entry = profile.get(at..at.checked_add(ENTRY)?)?;
        let offset = be32(entry, 4)?;
        let length = be32(entry, 8)?;
        let start = usize::try_from(offset).ok()?;
        if start < table_end || start.checked_add(usize::try_from(length).ok()?)? > size {
            return None;
        }
        out.extend_from_slice(entry.get(..4)?);
        out.extend_from_slice(&offset.checked_add(shift)?.to_be_bytes());
        out.extend_from_slice(&length.to_be_bytes());
    }
    // The appended entries' offsets are written once the data they point at has a place.
    let appended_entries = out.len();
    out.resize(out.len().checked_add(grown)?, 0);
    out.extend_from_slice(profile.get(table_end..)?);
    for (index, (signature, bytes)) in tags.iter().enumerate() {
        while !out.len().is_multiple_of(4) {
            out.push(0);
        }
        let offset = u32::try_from(out.len()).ok()?;
        let length = u32::try_from(bytes.len()).ok()?;
        let at = appended_entries.checked_add(index.checked_mul(ENTRY)?)?;
        let mut entry = [0u8; ENTRY];
        for (slot, byte) in entry.iter_mut().zip(
            signature
                .iter()
                .chain(&offset.to_be_bytes())
                .chain(&length.to_be_bytes()),
        ) {
            *slot = *byte;
        }
        out.get_mut(at..at.checked_add(ENTRY)?)?
            .copy_from_slice(&entry);
        out.extend_from_slice(bytes);
    }
    while !out.len().is_multiple_of(4) {
        out.push(0);
    }
    let total = u32::try_from(out.len()).ok()?;
    out.get_mut(0..4)?.copy_from_slice(&total.to_be_bytes());
    // ICC.1 section 7.2.18 makes a zero field mean no identifier was calculated, so only a
    // stated one is restated; leaving the old value would make the field name another profile.
    if stated_id(&out).is_some() {
        let id = computed_id(&out)?;
        out.get_mut(84..100)?.copy_from_slice(&id);
    }
    Some(out)
}

/// ICC.1:1998-09 section 6.5.17's `textType`: the signature, four reserved bytes, and 7-bit ASCII
/// ending in a zero byte.
fn text_type(text: &str) -> Option<Vec<u8>> {
    if !text.is_ascii() || text.contains('\0') {
        return None;
    }
    let mut out = b"text\0\0\0\0".to_vec();
    out.extend_from_slice(text.as_bytes());
    out.push(0);
    Some(out)
}

/// ICC.1:1998-09 section 6.5.16's `textDescriptionType`, holding its 7-bit ASCII description.
///
/// The section's own guidance for a description that is not localised is followed for the other
/// two: the Unicode language code and count are zero with no characters after them, and the
/// `ScriptCode` code and count are zero with the 67-byte Macintosh description zero-filled.
fn text_description_type(text: &str) -> Option<Vec<u8>> {
    if !text.is_ascii() || text.contains('\0') {
        return None;
    }
    let count = u32::try_from(text.len().checked_add(1)?).ok()?;
    let mut out = b"desc\0\0\0\0".to_vec();
    out.extend_from_slice(&count.to_be_bytes());
    out.extend_from_slice(text.as_bytes());
    out.push(0);
    // Unicode language code, Unicode count.
    out.extend_from_slice(&[0; 8]);
    // ScriptCode code, ScriptCode count, and the 67-byte localisable description.
    out.extend_from_slice(&[0; 3]);
    out.extend_from_slice(&[0; 67]);
    Some(out)
}

/// ICC.1:2001-12 section 6.5.14's `multiLocalizedUnicodeType`, holding one record.
///
/// The record's language and region are `en` and `US`: the clause asks for an ISO 639 language
/// code and an ISO 3166 region code and the operator's configuration states neither, so this is
/// a documented choice, the one a reader takes first when no other matches (`doc/adr/1990`).
fn multi_localized_unicode_type(text: &str) -> Option<Vec<u8>> {
    let units: Vec<u8> = text.encode_utf16().flat_map(u16::to_be_bytes).collect();
    let length = u32::try_from(units.len()).ok()?;
    let mut out = b"mluc\0\0\0\0".to_vec();
    out.extend_from_slice(&1u32.to_be_bytes());
    out.extend_from_slice(&12u32.to_be_bytes());
    out.extend_from_slice(b"enUS");
    out.extend_from_slice(&length.to_be_bytes());
    out.extend_from_slice(&28u32.to_be_bytes());
    out.extend_from_slice(&units);
    Some(out)
}

/// The big-endian `u32` at `at`.
fn be32(data: &[u8], at: usize) -> Option<u32> {
    let bytes: [u8; 4] = data.get(at..at.checked_add(4)?)?.try_into().ok()?;
    Some(u32::from_be_bytes(bytes))
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet};
    use std::fmt::Write as _;

    use pdf_archive::survey::DeviceFamily;
    use pdf_syntax::{Document, Object, ObjectId};

    use super::{
        device_families, multi_localized_unicode_type, text_description_type, text_type, with_tags,
    };
    use pdf_model::icc::Identification;

    /// An alternate whose arrays name one another, each the next twice and the last the first, is
    /// read once an object, and the family beside the graph is found.
    #[test]
    fn an_alternate_that_leads_back_to_itself_is_read_once() {
        let mut file = String::from("%PDF-1.7\n");
        let mut at = Vec::new();
        for id in 1..41 {
            let next = id % 40 + 1;
            at.push(file.len());
            let _ = write!(
                file,
                "{id} 0 obj\n[/Indexed {next} 0 R {next} 0 R /DeviceRGB]\nendobj\n"
            );
        }
        let table = file.len();
        file.push_str("xref\n0 41\n0000000000 65535 f \n");
        for offset in &at {
            let _ = writeln!(file, "{offset:010} 00000 n ");
        }
        let _ = write!(
            file,
            "trailer\n<< /Size 41 /Root 1 0 R >>\nstartxref\n{table}\n%%EOF\n"
        );
        let document = Document::open(file.into_bytes()).expect("the fixture opens");
        let first = ObjectId::new(1, 0);
        let alternates = BTreeMap::from([(Some(first), Object::Reference(first))]);
        assert_eq!(
            device_families(&document, &alternates),
            BTreeSet::from([DeviceFamily::Rgb])
        );
    }

    /// A version 2 display profile's header and a tag table of one `wtpt` entry, built here
    /// rather than shipped, since this crate redistributes no profile.
    fn profile_with_one_tag(major: u8) -> Vec<u8> {
        let mut out = vec![0u8; 128];
        out[8] = major;
        out[12..16].copy_from_slice(b"mntr");
        out[16..20].copy_from_slice(b"RGB ");
        out[20..24].copy_from_slice(b"XYZ ");
        out[36..40].copy_from_slice(b"acsp");
        out.extend_from_slice(&1u32.to_be_bytes());
        out.extend_from_slice(b"wtpt");
        out.extend_from_slice(&144u32.to_be_bytes());
        out.extend_from_slice(&20u32.to_be_bytes());
        out.extend_from_slice(b"XYZ \0\0\0\0");
        out.extend_from_slice(&[0, 0, 0xf6, 0xd6, 0, 1, 0, 0, 0, 0, 0xd3, 0x2d]);
        let size = u32::try_from(out.len()).unwrap_or_default();
        out[0..4].copy_from_slice(&size.to_be_bytes());
        out
    }

    #[test]
    fn a_supplied_copyright_reads_back_and_the_old_tag_moves_with_the_table() {
        let before = profile_with_one_tag(2);
        let Some(text) = text_type("Supplied by the operator") else {
            panic!("an ASCII text is a textType");
        };
        let Some(after) = with_tags(&before, &[(*b"cprt", text)]) else {
            panic!("a well-formed table takes a tag");
        };
        let read = Identification::read(&after);
        assert_eq!(
            read.and_then(|read| read.copyright).as_deref(),
            Some("Supplied by the operator")
        );
        // The white point is the same twenty bytes, twelve further on.
        assert_eq!(&after[156..176], &before[144..164]);
        assert_eq!(after.len() % 4, 0);
        assert_eq!(
            u32::from_be_bytes([after[0], after[1], after[2], after[3]]) as usize,
            after.len()
        );
    }

    #[test]
    fn a_version_four_profile_takes_both_texts_as_localised_unicode() {
        let before = profile_with_one_tag(4);
        let Some(description) = multi_localized_unicode_type("Profile") else {
            panic!("any text is a multiLocalizedUnicodeType");
        };
        let Some(copyright) = multi_localized_unicode_type("No copyright stated") else {
            panic!("any text is a multiLocalizedUnicodeType");
        };
        let Some(after) = with_tags(&before, &[(*b"desc", description), (*b"cprt", copyright)])
        else {
            panic!("a well-formed table takes two tags");
        };
        let Some(read) = Identification::read(&after) else {
            panic!("the result is a profile");
        };
        assert_eq!(read.description.as_deref(), Some("Profile"));
        assert_eq!(read.copyright.as_deref(), Some("No copyright stated"));
    }

    #[test]
    fn a_version_two_description_reads_back_and_a_non_ascii_one_is_refused() {
        let before = profile_with_one_tag(2);
        let Some(description) = text_description_type("Display") else {
            panic!("an ASCII text is a textDescriptionType");
        };
        let Some(after) = with_tags(&before, &[(*b"desc", description)]) else {
            panic!("a well-formed table takes a tag");
        };
        assert_eq!(
            Identification::read(&after)
                .and_then(|read| read.description)
                .as_deref(),
            Some("Display")
        );
        assert!(text_type("Zo\u{eb}").is_none());
        assert!(text_description_type("Zo\u{eb}").is_none());
    }

    #[test]
    fn a_table_naming_data_inside_itself_is_not_moved() {
        let mut before = profile_with_one_tag(2);
        before[136..140].copy_from_slice(&130u32.to_be_bytes());
        let Some(text) = text_type("x") else {
            panic!("an ASCII text is a textType");
        };
        assert!(with_tags(&before, &[(*b"cprt", text)]).is_none());
    }
}
