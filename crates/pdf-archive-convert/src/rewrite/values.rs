//! A value restated in place: an entry whose spelling, range or agreement a requirement fixes, and the
//! colour-space, encoding and font-descriptor entries that carry one.
use std::collections::BTreeMap;

use pdf_syntax::object::{Dictionary, Name, Object, ObjectId};

use super::super::fonts::{DirectFonts, NO_DIRECT_FONTS};
use super::super::sites;
use super::super::sites::{RELATIVE_COLORIMETRIC, RENDERING_INTENTS};
use super::{DefaultSites, Entry, Rewrite, Rewriter, count, resources_with_default, with_default};

/// What a dictionary being restated is known to be by where it stands in the object the rewrite
/// was asked to reach.
///
/// `/RI` is a graphics state parameter (ISO 32000-2 §8.4.5, Table 57), but the key is also an
/// annotation's `/MK` entry in Table 192, the rollover icon of a push button, where a stream
/// stands in the place of a name. A dictionary is therefore restated for its `/RI` only where
/// `pdf_archive`'s own rule makes it a graphics state: one entry of an `ExtGState` table, a
/// dictionary typed `ExtGState`, or the object the rewrite was asked to reach.
#[derive(Clone, Copy)]
enum Held {
    /// The object itself, which is a site because a graphics state or an image is written there.
    TopLevel,
    /// An `ExtGState` table, itself or as an object of its own.
    StateTable,
    /// One entry of such a table.
    State,
    /// Any other dictionary written inside the object.
    Elsewhere,
}

/// Writes a `CIDFontType0` dictionary over a `glyf` program as the `CIDFontType2` that selects the
/// same glyphs: the map it states kept, an absent one written as the `Identity` this reader read
/// it as, which Table 115 gives a Type 2 `CIDFont` with an embedded program (ADR 2716).
fn as_cid_font_type2(out: &mut Dictionary) {
    out.insert(
        Name::new(&b"Subtype"[..]),
        Object::Name(Name::new(&b"CIDFontType2"[..])),
    );
    if out.get("CIDToGIDMap").is_none() {
        out.insert(
            Name::new(&b"CIDToGIDMap"[..]),
            Object::Name(Name::new(&b"Identity"[..])),
        );
    }
}

impl Rewriter<'_> {
    /// Moves a descriptor's program to `/FontFile3`, the same stream under the key §9.9's Table
    /// 124 files its format under (ADR 2307), writes a `CIDFont` the move retypes as the subtype
    /// that row is under (ADR 2326), and gives a `Type0` font over a re-keyed one the `CMap` that
    /// re-keys its codes (ADR 2342).
    ///
    /// Counted once, at the stream, which every refiled program has.
    pub(super) fn refile_font_program(&self, id: ObjectId, out: &mut Dictionary) -> bool {
        if self.retype_cid_font(id, out) || self.reencode_type0(id, out) {
            return true;
        }
        let Some(from) = self
            .font_files
            .filter(|_| self.wants(Rewrite::FontProgramRefiled))
            .and_then(|refiled| refiled.moved.get(&id))
        else {
            return false;
        };
        let Some(program) = out.remove(from) else {
            return false;
        };
        out.insert(Name::new(&b"FontFile3"[..]), program);
        true
    }

    /// Writes the `CMap`'s `/CIDSystemInfo` into a `CIDFont` whose collection is restated, in the
    /// font itself or in the first element of a `Type0` font's `/DescendantFonts` that writes it
    /// directly (ADR 2717).
    pub(super) fn restate_collection(
        &self,
        id: ObjectId,
        out: &mut Dictionary,
        applied: &mut BTreeMap<Rewrite, usize>,
    ) -> bool {
        let Some(restated) = self
            .collections
            .filter(|_| self.wants(Rewrite::CollectionRestated))
        else {
            return false;
        };
        let info = |dict: &mut Dictionary, info: &Dictionary| {
            dict.insert(
                Name::new(&b"CIDSystemInfo"[..]),
                Object::Dictionary(info.clone()),
            );
        };
        if let Some(written) = restated.at.get(&id) {
            info(out, written);
            count(applied, Rewrite::CollectionRestated);
            return true;
        }
        let Some(written) = restated.within.get(&id) else {
            return false;
        };
        if !matches!(out.get("DescendantFonts"), Some(Object::Array(_))) {
            return false;
        }
        let Some(Object::Array(mut descendants)) = out.remove("DescendantFonts") else {
            return false;
        };
        let done = match std::sync::Arc::make_mut(&mut descendants).first_mut() {
            Some(Object::Dictionary(descendant)) => {
                info(descendant, written);
                true
            }
            _ => false,
        };
        out.insert(
            Name::new(&b"DescendantFonts"[..]),
            Object::Array(descendants),
        );
        if done {
            count(applied, Rewrite::CollectionRestated);
        }
        done
    }

    /// Writes a `CIDFontType2` dictionary whose `Identity` map makes each CID its glyph's index
    /// over a name-keyed CFF program as the `CIDFontType0` that selects the same glyphs, and
    /// removes the `/CIDToGIDMap` Table 115 gives a Type 2 `CIDFont` alone (ADR 2326); and a
    /// simple `TrueType` dictionary over such a program as the `Type1` font whose encoding names
    /// the glyph each code drew (ADR 3078).
    ///
    /// A font dictionary is never a descriptor, so an object is one or the other of the two
    /// edits [`Self::refile_font_program`] makes.
    fn retype_cid_font(&self, id: ObjectId, out: &mut Dictionary) -> bool {
        if let Some(refiled) = self
            .font_files
            .filter(|_| self.wants(Rewrite::FontProgramRefiled))
        {
            if refiled.to_type2.contains(&id) {
                as_cid_font_type2(out);
                return true;
            }
            if let Some(encoding) = refiled.to_type1.get(&id) {
                super::super::font_files::as_type1(out, encoding.clone());
                return true;
            }
            if refiled.to_type2_within.contains(&id)
                && matches!(out.get("DescendantFonts"), Some(Object::Array(_)))
                && let Some(Object::Array(mut descendants)) = out.remove("DescendantFonts")
            {
                let retyped = match std::sync::Arc::make_mut(&mut descendants).first_mut() {
                    Some(Object::Dictionary(descendant)) => {
                        as_cid_font_type2(descendant);
                        true
                    }
                    _ => false,
                };
                out.insert(
                    Name::new(&b"DescendantFonts"[..]),
                    Object::Array(descendants),
                );
                return retyped;
            }
        }
        if !self.wants(Rewrite::FontProgramRefiled)
            || !self
                .font_files
                .is_some_and(|refiled| refiled.retyped.contains(&id))
        {
            return false;
        }
        out.insert(
            Name::new(&b"Subtype"[..]),
            Object::Name(Name::new(&b"CIDFontType0"[..])),
        );
        out.remove("CIDToGIDMap");
        // §9.7.4.3 keys `/W` by CID, and the CIDs of a font whose map was a stream are now the
        // glyph indices they selected (ADR 2342).
        if let Some(rekeyed) = self.font_files.and_then(|refiled| refiled.rekeyed.get(&id)) {
            if rekeyed.widths.is_empty() {
                out.remove("W");
            } else {
                out.insert(
                    Name::new(&b"W"[..]),
                    Object::Array(rekeyed.widths.clone().into()),
                );
            }
        }
        true
    }

    /// Writes a `Type0` font over a re-keyed `CIDFont` with the embedded `CMap` that sends each
    /// code to the glyph index it drew, where the font named an identity `CMap` (ADR 2342).
    ///
    /// A `Type0` font is neither a `CIDFont` nor a descriptor, so an object is at most one of the
    /// three edits [`Self::refile_font_program`] makes.
    fn reencode_type0(&self, id: ObjectId, out: &mut Dictionary) -> bool {
        let Some(at) = self
            .font_files
            .filter(|_| self.wants(Rewrite::FontProgramRefiled))
            .and_then(|refiled| refiled.encodings.get(&id))
        else {
            return false;
        };
        out.insert(Name::new(&b"Encoding"[..]), Object::Reference(*at));
        true
    }

    /// Writes the `/CIDToGIDMap` a descendant `CIDFont` owes once a program is embedded in it.
    ///
    /// §9.7.4.2 makes a Type 2 `CIDFont`'s `/CIDToGIDMap` the mapping to "the glyph indices for
    /// the appropriate glyph descriptions in that font program", and Table 115 makes the entry
    /// required of such a `CIDFont` once it has one — so a descendant whose program this
    /// conversion has just written in owes an entry it did not owe before. `Identity` is the only
    /// value written, and it is what the glyphs the preparation checked were chosen under
    /// (`doc/adr/1222`).
    pub(super) fn identity_cid_to_gid(&self, id: ObjectId, out: &mut Dictionary) -> bool {
        if !self.wants(Rewrite::SubstituteFontProgram)
            || !self
                .substitutes
                .is_some_and(|substitutes| substitutes.identity_cid_to_gid.contains(&id))
        {
            return false;
        }
        out.insert(
            Name::new(&b"CIDToGIDMap"[..]),
            Object::Name(Name::new(&b"Identity"[..])),
        );
        true
    }

    /// Writes the entries a standard font that stated no descriptor gains once its face is embedded.
    ///
    /// `/FontDescriptor`, and the widths the page is laid out by where the file stated none; for a
    /// face the dictionary must be a `TrueType` one to hold, its `/Subtype` and, where the file's
    /// encoding is not of the kind ISO 19005-2 section 6.2.11.6 admits for one, the restated
    /// encoding. Every value was prepared and proved against the source font before it got here
    /// (`doc/adr/2146`).
    pub(super) fn describe_font(&self, id: ObjectId, out: &mut Dictionary) -> bool {
        if !self.wants(Rewrite::SubstituteFontProgram) {
            return false;
        }
        let Some(entries) = self
            .substitutes
            .and_then(|substitutes| substitutes.described.get(&id))
        else {
            return false;
        };
        for (key, value) in entries.iter() {
            // A null value is §7.3.9's absent entry, which is how a route says a key goes: the
            // symbolic font of `doc/adr/3125` states no `/Encoding`.
            if matches!(value, Object::Null) {
                if let Ok(key) = std::str::from_utf8(key.as_bytes()) {
                    out.remove(key);
                }
            } else {
                out.insert(key.clone(), value.clone());
            }
        }
        true
    }

    /// Puts a reference to its own object where each font written directly inside a resource
    /// dictionary stood, the object being the dictionary with the entries it gained
    /// ([`super::super::fonts::gains`], `doc/adr/2162`).
    ///
    /// **Descended, and matched by value.** The survey met the font as a value inside whatever
    /// dictionary holds the resources — a page, a form's stream dictionary, a resource dictionary
    /// of its own, an inherited one a page is given — so every dictionary and array inside this
    /// object is searched, and a dictionary equal to one written out is the font. Equal
    /// dictionaries are one font by §7.3.10's equivalence, so they share the one object.
    pub(super) fn reference_direct_fonts(
        &self,
        out: &mut Dictionary,
        applied: &mut BTreeMap<Rewrite, usize>,
    ) -> bool {
        if !self.wants(Rewrite::SubstituteFontProgram) {
            return false;
        }
        let Some(direct) = self
            .substitutes
            .map(|substitutes| &substitutes.direct)
            .filter(|direct| !direct.is_empty())
        else {
            return false;
        };
        let written = referenced_in_dictionary(out, direct, 0);
        for _ in 0..written {
            count(applied, Rewrite::SubstituteFontProgram);
        }
        written > 0
    }

    /// A graphics state's halftone entries ISO 19005 section 6.2.5 forbids, and a PDF/A output
    /// intent's missing profile (`doc/adr/2034`, `doc/adr/2035`).
    pub(super) fn halftone_and_intent_entries(
        &self,
        id: ObjectId,
        out: &mut Dictionary,
        applied: &mut BTreeMap<Rewrite, usize>,
    ) -> bool {
        let mut changed = false;
        // Table 57's name for the device's own halftone, where the state named a threshold one
        // (`doc/adr/2034`).
        if self.wants(Rewrite::HalftoneWrittenDefault)
            && self
                .halftone_defaults
                .is_some_and(|sites| sites.at.contains(&id))
        {
            out.insert(
                Name::new(&b"HT"[..]),
                Object::Name(Name::new(&b"Default"[..])),
            );
            count(applied, Rewrite::HalftoneWrittenDefault);
            changed = true;
        }
        for (rewrite, sites, key) in [
            (Rewrite::HalftonePhaseRemoved, self.halftone_phases, "HTP"),
            (Rewrite::HalftoneOriginRemoved, self.halftone_origins, "HTO"),
            (
                Rewrite::DestinationProfileReferenceRemoved,
                self.profile_references,
                "DestOutputProfileRef",
            ),
        ] {
            if self.wants(rewrite)
                && sites.is_some_and(|sites| sites.at.contains(&id))
                && out.remove(key).is_some()
            {
                count(applied, rewrite);
                changed = true;
            }
        }
        // A PDF/A entry written as its own object, given the profile its construction names
        // (`doc/adr/2035`).
        if self.wants(Rewrite::DestinationProfileSupplied)
            && let Some(supplied) = self
                .supplied_destination
                .filter(|supplied| supplied.at.contains(&id))
        {
            out.insert(
                Name::new(&b"DestOutputProfile"[..]),
                Object::Reference(supplied.destination),
            );
            count(applied, Rewrite::DestinationProfileSupplied);
            changed = true;
        }
        changed
    }

    /// ISO 19005-2 section 6.2.4.2 by ISO 32000-2 §8.6.5.5's Table 65, inside whatever object
    /// holds the `ICCBased` array: every object is descended, as [`Self::agree_separations`]
    /// does, because a colour space in a page's resource dictionary is reported at the page.
    pub(super) fn write_profile_alternates(
        &self,
        out: &mut Dictionary,
        applied: &mut BTreeMap<Rewrite, usize>,
    ) -> bool {
        if !self.wants(Rewrite::ProfileAlternateWritten) {
            return false;
        }
        let Some(alternates) = self.profile_alternates else {
            return false;
        };
        let written = super::super::icc::write_alternates_in(self.document, out, alternates, 0);
        for _ in 0..written {
            count(applied, Rewrite::ProfileAlternateWritten);
        }
        written > 0
    }

    /// ISO 19005-2 section 6.2.4.4 and ISO 19005-4 section 6.2.4.4, inside whatever object holds
    /// the `Separation` array.
    ///
    /// Descended rather than edited at the top level, for [`Self::write_colorants`]' reason: a
    /// colour space written in a page's resource dictionary is reported at the page. Unlike that
    /// one this reaches **every** object rather than the ones a finding named, and it has to: the
    /// arrays that need rewriting are the ones that *disagree* with the chosen definition, and a
    /// finding names only the later array of each disagreeing pair.
    pub(super) fn agree_separations(
        &self,
        out: &mut Dictionary,
        applied: &mut BTreeMap<Rewrite, usize>,
    ) -> bool {
        if !self.wants(Rewrite::SeparationAgreed) || self.remedies.separations.is_empty() {
            return false;
        }
        let reached = sites::agree_separations(self.document, out, &self.remedies.separations, 0);
        for _ in 0..reached.len() {
            count(applied, Rewrite::SeparationAgreed);
        }
        !reached.is_empty()
    }

    /// ISO 19005-2 section 6.2.4.4 and ISO 19005-4 section 6.2.4.4, inside the object the
    /// validator named.
    ///
    /// `doc/pdf-a-mitigations.md` section 13.3.1's lesson: a colour space is reported at the
    /// object it is *written in*, which for a space defined in a page's resource dictionary is
    /// the page. So the object is descended rather than edited at its top level, and
    /// [`super::super::sites::place_colorants`] is the same placement the preparation already proved
    /// reaches every colourant it promised.
    pub(super) fn write_colorants(
        &self,
        id: ObjectId,
        out: &mut Dictionary,
        applied: &mut BTreeMap<Rewrite, usize>,
    ) -> bool {
        if !self.wants(Rewrite::SpotColorantEntry) {
            return false;
        }
        let Some(entries) = self
            .colorants
            .and_then(|written| written.at.get(&id).or_else(|| written.inherited.get(&id)))
        else {
            return false;
        };
        let placed = sites::place_colorants(self.document, out, entries, 0);
        for _ in 0..placed.len() {
            count(applied, Rewrite::SpotColorantEntry);
        }
        !placed.is_empty()
    }

    /// ISO 19005-2 section 6.2.3 and ISO 19005-4 section 6.2.3, at one output intent object.
    ///
    /// The entries written directly inside the catalog's array are corrected by
    /// [`Self::rewrite_catalog`] instead, because there is no object of their own to reach.
    pub(super) fn share_destination_profile(
        &self,
        id: ObjectId,
        out: &mut Dictionary,
        applied: &mut BTreeMap<Rewrite, usize>,
    ) -> bool {
        if !self.wants(Rewrite::SharedDestinationProfile) {
            return false;
        }
        let Some(shared) = self.shared_profile else {
            return false;
        };
        if !shared.at.contains(&id) {
            return false;
        }
        out.insert(
            Name::new(&b"DestOutputProfile"[..]),
            Object::Reference(shared.profile),
        );
        count(applied, Rewrite::SharedDestinationProfile);
        true
    }

    /// An entry of the catalog's array that names the replaced destination profile names the one
    /// written for it, at the output intent's own object (ADR 10694).
    pub(super) fn name_the_replacement(
        &self,
        id: ObjectId,
        out: &mut Dictionary,
        applied: &mut BTreeMap<Rewrite, usize>,
    ) -> bool {
        let named = self
            .replaced_destination
            .filter(|_| self.wants(Rewrite::DestinationProfileReplaced))
            .filter(|replaced| {
                replaced.intents.contains(&id)
                    && out.get("DestOutputProfile") == Some(&Object::Reference(replaced.at))
            });
        let Some(replaced) = named else {
            return false;
        };
        out.insert(
            Name::new(&b"DestOutputProfile"[..]),
            Object::Reference(replaced.to),
        );
        count(applied, Rewrite::DestinationProfileReplaced);
        true
    }

    /// ISO 19005-4 section 6.2.3, at one output intent object a page's own array lists or at the
    /// page whose array holds an entry written directly inside it.
    pub(super) fn share_page_destination_profiles(
        &self,
        id: ObjectId,
        out: &mut Dictionary,
        applied: &mut BTreeMap<Rewrite, usize>,
    ) -> bool {
        if !self.wants(Rewrite::PageSharedDestinationProfile) {
            return false;
        }
        let Some(shared) = self.page_profiles else {
            return false;
        };
        let mut changed = false;
        // An intent the catalog's own sharing repoints is written there; the preparation proved
        // both arrays point it at the same object, so it is counted once.
        let catalog_wrote = self
            .wants(Rewrite::SharedDestinationProfile)
            .then_some(self.shared_profile)
            .flatten()
            .is_some_and(|catalog| catalog.at.contains(&id));
        if let Some(profile) = shared.at.get(&id)
            && !catalog_wrote
        {
            out.insert(
                Name::new(&b"DestOutputProfile"[..]),
                Object::Reference(*profile),
            );
            count(applied, Rewrite::PageSharedDestinationProfile);
            changed = true;
        }
        if let Some(entries) = shared.arrays.get(&id) {
            out.insert(
                Name::new(&b"OutputIntents"[..]),
                Object::Array(entries.clone().into()),
            );
            count(applied, Rewrite::PageSharedDestinationProfile);
            changed = true;
        }
        changed
    }

    /// ISO 19005-2 section 6.2.11.6 and ISO 19005-4 section 6.2.10.6's two font-dictionary rows,
    /// written at the fonts [`mod@super::super::sites`] proved the change safe for.
    ///
    /// **Nothing is decided here.** Which fonts are symbolic is the validator's reading of the
    /// descriptor's flags, and whether the new value leaves every code on the glyph it already
    /// reached was settled by the preparation — a font that failed that comparison never reaches
    /// this walk, because the requirement is refused and no file is written.
    ///
    /// The value written for a non-symbolic font is the producer's own encoding dictionary where
    /// they wrote one, with its `/BaseEncoding` restated. An encoding dictionary the file held
    /// indirectly is written directly into this font, which changes the object graph and not one
    /// name a code resolves through: another font sharing that object goes on sharing it, and
    /// this one now states the same entries with one name corrected.
    pub(super) fn restate_truetype_encoding(
        &self,
        id: ObjectId,
        out: &mut Dictionary,
        applied: &mut BTreeMap<Rewrite, usize>,
    ) -> bool {
        let mut changed = false;
        if self.wants(Rewrite::SymbolicTrueTypeEncodingRemoved)
            && self
                .symbolic_encodings
                .is_some_and(|sites| sites.at.contains(&id))
            && out.remove("Encoding").is_some()
        {
            // The map the removal leaves the font owing, where it owes one (`doc/adr/4917`).
            if let Some((at, _)) = self
                .symbolic_encodings
                .and_then(|sites| sites.to_unicode.get(&id))
            {
                out.insert(Name::new(&b"ToUnicode"[..]), Object::Reference(*at));
            }
            count(applied, Rewrite::SymbolicTrueTypeEncodingRemoved);
            changed = true;
        }
        if self.wants(Rewrite::StandardTrueTypeEncoding)
            && self
                .standard_encodings
                .is_some_and(|encodings| encodings.write_into(id, out))
        {
            count(applied, Rewrite::StandardTrueTypeEncoding);
            changed = true;
        }
        if self.wants(Rewrite::StandardRouteNames)
            && let Some(value) = self.standard_route.and_then(|names| names.at.get(&id))
        {
            out.insert(Name::new(&b"Encoding"[..]), value.clone());
            count(applied, Rewrite::StandardRouteNames);
            changed = true;
        }
        // One set of objects carries both rewrites: a font given a `.notdef` glyph is a font
        // whose `cmap` is restated, and either decision writes it (`doc/adr/2543`).
        let given = self.wants(Rewrite::NotdefGlyphGiven)
            && self
                .cmap_restated
                .is_some_and(|restated| restated.notdef_given.contains(&id));
        if (self.wants(Rewrite::TrueTypeCmapRestated) || given)
            && let Some(descriptor) = self
                .cmap_restated
                .and_then(|restated| restated.descriptors.get(&id))
        {
            out.remove("Encoding");
            out.insert(
                Name::new(&b"FontDescriptor"[..]),
                Object::Reference(*descriptor),
            );
            self.restated_font_map(id, out);
            if self.wants(Rewrite::TrueTypeCmapRestated) {
                count(applied, Rewrite::TrueTypeCmapRestated);
            }
            if given {
                count(applied, Rewrite::NotdefGlyphGiven);
            }
            changed = true;
        }
        // A `CIDFontType2` descendant names the program given the glyphs through its new
        // descriptor, and the CIDs reach them through its restated map (`doc/adr/2556`). Written
        // after `write_cid_to_gid_map`, which runs before this, so the stream is what stands.
        if self.wants(Rewrite::NotdefGlyphGiven)
            && let Some((descriptor, map)) = self
                .cmap_restated
                .and_then(|restated| restated.descendants.get(&id))
        {
            out.insert(
                Name::new(&b"FontDescriptor"[..]),
                Object::Reference(*descriptor),
            );
            out.insert(Name::new(&b"CIDToGIDMap"[..]), Object::Reference(*map));
            count(applied, Rewrite::NotdefGlyphGiven);
            changed = true;
        }
        // A `CIDFontType0` descendant names the CID-keyed CFF program given the glyphs through its
        // new descriptor, and the CIDs reach them through the program's own charset
        // (`doc/adr/2598`).
        if self.wants(Rewrite::NotdefGlyphGiven)
            && let Some(descriptor) = self
                .cmap_restated
                .and_then(|restated| restated.cid_cff.get(&id))
        {
            out.insert(
                Name::new(&b"FontDescriptor"[..]),
                Object::Reference(*descriptor),
            );
            count(applied, Rewrite::NotdefGlyphGiven);
            changed = true;
        }
        changed |= self.send_cid_0_to_fresh_cid(id, out);
        // A simple CFF font names the program given the glyphs through its new descriptor, and a
        // code given a fresh name reaches it through the restated encoding (`doc/adr/2578`).
        if self.wants(Rewrite::NotdefGlyphGiven)
            && let Some((descriptor, encoding)) = self
                .cmap_restated
                .and_then(|restated| restated.cff.get(&id))
        {
            out.insert(
                Name::new(&b"FontDescriptor"[..]),
                Object::Reference(*descriptor),
            );
            if let Some(encoding) = encoding {
                out.insert(Name::new(&b"Encoding"[..]), encoding.clone());
            }
            count(applied, Rewrite::NotdefGlyphGiven);
            changed = true;
        }
        changed | self.rename_type3_glyphs(id, out, applied)
    }

    /// A Type 3 font's `/Encoding` and `/CharProcs` as one of the two rewrites that name its glyphs
    /// afresh states them: the `.notdef` rename (ADR 1942) or the procedures given to codes it did
    /// not describe (`super::super::type3_glyphs`, ADR 2918). `Prepared::obstacle` refuses the
    /// second for a font the first writes, so at most one applies; `true` where `out` changed.
    fn rename_type3_glyphs(
        &self,
        id: ObjectId,
        out: &mut Dictionary,
        applied: &mut BTreeMap<Rewrite, usize>,
    ) -> bool {
        let renamed = [
            (
                Rewrite::Type3NotdefRenamed,
                self.type3_notdef.and_then(|renames| renames.at.get(&id)),
            ),
            (
                Rewrite::Type3GlyphDescribed,
                self.type3_glyphs
                    .and_then(|described| described.at.get(&id)),
            ),
        ];
        let mut changed = false;
        for (rewrite, given) in renamed {
            if let Some((encoding, procedures)) = given.filter(|_| self.wants(rewrite)) {
                out.insert(Name::new(&b"Encoding"[..]), encoding.clone());
                out.insert(Name::new(&b"CharProcs"[..]), procedures.clone());
                count(applied, rewrite);
                changed = true;
            }
        }
        changed
    }

    /// The `/ToUnicode` a font whose program's `cmap` is restated owes once its `/Encoding` is
    /// removed, where it owes one (`doc/adr/5038`).
    fn restated_font_map(&self, id: ObjectId, out: &mut Dictionary) {
        if let Some(map) = self
            .cmap_restated
            .and_then(|restated| restated.to_unicode.get(&id))
        {
            out.insert(Name::new(&b"ToUnicode"[..]), Object::Reference(*map));
        }
    }

    /// A `Type0` font that showed CID 0 sends that code to a fresh CID through its embedded
    /// `CMap`, and its descendant states the fresh CID's width (`doc/adr/2622`); `true` where
    /// `out` changed.
    fn send_cid_0_to_fresh_cid(&self, id: ObjectId, out: &mut Dictionary) -> bool {
        if !self.wants(Rewrite::NotdefGlyphGiven) {
            return false;
        }
        let Some(restated) = self.cmap_restated else {
            return false;
        };
        let mut changed = false;
        if let Some((cmap, _)) = restated.fresh_cids.get(&id) {
            out.insert(Name::new(&b"Encoding"[..]), Object::Reference(*cmap));
            changed = true;
        }
        if let Some(widths) = restated.widths.get(&id) {
            out.insert(Name::new(&b"W"[..]), widths.clone());
            changed = true;
        }
        changed
    }

    /// §8.6.5.8's answer, written into every entry inside this object that stated a name it does
    /// not define.
    ///
    /// **Inside the object rather than on its top-level dictionary**, and that is not a detail:
    /// `pdf_archive` reports a dictionary at the object it is written in, so a resource
    /// dictionary a page states directly carries its graphics states at the page's own object
    /// number. An edit that looked only at the dictionary the number names would fix nothing
    /// there and leave the requirement failed.
    ///
    /// The two keys are guarded differently, because neither is unambiguous. `/RI` is a graphics
    /// state parameter in §8.4.5's Table 57 and a push button's rollover icon in Table 192, so it
    /// is restated only in a dictionary that [`Held`] makes a graphics state, and there any value
    /// outside §8.6.5.8's four names is the one this requirement is about. `/Intent` is an image
    /// `XObject`'s in §8.9.5.1's Table 87 **and** an optional content group's in §8.11.2.3,
    /// where its values are `View` and `Design` — so it is restated only where the dictionary
    /// states `/Subtype /Image`, which is the validator's own test.
    pub(super) fn restate_rendering_intent(
        &self,
        id: ObjectId,
        out: &mut Dictionary,
        applied: &mut BTreeMap<Rewrite, usize>,
    ) -> bool {
        if !self.wants(Rewrite::RenderingIntent)
            || !self
                .rendering_intents
                .is_some_and(|sites| sites.at.contains(&id))
        {
            return false;
        }
        let mut places = 0usize;
        let held = if self
            .rendering_intents
            .is_some_and(|sites| sites.tables.contains(&id))
        {
            Held::StateTable
        } else {
            Held::TopLevel
        };
        self.restate_inside(out, Entry::RenderingIntent, 0, &mut places, held);
        for _ in 0..places {
            count(applied, Rewrite::RenderingIntent);
        }
        places > 0
    }

    /// §8.4.1's Table 57 answer, written wherever inside this object the entry was an array of
    /// names it does not define, and this reader's, `Normal`, where it was a bare name the
    /// standard does not define (`doc/adr/3643`).
    ///
    /// [`Self::restate_rendering_intent`]'s reason for descending, and `/BM` needs no guard of
    /// its own: §8.4.1's Table 57 is the only place the base standard gives the key, and an array
    /// with no recognised name in it means `Normal` to a reader wherever it is written.
    pub(super) fn restate_blend_mode(
        &self,
        id: ObjectId,
        out: &mut Dictionary,
        applied: &mut BTreeMap<Rewrite, usize>,
    ) -> bool {
        if !self.wants(Rewrite::BlendModeNormal)
            || !self.blend_modes.is_some_and(|sites| sites.at.contains(&id))
        {
            return false;
        }
        let mut places = 0usize;
        self.restate_inside(out, Entry::BlendMode, 0, &mut places, Held::TopLevel);
        for _ in 0..places {
            count(applied, Rewrite::BlendModeNormal);
        }
        places > 0
    }

    /// One dictionary and everything written inside it, with `entry` restated where it is wrong.
    ///
    /// References are **not** followed, for the reason `pdf_archive`'s own walk does not follow
    /// them: a dictionary written as its own object is reported at that object and is reached by
    /// this rewrite there.
    fn restate_inside(
        &self,
        dict: &mut Dictionary,
        entry: Entry,
        depth: usize,
        places: &mut usize,
        held: Held,
    ) {
        if depth >= sites::MAX_ENTRY_DEPTH {
            return;
        }
        if let Some((key, value)) = self.restated_entry(dict, entry, held) {
            dict.insert(Name::new(key.as_bytes()), value);
            *places = places.saturating_add(1);
        }
        let deeper = depth.saturating_add(1);
        let inside: Vec<(Name, Object)> = dict
            .iter()
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect();
        for (key, value) in inside {
            let child = match (held, key.as_bytes()) {
                (Held::StateTable, _) => Held::State,
                (_, b"ExtGState") => Held::StateTable,
                _ => Held::Elsewhere,
            };
            let mut value = value;
            if self.restate_value(&mut value, entry, deeper, places, child) {
                dict.insert(key, value);
            }
        }
    }

    /// One value inside a dictionary, and whether the restating changed it.
    fn restate_value(
        &self,
        value: &mut Object,
        entry: Entry,
        depth: usize,
        places: &mut usize,
        held: Held,
    ) -> bool {
        let before = *places;
        match value {
            Object::Dictionary(dict) => self.restate_inside(dict, entry, depth, places, held),
            Object::Array(items) => {
                for item in std::sync::Arc::make_mut(items).iter_mut() {
                    self.restate_value(
                        item,
                        entry,
                        depth.saturating_add(1),
                        places,
                        Held::Elsewhere,
                    );
                }
            }
            _ => {}
        }
        *places > before
    }

    /// The entry this dictionary states wrongly, and what it is to state instead.
    fn restated_entry(
        &self,
        dict: &Dictionary,
        entry: Entry,
        held: Held,
    ) -> Option<(&'static str, Object)> {
        match entry {
            Entry::RenderingIntent => {
                let key = if dict.get("RI").is_some()
                    && (matches!(held, Held::TopLevel | Held::State)
                        || self.subtype_is_named(dict, "Type", b"ExtGState"))
                {
                    "RI"
                } else if dict.get("Intent").is_some() && self.subtype_is(dict, b"Image") {
                    "Intent"
                } else {
                    return None;
                };
                let stated = self.document.get_key(dict, key);
                let defined = stated
                    .as_name()
                    .is_some_and(|name| RENDERING_INTENTS.contains(&name.as_bytes()));
                (!defined).then(|| (key, Object::Name(Name::new(RELATIVE_COLORIMETRIC))))
            }
            Entry::BlendMode => {
                dict.get("BM")?;
                let undefined = match self.document.get_key(dict, "BM") {
                    Object::Array(names) => names
                        .iter()
                        .all(|name| !sites::is_blend_mode(&self.document.resolve(name))),
                    // A bare name the standard does not define, which this reader draws as
                    // `Normal`; `sites::blend_modes` admits one only where the row costs
                    // `content-as-drawn` (`doc/adr/3643`).
                    name @ Object::Name(_) => !sites::is_blend_mode(&name),
                    _ => false,
                };
                undefined.then(|| ("BM", Object::Name(Name::new(&b"Normal"[..]))))
            }
        }
    }

    /// A font descriptor's `/Ascent` and `/Descent` written as the font states them, where the
    /// file departs from ISO 32000-2 Table 120 (`super::super::base_standard::descriptor_extents`,
    /// ADR 6494).
    ///
    /// Part of section 5.1's whole-file rewrite, which loses nothing, and counted as it is.
    /// **Written whichever loss the row's decision names beside it**: an operator written as drawn
    /// or a damaged stream restated answers its own class and leaves the descriptor's (ADR 9557).
    /// The map is empty where the row did not ask, and a refused row writes no file. The output's own check holds the write to having reached every descriptor the log named.
    pub(super) fn restate_descriptor_extent(&self, id: ObjectId, out: &mut Dictionary) -> bool {
        let Some(entries) = self
            .damaged_data
            .and_then(|answered| answered.descriptors.get(&id))
        else {
            return false;
        };
        for (key, value) in entries.iter() {
            out.insert(key.clone(), value.clone());
        }
        true
    }

    /// The entry naming a damaged program no page shows text with, removed from the descriptor that
    /// holds it — an object of its own, or written directly inside its font (ADR 9815).
    pub(super) fn remove_unshown_programs(
        &self,
        out: &mut Dictionary,
        applied: &mut BTreeMap<Rewrite, usize>,
    ) -> bool {
        if self.unshown_programs.is_empty() || !self.wants(Rewrite::UnshownProgramRemoved) {
            return false;
        }
        let Some((edited, removed)) = self.unshown_programs.taken_from(out) else {
            return false;
        };
        *out = edited;
        for _ in 0..removed {
            count(applied, Rewrite::UnshownProgramRemoved);
        }
        true
    }

    /// A font descriptor's incomplete `/CharSet` or `/CIDSet`, removed.
    pub(super) fn remove_descriptor_sets(
        &self,
        id: ObjectId,
        out: &mut Dictionary,
        applied: &mut BTreeMap<Rewrite, usize>,
    ) -> bool {
        let Some(keys) = self
            .descriptor_sets
            .filter(|_| self.wants(Rewrite::DescriptorSetRemoved))
            .and_then(|sets| sets.at.get(&id))
        else {
            return false;
        };
        let mut changed = false;
        for key in keys {
            if out.remove(key).is_some() {
                count(applied, Rewrite::DescriptorSetRemoved);
                changed = true;
            }
        }
        changed
    }

    /// ISO 32000-1's default for `/CIDToGIDMap`, written where `sites::cid_to_gid_maps` found
    /// the entry absent and that edition describing the file.
    ///
    /// Into the `CIDFont` where it is an object of its own, and into each `CIDFont` written
    /// directly inside an object `sites::cid_to_gid_maps` named a holder (ADRs 2432, 2722).
    pub(super) fn write_cid_to_gid_map(
        &self,
        id: ObjectId,
        out: &mut Dictionary,
        applied: &mut BTreeMap<Rewrite, usize>,
    ) -> bool {
        let identity = || Object::Name(Name::new(&b"Identity"[..]));
        if !self.wants(Rewrite::CidToGidIdentity) {
            return false;
        }
        let Some(sites) = self.cid_to_gid else {
            return false;
        };
        // A name other than `Identity` is replaced by the map stream the substitution writes with
        // the program drawing the nothing the window drew (ADR 7382): counted here, as the row's
        // answer, and written by the substitution's gains.
        if sites.refused.contains_key(&id) {
            if self
                .substitutes
                .and_then(|substitutes| substitutes.described.get(&id))
                .is_some_and(|gains| gains.get("CIDToGIDMap").is_some())
            {
                count(applied, Rewrite::CidToGidIdentity);
            }
            return false;
        }
        if sites.at.contains(&id) {
            // A map the substitution writes for this `CIDFont` is the one its new program is
            // reached through (ADRs 2807, 2830), and it names an object only the output holds, so
            // reading it through the source would find nothing there and write over it.
            let mapped_by_the_substitution = self
                .substitutes
                .and_then(|substitutes| substitutes.described.get(&id))
                .is_some_and(|gains| gains.get("CIDToGIDMap").is_some());
            // A `CIDFont` the substitution wrote as a `CIDFontType0`, over a face that is no
            // TrueType program, is no Type 2 `CIDFont` any more, and ISO 32000-1:2008's Table 117
            // permits the entry only in one (ADR 5869).
            let still_type2 = self
                .document
                .get_key(out, "Subtype")
                .as_name()
                .is_some_and(|name| name.as_bytes() == b"CIDFontType2");
            if mapped_by_the_substitution
                || !still_type2
                || !self.document.get_key(out, "CIDToGIDMap").is_null()
            {
                return false;
            }
            out.insert(Name::new(&b"CIDToGIDMap"[..]), identity());
            count(applied, Rewrite::CidToGidIdentity);
            return true;
        }
        if !sites.holders.contains(&id) {
            return false;
        }
        let Some((mapped, fonts)) = sites::mapped_cid_fonts(self.document, out) else {
            return false;
        };
        *out = mapped;
        for _ in 0..fonts {
            count(applied, Rewrite::CidToGidIdentity);
        }
        true
    }

    /// §9.6.2.1's Table 109 `/Type`, written as `Font` into each font dictionary
    /// `sites::font_types` found stating no `/Type` or another name, and into each font written
    /// directly inside an object it named a holder, save one the substitution writes out as an
    /// object of its own, where `fonts::gains` states it (`doc/adr/2608`).
    ///
    /// The value is the one the four font tables admit, so a name the producer wrote there is
    /// replaced rather than kept: the entry holds one value, and the tables rule out every other.
    pub(super) fn state_font_type(
        &self,
        id: ObjectId,
        out: &mut Dictionary,
        applied: &mut BTreeMap<Rewrite, usize>,
    ) -> bool {
        let Some(sites) = self
            .font_types
            .filter(|_| self.wants(Rewrite::FontTypeStated))
        else {
            return false;
        };
        let mut changed = false;
        // A direct font the substitution writes out is found again by its value and typed there.
        let written_out = self
            .substitutes
            .filter(|_| self.wants(Rewrite::SubstituteFontProgram))
            .map_or(&NO_DIRECT_FONTS, |substitutes| &substitutes.direct);
        if sites.holders.contains(&id)
            && let Some((typed, fonts)) = sites::typed_fonts(self.document, out, written_out, 0)
        {
            *out = typed;
            for _ in 0..fonts {
                count(applied, Rewrite::FontTypeStated);
            }
            changed = true;
        }
        if sites.at.contains(&id) {
            out.insert(
                Name::new(&b"Type"[..]),
                Object::Name(Name::new(&b"Font"[..])),
            );
            count(applied, Rewrite::FontTypeStated);
            changed = true;
        }
        changed
    }

    /// §9.6.2.1's Table 109 `/BaseFont`, and Table 120's `/FontName` beside it, written as the
    /// name `base_font_names::restated` read from the embedded program (ADR 3395).
    pub(super) fn name_base_font(
        &self,
        id: ObjectId,
        out: &mut Dictionary,
        applied: &mut BTreeMap<Rewrite, usize>,
    ) -> bool {
        let Some(restated) = self
            .base_font_names
            .filter(|_| self.wants(Rewrite::BaseFontNamed))
        else {
            return false;
        };
        let mut changed = false;
        for (key, names) in [
            (&b"BaseFont"[..], &restated.base_fonts),
            (&b"FontName"[..], &restated.font_names),
        ] {
            if let Some(name) = names.get(&id) {
                out.insert(Name::new(key), Object::Name(name.clone()));
                count(applied, Rewrite::BaseFontNamed);
                changed = true;
            }
        }
        changed
    }

    /// The named resource entries `unreferenced::removal` found, removed from the object each is
    /// written in (ADR 3410).
    pub(super) fn remove_unreferenced_resources(
        &self,
        id: ObjectId,
        out: &mut Dictionary,
        applied: &mut BTreeMap<Rewrite, usize>,
    ) -> bool {
        let Some(entries) = self
            .unreferenced
            .filter(|_| self.wants(Rewrite::UnreferencedResourceRemoved))
            .and_then(|removal| removal.at.get(&id))
        else {
            return false;
        };
        let mut changed = false;
        for (through, name) in entries {
            if let Some(without) = super::super::unreferenced::without(out, through, name) {
                *out = without;
                count(applied, Rewrite::UnreferencedResourceRemoved);
                changed = true;
            }
        }
        changed
    }

    /// A `CIDFont` whose program was written CID-keyed states no `/CIDToGIDMap`: the program's
    /// charset states what the map stated (ADR 3446). Counted with the program, not again here.
    pub(super) fn remove_rekeyed_map(
        &self,
        id: ObjectId,
        out: &mut Dictionary,
        _applied: &mut BTreeMap<Rewrite, usize>,
    ) -> bool {
        if !self.wants(Rewrite::CidKeyedProgramWritten)
            || !self
                .cid_keyed_programs
                .is_some_and(|rekeyed| rekeyed.cidfonts.contains(&id))
        {
            return false;
        }
        out.remove("CIDToGIDMap").is_some()
    }

    /// The `/CIDToGIDMap` ISO 32000-1:2008's Table 117 does not permit, removed from each `CIDFont`
    /// `sites::cid_to_gid_maps_removed` found (ADR 5869): from the `CIDFont` where it is an object
    /// of its own, and from each `CIDFont` written directly inside an object it named a holder
    /// (ADR 9224).
    ///
    /// Read on `out`, the dictionary as the rewrites before this one left it: a Type 2 `CIDFont`
    /// the substitution has embedded a TrueType program in keeps the map that substitution wrote,
    /// since the table permits it there, and one it wrote as a `CIDFontType0` loses it.
    pub(super) fn remove_cid_to_gid_map(
        &self,
        id: ObjectId,
        out: &mut Dictionary,
        applied: &mut BTreeMap<Rewrite, usize>,
    ) -> bool {
        let Some(removals) = self
            .cid_to_gid_removed
            .filter(|_| self.wants(Rewrite::CidToGidMapRemoved))
        else {
            return false;
        };
        if removals.holders.contains(&id) {
            let Some((removed, fonts)) = sites::direct_maps_removed(self.document, out) else {
                return false;
            };
            *out = removed;
            for _ in 0..fonts {
                count(applied, Rewrite::CidToGidMapRemoved);
            }
            return true;
        }
        if !removals.at.contains(&id) {
            return false;
        }
        let substituted = self
            .substitutes
            .filter(|_| self.wants(Rewrite::SubstituteFontProgram))
            .is_some_and(|substitutes| substitutes.at.contains_key(&id));
        let written_type2 = out
            .get("Subtype")
            .and_then(Object::as_name)
            .is_some_and(|name| name.as_bytes() == b"CIDFontType2");
        if substituted && written_type2 {
            return false;
        }
        if out.remove("CIDToGIDMap").is_none() {
            return false;
        }
        count(applied, Rewrite::CidToGidMapRemoved);
        true
    }

    /// A font or encoding dictionary whose maps this reader read past, written as it read them
    /// (`super::super::font_maps`, ADR 3570): the entries it removes go, and a restated
    /// `/Differences` or `/Encoding` replaces the producer's; every other entry `out` holds by
    /// now is kept. A font written directly inside `out` is restated there (ADR 3794), save one the
    /// substitution writes out as an object of its own, found again by its value.
    pub(super) fn restate_font_maps(
        &self,
        id: ObjectId,
        out: &mut Dictionary,
        applied: &mut BTreeMap<Rewrite, usize>,
    ) -> bool {
        let Some(restated) = self
            .font_maps
            .filter(|_| self.wants(Rewrite::FontMapsAsRead))
        else {
            return false;
        };
        let mut changed = false;
        if restated.holders.contains(&id) {
            let written_out = self
                .substitutes
                .filter(|_| self.wants(Rewrite::SubstituteFontProgram))
                .map_or(&NO_DIRECT_FONTS, |substitutes| &substitutes.direct);
            let document = self.document;
            let edit = |font: &Dictionary| {
                super::super::font_maps::direct_as_read(document, font).map(|read| {
                    let mut font = font.clone();
                    maps_written(&mut font, &read);
                    font
                })
            };
            if let Some((edited, fonts)) = sites::fonts_inside_edited(out, &edit, written_out) {
                *out = edited;
                for _ in 0..fonts {
                    count(applied, Rewrite::FontMapsAsRead);
                }
                changed = true;
            }
        }
        if let Some(read) = restated.dictionaries.get(&id) {
            maps_written(out, read);
            count(applied, Rewrite::FontMapsAsRead);
            changed = true;
        }
        changed
    }

    /// §9.6.2.1's Table 109 `/Subtype`, written as the kind `font_subtypes::stated` read from the
    /// font's embedded program's filing under §9.9's Table 124 (ADR 3409).
    pub(super) fn state_font_subtype(
        &self,
        id: ObjectId,
        out: &mut Dictionary,
        applied: &mut BTreeMap<Rewrite, usize>,
    ) -> bool {
        let Some(kind) = self
            .font_subtypes
            .filter(|_| self.wants(Rewrite::FontSubtypeStated))
            .and_then(|stated| stated.subtypes.get(&id))
        else {
            return false;
        };
        out.insert(Name::new(&b"Subtype"[..]), Object::Name(kind.clone()));
        count(applied, Rewrite::FontSubtypeStated);
        true
    }

    /// The default colour spaces this conversion writes, in the order they are written: the rewrite
    /// that asks for each, its entry of §8.6.5.6 and the space it names.
    pub(super) fn defaults_written(&self) -> [Option<(Rewrite, &'static str, ObjectId)>; 5] {
        let cmyk = self
            .default_cmyk
            .filter(|_| self.wants(Rewrite::DefaultCmyk))
            .map(|default| (Rewrite::DefaultCmyk, "DefaultCMYK", default.space));
        let rgb = self
            .default_rgb
            .filter(|_| self.wants(Rewrite::DefaultRgb))
            .map(|default| (Rewrite::DefaultRgb, "DefaultRGB", default.space));
        let gray = self
            .default_gray
            .filter(|_| self.wants(Rewrite::DefaultGray))
            .map(|default| (Rewrite::DefaultGray, "DefaultGray", default.space));
        // The preparation builds at most one of the two `/DefaultCMYK` constructions, so the key
        // is never asked for twice (`doc/adr/2130`).
        let supplied = self
            .supplied_cmyk
            .filter(|_| self.wants(Rewrite::SuppliedDefaultCmyk))
            .map(|default| (Rewrite::SuppliedDefaultCmyk, "DefaultCMYK", default.space));
        // The destination profile this reader drew through, moved here from the output intent: first,
        // because a default already written is never written over, and this one is what drew the
        // page (ADR 9816).
        let moved = self
            .replaced_destination
            .filter(|_| self.wants(Rewrite::DestinationProfileReplaced))
            .and_then(|replaced| replaced.rejected.as_ref())
            .and_then(|rejected| rejected.moved.as_ref())
            .map(|default| {
                (
                    Rewrite::DestinationProfileReplaced,
                    default.key,
                    default.space,
                )
            });
        [moved, cmyk, supplied, rgb, gray]
    }

    /// §8.6.5.6's `/DefaultCMYK`, `/DefaultRGB` and `/DefaultGray`, each written
    /// wherever [`DefaultSites`] found a place for it, where this conversion writes it.
    ///
    /// Four places, and they are one rule read through four shapes a document can take: the
    /// `/ColorSpace` subdictionary itself where it is an object, the resource dictionary where
    /// that subdictionary is direct or absent, the holder where the resource dictionary itself is
    /// direct, and a page that has no resource dictionary of its own at all.
    ///
    /// **An entry the producer already wrote is never replaced.** A default in the file is the
    /// producer saying how their device colour is to be read, and overwriting it would be
    /// changing what the file says rather than adding what ISO 19005 requires it to say. Where
    /// such an entry is one the clause does not license, the requirement stays failed and
    /// `doc/adr/0947`'s third stage refuses to write the file.
    ///
    pub(super) fn write_defaults(
        &self,
        id: ObjectId,
        out: &mut Dictionary,
        applied: &mut BTreeMap<Rewrite, usize>,
    ) -> bool {
        let defaults = self.defaults_written();
        let mut changed = false;
        // The profile that drew this page's colours, before any default of the whole document: the
        // first one written is the one that stays (ADR 10695).
        if self.wants(Rewrite::PageSharedDestinationProfile)
            && let Some((own, sites)) = self.page_profiles.and_then(|found| found.default_at(id))
        {
            if write_default(sites, id, out, own.key, own.space) {
                count(applied, Rewrite::PageSharedDestinationProfile);
            }
            changed = true;
        }
        for (rewrite, key, space) in defaults.into_iter().flatten() {
            if write_default(&self.sites.defaults, id, out, key, space) {
                count(applied, rewrite);
                changed = true;
            }
        }
        // A page given an inherited dictionary whose own `/ColorSpace` is another object has
        // still been changed: the entry itself goes into that object.
        changed
            || defaults.iter().any(Option::is_some) && self.sites.defaults.pages.contains_key(&id)
    }

    /// A form's resource dictionary holding the default colour spaces `stated`, and each default this
    /// conversion writes for a family they leave out.
    pub(super) fn with_the_defaults(&self, stated: Dictionary) -> Dictionary {
        let mut spaces = stated;
        for (_, key, space) in self.defaults_written().into_iter().flatten() {
            if spaces.get(key).is_none() {
                spaces.insert(Name::new(key.as_bytes()), Object::Reference(space));
            }
        }
        let mut resources = Dictionary::new();
        resources.insert(Name::new(&b"ColorSpace"[..]), Object::Dictionary(spaces));
        resources
    }

    /// ISO 19005-2 section 6.7.4 at a dictionary: the catalog's `/Lang`, a structure element's,
    /// or a property list's — the object's own or one it files under `/Properties`.
    ///
    /// Counted from the preparation by [`super::count_what_has_no_place`], since one object may hold a
    /// restated entry of each class and a stream may hold several (`doc/adr/2066`).
    pub(super) fn restate_languages(&self, id: ObjectId, out: &mut Dictionary) -> bool {
        let Some(restated) = self.languages else {
            return false;
        };
        let mut changed = false;
        if self.wants(Rewrite::CatalogLanguageRestated) && restated.catalog == Some(id) {
            out.insert(Name::new(&b"Lang"[..]), restated.catalog_value.clone());
            changed = true;
        }
        if self.wants(Rewrite::MarkedLanguagesRestated) {
            changed |= super::super::languages::apply(restated, id, out);
        }
        changed
    }
}

/// How deep [`referenced_in`] descends looking for a font written directly inside a resource
/// dictionary: past a page's or a form's `/Resources` and its `/Font` with room to spare, and a
/// bound on a hostile nesting of arrays.
const DIRECT_FONT_DEPTH: usize = 32;

/// Every font of `direct` found inside `dict`, replaced by a reference to its object; the count.
fn referenced_in_dictionary(dict: &mut Dictionary, direct: &DirectFonts, depth: usize) -> usize {
    let entries: Vec<(Name, Object)> = dict
        .iter()
        .map(|(name, value)| (name.clone(), value.clone()))
        .collect();
    let mut written: usize = 0;
    for (name, mut value) in entries {
        let here = referenced_in(&mut value, direct, depth);
        if here > 0 {
            dict.insert(name, value);
            written = written.saturating_add(here);
        }
    }
    written
}

/// [`referenced_in_dictionary`] for one value: the value itself where it is one of the fonts, and
/// what it holds otherwise.
fn referenced_in(value: &mut Object, direct: &DirectFonts, depth: usize) -> usize {
    if depth > DIRECT_FONT_DEPTH {
        return 0;
    }
    if let Object::Dictionary(dict) = &*value
        && let Some(at) = direct.find(dict).copied()
    {
        *value = Object::Reference(at);
        return 1;
    }
    match value {
        Object::Dictionary(dict) => referenced_in_dictionary(dict, direct, depth.saturating_add(1)),
        Object::Array(items) => std::sync::Arc::make_mut(items)
            .iter_mut()
            .map(|item| referenced_in(item, direct, depth.saturating_add(1)))
            .fold(0, usize::saturating_add),
        _ => 0,
    }
}

/// The four map entries of `read` written into `out`: each `read` states replaces `out`'s, and
/// each it does not is removed (`super::super::font_maps`).
fn maps_written(out: &mut Dictionary, read: &Dictionary) {
    for key in ["ToUnicode", "Encoding", "BaseEncoding", "Differences"] {
        match read.get(key) {
            Some(value) => {
                out.insert(Name::new(key.as_bytes()), value.clone());
            }
            None => {
                out.remove(key);
            }
        }
    }
}

/// Whether a resource dictionary written directly states `key` among its colour spaces.
fn spaces_state(resources: &Dictionary, key: &str) -> bool {
    resources
        .get("ColorSpace")
        .and_then(Object::as_dict)
        .is_some_and(|spaces| spaces.get(key).is_some())
}

#[cfg(test)]
mod tests {
    use pdf_syntax::object::{Dictionary, Name, Object, ObjectId};

    use super::as_cid_font_type2;

    /// A `CIDFontType0` descendant, with `map` as its `/CIDToGIDMap` where there is one.
    fn a_type0_descendant(map: Option<Object>) -> Dictionary {
        let mut dict = Dictionary::new();
        dict.insert(
            Name::new(&b"Subtype"[..]),
            Object::Name(Name::new(&b"CIDFontType0"[..])),
        );
        if let Some(map) = map {
            dict.insert(Name::new(&b"CIDToGIDMap"[..]), map);
        }
        dict
    }

    #[test]
    fn an_absent_map_is_written_as_the_identity_the_reader_read() {
        // Table 115's Identity is what this reader selected a glyf program's glyphs by under
        // CIDFontType0 with no entry, and what ISO 19005 asks a Type 2 CIDFont to state (ADR 2716).
        let mut dict = a_type0_descendant(None);
        as_cid_font_type2(&mut dict);
        assert_eq!(
            dict.get("Subtype")
                .and_then(Object::as_name)
                .map(Name::as_bytes),
            Some(&b"CIDFontType2"[..])
        );
        assert_eq!(
            dict.get("CIDToGIDMap")
                .and_then(Object::as_name)
                .map(Name::as_bytes),
            Some(&b"Identity"[..])
        );
    }

    #[test]
    fn a_stated_map_is_kept() {
        // A stream map is the one the reader already selected through, so it stands.
        let map = Object::Reference(ObjectId::new(9, 0));
        let mut dict = a_type0_descendant(Some(map.clone()));
        as_cid_font_type2(&mut dict);
        assert_eq!(dict.get("CIDToGIDMap"), Some(&map));
    }
}

/// One default, `key` naming `space`, written at `id` where the sites put one; whether it
/// was written here.
fn write_default(
    sites: &DefaultSites,
    id: ObjectId,
    out: &mut Dictionary,
    key: &str,
    space: ObjectId,
) -> bool {
    let mut keeps_the_pages = false;
    let written = if sites.spaces.contains(&id) {
        with_default(out, key, space).map(|spaces| {
            *out = spaces;
        })
    } else if sites.resources.contains(&id) {
        resources_with_default(out, key, space).map(|resources| {
            *out = resources;
        })
    } else {
        // A page that states none of its own is given one first — once, so that a second
        // default goes into the dictionary the first was written into — and the entry then
        // goes into that dictionary by the same rule as any other direct one.
        if let Some(resources) = sites.pages.get(&id)
            && out.get("Resources").is_none()
        {
            out.insert(Name::new(&b"Resources"[..]), resources.clone());
        }
        if let Some(own) = sites.unresourced.get(&id)
            && out.get("Resources").is_none()
        {
            // The page's own default answers the requirement here, with nothing added to it.
            keeps_the_pages = spaces_state(own, key);
            out.insert(
                Name::new(&b"Resources"[..]),
                Object::Dictionary(own.clone()),
            );
        }
        sites
            .direct
            .contains(&id)
            .then(|| out.get("Resources").and_then(Object::as_dict).cloned())
            .flatten()
            .and_then(|resources| resources_with_default(&resources, key, space))
            .map(|resources| {
                out.insert(Name::new(&b"Resources"[..]), Object::Dictionary(resources));
            })
    };
    written.is_some() || keeps_the_pages
}
