//! What each difference between two states is admitted as, and the rule that nothing is admitted by
//! being overlooked.
//!
//! ISO 32000-2 §12.8.2.2.2, Table 257 closes its lists with "other changes shall invalidate the
//! signature", so the answer for a difference nobody asked about is the refusing one. [`Claims`]
//! holds that by construction (ADR 10378):
//!
//! - it starts from every difference a reader could show or act on, each a [`Subject`] of its own,
//!   and each unplaced;
//! - an admission replaces the claim on one subject and can neither add a subject nor reach another;
//! - an admission states how the object is reached ([`Stands`]), and [`Claims::take_back`] asks that
//!   of every reference the updates wrote. A place this module does not know is
//!   [`Place::Elsewhere`], which nothing is admitted at.

use std::collections::{BTreeMap, BTreeSet};

use pdf_syntax::{Dictionary, Object};

use super::{
    Bucket, Evidence, Exercise, Kind, all_named, changed_keys, field_type, part::Part,
    reach::names_an_annotation, steps,
};

/// One difference between the two states, by what identifies it: no two of them share a key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Subject {
    /// An entry of the trailer (Table 15), as what is written there itself.
    Trailer(&'static str),
    /// An indirect object that an update defined, replaced or freed.
    Object(u32),
}

/// The one way an admitted object was found to be reached.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Stands {
    /// Nothing it was admitted for rests on who names it: it says what it said, a reader of the
    /// document never meets it, or it was not admitted; or whoever admitted it asked for every
    /// name it has ([`Evidence::is_the_stores`], [`super::dates`]); or both states hold it and the
    /// whole of its difference was judged where it stands.
    Judged,
    /// As a signature: the `/V` of a signature field.
    AsAValue,
    /// As an annotation or a field: in a page's `/Annots`, a form's `/Fields` or a field's `/Kids`.
    InAList,
    /// As an appearance, or as something one is drawn with.
    Shown,
    /// As a page the update added.
    InTheTree,
    /// As the content of such a page.
    AsContent,
    /// As a part of an admitted object, named by it ([`Part`]).
    As(Part),
}

/// Where a reference written by an update stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Place {
    /// A signature field's `/V`.
    Value,
    /// A page's `/Annots`, the array being in this object.
    PageList(u32),
    /// A form's `/Fields` or a field's `/Kids`.
    FieldList,
    /// An entry that names a page, a field or an annotation and shows nothing of it: `/Parent`,
    /// `/P`, `/Popup`, what an action is about, what a signature's `/Data` scopes.
    Beside,
    /// An `/AP`, or what an appearance draws with.
    Shown,
    /// A page tree node's `/Kids`.
    Tree,
    /// A page's `/Contents`.
    Content,
    /// An entry that holds this part of the object stating it.
    Of(Part),
    /// Anywhere else.
    Elsewhere,
}

impl Stands {
    /// Whether an object admitted as standing so was looked at as what `place` makes of it.
    fn is_at(self, place: Place) -> bool {
        match self {
            Self::Judged => true,
            Self::AsAValue => place == Place::Value,
            Self::InAList => matches!(place, Place::PageList(_) | Place::FieldList | Place::Beside),
            Self::Shown => place == Place::Shown,
            Self::InTheTree => matches!(place, Place::Tree | Place::Beside),
            Self::AsContent => place == Place::Content,
            Self::As(part) => place == Place::Of(part),
        }
    }
}

/// What one difference is taken to be, in both vocabularies, and as what it stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Claim {
    /// What Table 257's levels rank.
    pub(super) kind: Kind,
    /// What Table 258's rights rank.
    pub(super) exercise: Exercise,
    /// The way it was reached when it was admitted.
    pub(super) stands: Stands,
}

impl Claim {
    /// The claim of a difference no admission took: not placed, and permitted by no level and no
    /// right.
    pub(super) const NOT_PLACED: Self = Self::refused(Kind::Unclassified, Exercise::Unrecognised);

    /// A difference that is what `kind` says, which no list of Table 257's names.
    pub(super) const fn refused(kind: Kind, exercise: Exercise) -> Self {
        Self::judged(kind, exercise)
    }

    /// An admission that rests on no name the object has ([`Stands::Judged`]).
    pub(super) const fn judged(kind: Kind, exercise: Exercise) -> Self {
        Self::standing(kind, exercise, Stands::Judged)
    }

    /// An admission of an object that `stands` so and nowhere else.
    pub(super) const fn standing(kind: Kind, exercise: Exercise, stands: Stands) -> Self {
        Self {
            kind,
            exercise,
            stands,
        }
    }
}

/// The claim on every difference of one comparison.
#[derive(Debug)]
pub(super) struct Claims(BTreeMap<Subject, Claim>);

impl Claims {
    /// Every difference of `subjects`, none of them placed.
    pub(super) fn on(subjects: impl Iterator<Item = Subject>) -> Self {
        Self(
            subjects
                .map(|subject| (subject, Claim::NOT_PLACED))
                .collect(),
        )
    }

    /// Places `subject`. One that is no difference of this comparison is not made one.
    pub(super) fn place(&mut self, subject: Subject, claim: Claim) {
        if let Some(held) = self.0.get_mut(&subject) {
            *held = claim;
        }
    }

    /// [`Self::place`] for the object `number`.
    pub(super) fn place_object(&mut self, number: u32, claim: Claim) {
        self.place(Subject::Object(number), claim);
    }

    /// Every claim, by its subject.
    pub(super) fn iter(&self) -> impl Iterator<Item = (Subject, Claim)> + '_ {
        self.0.iter().map(|(&subject, &claim)| (subject, claim))
    }

    /// The claims on objects, by their numbers.
    pub(super) fn objects(&self) -> impl Iterator<Item = (u32, Claim)> + '_ {
        self.iter().filter_map(|(subject, claim)| match subject {
            Subject::Object(number) => Some((number, claim)),
            Subject::Trailer(_) => None,
        })
    }

    /// The changed objects claimed as `kind`.
    pub(super) fn of_kind(&self, kind: Kind) -> BTreeSet<u32> {
        self.objects()
            .filter(|(_, claim)| claim.kind == kind)
            .map(|(number, _)| number)
            .collect()
    }

    /// What object `number` is claimed as, where it changed.
    pub(super) fn kind(&self, number: u32) -> Option<Kind> {
        self.object(number).map(|claim| claim.kind)
    }

    /// The claim on object `number`, where it changed.
    pub(super) fn object(&self, number: u32) -> Option<Claim> {
        self.0.get(&Subject::Object(number)).copied()
    }

    /// Takes back each admission of an object that an update names in a place it was not looked at
    /// in, so that what one admission found is never taken for what another place makes of the same
    /// object.
    ///
    /// The references asked are those an update wrote: every one of an object it added, and of an
    /// object both states hold those of the entries that moved. The signed revision's own are asked
    /// where an object is classified ([`super::reach::Ways`]). An object that was not admitted
    /// names what it names and is refused as it stands.
    ///
    /// An annotation that the updates list in two arrays is taken back as well, since it is shown
    /// where nobody was asked. ISO 32000-2 §12.5.2:
    ///
    /// > A given annotation dictionary shall be referenced from the Annots array of only one page.
    pub(super) fn take_back(&mut self, evidence: &Evidence<'_>) {
        let mut elsewhere: BTreeSet<u32> = BTreeSet::new();
        let mut on_the_page: BTreeMap<u32, u32> = BTreeMap::new();
        let mut ask = |held: &Self, place: Place, value: &Object| {
            let mut named = Vec::new();
            all_named(value, &mut named);
            for number in named {
                steps::step();
                let Some(claim) = held.object(number) else {
                    continue;
                };
                let is_on_another = match place {
                    Place::PageList(array) => *on_the_page.entry(number).or_insert(array) != array,
                    _ => false,
                };
                if !claim.stands.is_at(place) || (is_on_another && claim.stands == Stands::InAList)
                {
                    elsewhere.insert(number);
                }
            }
        };
        for (key, value) in evidence.current.trailer().iter() {
            // The catalog is judged as itself, whether it is an object or is written there.
            if key.as_bytes() != b"Root" {
                ask(self, Place::Elsewhere, value);
            }
        }
        for (number, claim) in self.objects() {
            for (place, value) in written(evidence, number, claim) {
                ask(self, place, &value);
            }
        }
        for number in elsewhere {
            self.place_object(number, Claim::NOT_PLACED);
        }
    }
}

/// What an update wrote in object `number`, claimed as `claim`, each part with the place it is.
pub(super) fn written(evidence: &Evidence<'_>, number: u32, claim: Claim) -> Vec<(Place, Object)> {
    let bucket = evidence.buckets.get(&number);
    if matches!(
        claim.kind,
        Kind::Unclassified
            | Kind::Unplaceable
            | Kind::SignatureAtTwoPlaces
            | Kind::SignatureFlags
            | Kind::CatalogReplaced
            | Kind::RestatedUnchanged
            | Kind::OutsideTheDocument
            | Kind::CrossReferenceStream
            | Kind::ObjectStream
    ) || !matches!(bucket, Some(Bucket::Added | Bucket::Redefined))
    {
        return Vec::new();
    }
    let after = evidence.after(number);
    let dict = match &after {
        Object::Dictionary(dict) => dict,
        Object::Stream(stream) => &stream.dict,
        // What a part holds is that part's; an array of its own holds nothing but plain values.
        other if matches!(claim.stands, Stands::As(_)) => {
            let mut found = Vec::new();
            Part::Plain.names(other, &mut found);
            return found;
        }
        array => return vec![(of_an_array(evidence, number, claim.stands), array.clone())],
    };
    let before = match evidence.before(number) {
        Object::Dictionary(dict) if bucket == Some(&Bucket::Redefined) => dict,
        _ => Dictionary::default(),
    };
    let moved = changed_keys(&before, dict);
    let mut found = Vec::new();
    if let Stands::As(part) = claim.stands {
        part.entries(dict, |key| moved.contains(key), &mut found);
        return found;
    }
    for (key, value) in dict
        .iter()
        .filter(|(key, _)| moved.contains(key.as_bytes()))
    {
        let key = key.as_bytes();
        if key == b"AcroForm" && evidence.is_the_catalog(number) {
            // Written in the catalog itself; one that is an object is asked as that object.
            let form = evidence.current.get_key(dict, "AcroForm");
            let fields = form.as_dict().and_then(|form| form.get("Fields")).cloned();
            found.extend(fields.map(|fields| (Place::FieldList, fields)));
            continue;
        }
        match of_an_entry(evidence, number, claim.stands, dict, key) {
            Place::Of(part) => part.names(value, &mut found),
            place => found.push((place, value.clone())),
        }
    }
    found
}

/// The place the members of array `number` stand in.
fn of_an_array(evidence: &Evidence<'_>, number: u32, stands: Stands) -> Place {
    match stands {
        Stands::Shown => Place::Shown,
        Stands::AsContent => Place::Content,
        Stands::Judged if evidence.lists_annotations(number) => Place::PageList(number),
        Stands::Judged if evidence.lists_fields(number) => Place::FieldList,
        _ => Place::Elsewhere,
    }
}

/// The place the entry `key` of `dict`, object `number` standing as `stands`, is.
fn of_an_entry(
    evidence: &Evidence<'_>,
    number: u32,
    stands: Stands,
    dict: &Dictionary,
    key: &[u8],
) -> Place {
    match stands {
        Stands::InAList => match key {
            // Of a signature field a signature, and of any other what a person filled in. A `/DV` that
            // is admitted beside it is the signature again ([`super::goes_with_the_signature`]).
            b"V" | b"DV" if field_type(evidence.current, dict).as_deref() == Some("Sig") => {
                Place::Value
            }
            b"V" => Place::Of(Part::Value),
            b"Kids" => Place::FieldList,
            // What a signing program says its seal is drawn with, though Table 224 gives a `/DR` to the
            // form and no table one to a field; and the icons a widget draws (Table 192), whose
            // colours and captions are written there.
            b"AP" | b"DR" | b"MK" => Place::Shown,
            b"Parent" | b"P" | b"Dest" => Place::Beside,
            b"A" | b"PA" => Place::Of(Part::Action),
            b"AA" => Place::Of(Part::Triggers),
            b"Lock" => Place::Of(Part::Lock),
            b"SV" => Place::Of(Part::Seed),
            b"RV" | b"RC" => Place::Of(Part::Text),
            b"I" | b"TI" => Place::Of(Part::Plain),
            b"FS" | b"AF" => Place::Of(Part::File),
            b"Sound" => Place::Of(Part::Sound),
            key if names_an_annotation(dict, key) => Place::Beside,
            _ => Place::Elsewhere,
        },
        // What the transforms of a signature are about (Table 256's `/Data`).
        Stands::AsAValue if key == b"Reference" => Place::Beside,
        Stands::Shown => match key {
            b"Parent" | b"P" => Place::Beside,
            _ => Place::Shown,
        },
        Stands::InTheTree => match key {
            b"Parent" => Place::Beside,
            b"Resources" => Place::Shown,
            b"Contents" => Place::Content,
            b"Annots" => Place::PageList(number),
            _ => Place::Elsewhere,
        },
        Stands::Judged => match key {
            b"Annots" if evidence.is_a_page(number) => Place::PageList(number),
            b"Kids" if evidence.is_a_page(number) => Place::Tree,
            b"Fields" if evidence.is_the_form(number) => Place::FieldList,
            _ => Place::Elsewhere,
        },
        Stands::AsAValue | Stands::AsContent | Stands::As(_) => Place::Elsewhere,
    }
}
