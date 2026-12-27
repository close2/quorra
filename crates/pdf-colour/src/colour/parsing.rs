//! Reading a colour space from a document: the family named, its dictionary, and the defaults a page overrides.

use std::sync::Arc;

use pdf_syntax::{Dictionary, Document, Name, Object, Site};

use super::entries::{icc_range, narrow, numbers, white_point};
use super::profiles::{ProfileRead, Profiles};
use super::{ColourSpace, MAX_DEPTH, Reading};
use crate::refusal::{Fallback, Refusal, Refused};

/// The largest maximum index an `Indexed` table is read for: ISO 32000-2 §8.6.6.3, "hival shall
/// be no greater than 255, which is the integer required to index a table with 8-bit index
/// values" (ADR 5808).
const MAX_HIVAL: usize = 255;

/// Whether `name` selects a colour space by itself wherever a colour space is named, and is never
/// looked up in the resources.
///
/// ISO 32000-2 §8.6.8 reserves these four of the names `cs` and `CS` take. The short `G`, `RGB` and
/// `CMYK` are §8.9.7's, for an inline image alone, so elsewhere a producer's resource of such a name
/// is that resource (ADR 10526).
#[must_use]
pub fn reserved(name: &[u8]) -> bool {
    matches!(
        name,
        b"DeviceGray" | b"DeviceRGB" | b"DeviceCMYK" | b"Pattern"
    )
}

impl ColourSpace {
    /// Resolves a colour space object.
    ///
    /// Returns `None` for a space this crate does not implement, so the caller reports it
    /// rather than guessing a colour.
    #[must_use]
    pub fn parse(document: &Document, object: &Object, resources: &Dictionary) -> Option<Self> {
        Self::parse_with_output_intent(document, object, resources, None)
    }

    /// Resolves a colour space object on a page whose output intent says what its device
    /// colours mean.
    ///
    /// `output_intent` is the space §14.11.5's `/DestOutputProfile` describes — a profile
    /// "defining the transformation from the PDF document's source colours to output device
    /// colourants" — which §8.6.5.7 NOTE 3 names as the one thing in a PDF that can suggest
    /// the calibration a document's device colours were prepared for. Where a device space is
    /// selected and the resources name no §8.6.5.6 default for it, the intent with the same
    /// number of components stands in for the space; where they name one, the default wins,
    /// being the nearer statement and a `shall`. That ranking is `Self::device_family`'s,
    /// and it is reached from every place a device space can be selected — the family name,
    /// the array form, a `Pattern`'s underlying space, an `Indexed` base, a `Separation` or
    /// `DeviceN` alternate — because a meaning is a property of the *space* and not of the
    /// operator that named it (trap 6). [`Self::parse`] is this with no intent.
    #[must_use]
    pub fn parse_with_output_intent(
        document: &Document,
        object: &Object,
        resources: &Dictionary,
        output_intent: Option<&Self>,
    ) -> Option<Self> {
        Self::parse_under(document, object, resources, Reading::new(output_intent))
    }

    /// Resolves a colour space object under everything that decides what it means on this
    /// page: §14.11.5's output intent, and whether ISO 32000-2 §10.8.3's separation
    /// simulation is in force.
    ///
    /// The general form of [`Self::parse`] and [`Self::parse_with_output_intent`], which are
    /// this with [`Reading::new`] and no simulation. See [`super::Separations`] for why the second
    /// half of a [`Reading`] is the host's answer rather than the document's.
    #[must_use]
    pub fn parse_under(
        document: &Document,
        object: &Object,
        resources: &Dictionary,
        reading: Reading<'_>,
    ) -> Option<Self> {
        Self::parse_at(document, object, resources, reading, 0)
    }

    pub(super) fn parse_at(
        document: &Document,
        object: &Object,
        resources: &Dictionary,
        reading: Reading<'_>,
        depth: usize,
    ) -> Option<Self> {
        if depth > MAX_DEPTH {
            return None;
        }
        let resolved = document.resolve(object);

        if let Some(name) = resolved.as_name() {
            return Self::by_name(document, name, resources, reading, depth);
        }

        let items = resolved.as_array()?;
        // Where a repair of the space is recorded: the dictionary's own object where the array
        // names one, else the array's, else the file.
        let at = [items.get(1), Some(object)]
            .into_iter()
            .flatten()
            .find_map(Object::as_reference)
            .map_or(Site::WholeFile, Site::Object);
        let family = items
            .first()
            .map(|item| document.resolve(item))
            .and_then(|item| item.as_name().map(|n| n.as_bytes().to_vec()))?;

        match family.as_slice() {
            // §8.6.3 makes the array the general form — "[a] colour space shall be defined
            // by an array object whose first element is a name object identifying the colour
            // space family" — and the bare name its shorthand for a family with no
            // parameters, so the two select one space; and §8.6.5.6 remaps a device space
            // "[r]egardless of how the colour space is specified". The array form therefore
            // takes the name's route (ADR 1001).
            // `G`, `RGB` and `CMYK` are an inline image's words (§8.9.7), and `crate::inline_image`'s
            // reader has written them out by the time an array is read here, so one met here stands
            // where the standard admits none. It is read as what it abbreviates, and said.
            b"DeviceGray" | b"DeviceRGB" | b"DeviceCMYK" => {
                Self::device_family(document, &family, resources, reading, depth)
            }
            b"G" | b"RGB" | b"CMYK" => {
                reading.repaired(document, &crate::repair::FAMILY_NAMED_IN_SHORT, at);
                Self::device_family(document, &family, resources, reading, depth)
            }
            b"CalGray" => Some(Self::parse_cal_gray(document, items.get(1), (reading, at))),
            b"CalRGB" => Some(Self::parse_cal_rgb(document, items.get(1), (reading, at))),
            // §8.6.5.1: "A PDF reader shall ignore CalCMYK colour space attributes and
            // render colours specified in this family as if they had been specified using
            // DeviceCMYK." The family was withdrawn before it was ever completed — NOTE 1
            // says its definition "has been completely removed" — so there is nothing to
            // calibrate against and the clause states the whole of what a reader does with
            // one. No corpus document writes it; without this arm such a file would report
            // an unsupported colour space, which is a *refusal* where the standard states
            // an answer. "As if … DeviceCMYK" includes what a `/DefaultCMYK` or an output
            // intent says that space means.
            b"CalCMYK" => Self::device_family(document, b"DeviceCMYK", resources, reading, depth),
            b"Pattern" => Some(Self::Pattern {
                base: items
                    .get(1)
                    .and_then(|item| {
                        Self::parse_at(document, item, resources, reading, depth.saturating_add(1))
                    })
                    .map(Box::new),
            }),
            b"Lab" => {
                let dict = items.get(1).map(|item| document.resolve(item));
                let dict = dict.as_ref().and_then(Object::as_dict);
                let white = white_point(document, dict, (reading, at));
                let black = numbers(document, dict, "BlackPoint").unwrap_or([0.0, 0.0, 0.0]);
                let range = dict
                    .and_then(|dict| {
                        let array = document.get_key(dict, "Range");
                        let values: Vec<f32> = array
                            .as_array()?
                            .iter()
                            // Each value's meaning is its place, so nothing is read past one that is no number.
                            .map_while(|item| document.resolve(item).as_number().map(narrow))
                            .collect();
                        <[f32; 4]>::try_from(values.as_slice()).ok()
                    })
                    .unwrap_or([-100.0, 100.0, -100.0, 100.0]);
                Some(Self::Lab {
                    white,
                    black,
                    range,
                })
            }
            b"ICCBased" => {
                Self::parse_icc_based(document, items.get(1)?, resources, reading, depth)
            }
            b"Indexed" | b"I" => {
                let at = object.as_reference().map_or(Site::WholeFile, Site::Object);
                if family == b"I" {
                    reading.repaired(document, &crate::repair::FAMILY_NAMED_IN_SHORT, at);
                }
                Self::parse_indexed(document, items, resources, (reading, at), depth)
            }
            b"Separation" | b"DeviceN" => {
                Self::parse_separation(document, &family, items, resources, reading, depth)
            }
            _ => None,
        }
    }

    /// Reads an `ICCBased` space: ISO 32000-2 §8.6.5.5, Table 65.
    ///
    /// Three answers in the order the clause ranks them — the profile, the `/Alternate`, and the
    /// device space `/N` implies — which is what makes the first one's condition worth stating
    /// here rather than inside the profile parser.
    fn parse_icc_based(
        document: &Document,
        object: &Object,
        resources: &Dictionary,
        reading: Reading<'_>,
        depth: usize,
    ) -> Option<Self> {
        let stream = document.resolve(object);
        let stream = stream.as_stream()?;

        // The profile itself is the document's own statement of what its numbers mean, so it
        // wins over everything below.
        //
        // **Except where the stream decoded only as far as its damage** (§7.4.1, and
        // [`pdf_syntax::Decoded::damage`]), which is ADR 0343's argument one clause over: a
        // profile is a tag table whose offsets point forward, so a prefix of one is a directory
        // describing bytes that are not there — a table that ends early where its last samples were
        // is a colour nobody wrote standing in place of the producer's. Table 65 states where to go instead,
        // and it states the whole of it: `/Alternate` "shall be used in case the one specified in the stream data is not
        // supported", and where that entry is absent "the colour space that shall be used is
        // DeviceGray , DeviceRGB , or DeviceCMYK , depending on whether the value of N is 1 , 3 ,
        // or 4". Both are below, and the page is told that the profile was not used (ADR 10418).
        //
        // **[`pdf_syntax::Damage::CheckValue`] is refused here too, and deliberately rather than
        // by the sentence above** ([`ProfileRead::undoubted`]). ADR 0836 separated a `FlateDecode`
        // stream that is whole by RFC 1951 and wrong by RFC 1950's check value from one that
        // broke, and the prefix argument does not reach it — so this is a second decision and it
        // turns on what a refusal costs. For a font program it costs the page its text, which is
        // why ADR 0836 admits one there and lets the program's own grammar judge it; here Table 65
        // states the producer's own alternative, so declining a profile whose bytes are not the
        // ones that were compressed costs a *stated* space rather than a missing one. The
        // population is `pdf-model --example damaged_stream_census`, which counts the profiles
        // this reaches.
        // A stream missing only its RFC 1950 framing is not doubted ([`pdf_syntax::Damage::
        // questions_the_bytes`], ADR 3290).
        // Decoded no further than the largest profile `Profile::parse` reads, so a stream that
        // inflates to a gibibyte is refused at sixteen mebibytes rather than after the gibibyte,
        // and falls to `/Alternate` below as a profile past that size always has (review 2495's
        // L03, ADR 5687).
        //
        // A bound the profile's reading reached is a cut on the document's channel, at the
        // profile's stream, and the refusal it caused is left where the reading reports, with the
        // fallback below named (review 2495's L08, ADR 5958). A profile that is damaged or is not
        // one Table 67 admits is the file's departure and a repair, recorded at the stream and
        // told to the page. A sound profile of a later version than Table 66's is neither: the
        // clause itself has the alternate substituted, so the page is drawn as it specifies.
        //
        // Read once per stream for the document's life, since every image naming the profile
        // through an inline array parses it again otherwise (ADR 6245).
        let site = object.as_reference().map_or(Site::WholeFile, Site::Object);
        let ProfileRead {
            profile,
            over,
            repaired,
            doubted: _,
        } = Self::read_profile_stream(document, object, stream).undoubted();
        if let Some(over) = over {
            document.record_cut(over.cut_at(site));
        }
        for class in repaired {
            reading.repaired(document, class, site);
        }
        // Table 65 requires `/N`. Where it is absent the profile says what it would have said, and
        // the absence is said (ADR 10478).
        let n = document.integer_key(&stream.dict, "N");
        if let Some(profile) = profile {
            if n.is_none() {
                reading.repaired(document, &crate::repair::ICC_COMPONENTS_UNUSABLE, site);
            }
            return Some(Self::Icc { profile });
        }

        // `/Alternate` is the producer's own statement of what to use when the profile cannot
        // be applied. Preferring it over a guess from `/N` is what the specification asks for
        // and is free: a document saying its profile stands in for `Lab` or a `Separation` gets
        // that, rather than whichever device space happens to have the same component count.
        //
        // The values are held to the `ICCBased` space's own `/Range` before the alternate sees
        // them, which is what `Self::IccAlternate` carries (Table 65; ADR 2973). A component the
        // entry states no pair for takes the alternate's own range: the entry's default "shall
        // match the information in the ICC profile", Table 68's row for the profile's data
        // colour space, and that is what this reader could not read — the unit interval would
        // be a guess that holds an `'Lab '` profile's `a` and `b` to `[0, 1]`.
        //
        // Failing that, the device space with the same component count, which is the fallback
        // the specification itself describes — and it is the *alternate* that table row names,
        // not a different selected space: the space `cs` chose is still the `ICCBased` one, so
        // its initial colour is §8.6.8's all-zero one held to `/Range`, and a value is held to
        // `/Range` before the device space sees it ("after constraining to the ICCBased range",
        // the `/Alternate` row says of the alternate whichever way it was arrived at). Both
        // routes therefore end in the same `Self::IccAlternate`.
        let stated_alternate = stream.dict.get("Alternate").and_then(|alternate| {
            Self::parse_at(
                document,
                alternate,
                resources,
                reading,
                depth.saturating_add(1),
            )
        });
        if let Some(over) = over {
            reading.refused(Refusal {
                refused: Refused::Profile,
                bound: Some(over.bound.name),
                fallback: if stated_alternate.is_some() {
                    Fallback::Alternate
                } else {
                    Fallback::DeviceOfComponents
                },
            });
        }
        // Table 65 gives the alternate "the number of components specified by N". One of another
        // count is still the space the producer named for a reader without the profile, so it is
        // drawn by its own count, and the difference is said (ADR 10478).
        let class = match (&stated_alternate, n) {
            (Some(alternate), Some(n)) if usize::try_from(n) != Ok(alternate.components()) => {
                Some(&crate::repair::ICC_ALTERNATE_MISMATCHED)
            }
            (_, None) | (None, Some(..=0 | 2 | 5..)) => {
                Some(&crate::repair::ICC_COMPONENTS_UNUSABLE)
            }
            _ => None,
        };
        if let Some(class) = class {
            reading.repaired(document, class, site);
        }
        let space = stated_alternate.unwrap_or_else(|| {
            match n {
                Some(1) => Self::Gray,
                Some(4) => Self::Cmyk,
                // Three is the common case, and an absent or nonsensical `/N` is far more
                // likely to be RGB than anything else.
                _ => Self::Rgb,
            }
        });
        let components = space.components();
        let stated = icc_range(document, &stream.dict);
        let range: Arc<[(f32, f32)]> = (0..components)
            .map(|component| {
                stated
                    .get(component)
                    .copied()
                    .unwrap_or_else(|| space.component_range(component))
            })
            .collect();
        Some(Self::IccAlternate {
            range,
            alternate: Box::new(space),
        })
    }

    /// What the ICC profile stream `stream`, which `object` is or refers to, is read as: once for
    /// the document's life where `object` is a reference (ADR 6245), and as one profile with every
    /// other stream of the same bytes (ADR 10475).
    ///
    /// An `ICCBased` space's stream is read here and so is an output intent's `/DestOutputProfile`
    /// (ISO 32000-2 §14.11.5), which is a stream of the same kind and in many files the same object.
    /// The caller records what is in the answer: what stood in for a profile is its own to say.
    #[must_use]
    pub fn read_profile_stream(
        document: &Document,
        object: &Object,
        stream: &pdf_syntax::Stream,
    ) -> ProfileRead {
        let reference = object.as_reference();
        let memo = reference.map(|_| document.derived::<Profiles>());
        if let Some((id, memo)) = reference.zip(memo.as_deref())
            && let Some(kept) = memo.get(id)
        {
            return kept;
        }
        // Table 65's `/Range`, "[a]n array of 2 × N numbers … that shall specify the minimum and
        // maximum valid values of the corresponding colour components".
        // `crate::icc::Profile::with_range` says what it does with one and why an absent entry
        // leaves the profile's own range standing — that entry's default is Table 68's row for the
        // profile's data colour space, which is what the profile already holds.
        let range = icc_range(document, &stream.dict);
        let (of_the_bytes, doubted) = Self::read_profile(document, stream, &range, memo.as_deref());
        let mut read = of_the_bytes.clone();
        // The doubt is this stream's: another may hold the same bytes under a right check value.
        read.doubted = doubted;
        if doubted && read.profile.is_none() && read.over.is_none() && read.repaired.is_empty() {
            // A sound profile of a later version is passed over without a word, and nothing says
            // that these bytes are one.
            read.repaired.push(&crate::repair::ICC_PROFILE_UNUSABLE);
        }
        // Table 65: "This number shall match the number of components actually in the ICC
        // profile." The profile is what states the space, and the alternate is for one that "is
        // not supported", so the profile is used and the difference is said (ADR 10421). An `/N`
        // that is absent is not this difference.
        if let (Some(profile), Some(stated)) =
            (&read.profile, document.integer_key(&stream.dict, "N"))
            && usize::try_from(stated) != Ok(profile.channels())
        {
            read.repaired
                .push(&crate::repair::ICC_COMPONENTS_MISMATCHED);
        }
        if let Some((id, memo)) = reference.zip(memo.as_deref()) {
            memo.keep(id, &read, (&of_the_bytes, &range));
        }
        read
    }

    /// What a profile stream's bytes alone make of its profile — the profile with `range` applied, or
    /// `None` where the stream gives none this reader can use, the bound its reading reached and the
    /// departures it met — from `kept` where another stream held the same bytes. Beside it, whether
    /// the stream's filters reported an error over bytes they read to the end.
    fn read_profile(
        document: &Document,
        stream: &pdf_syntax::Stream,
        range: &[(f32, f32)],
        kept: Option<&Profiles>,
    ) -> (ProfileRead, bool) {
        let without = |over, repaired| {
            let read = ProfileRead {
                profile: None,
                over,
                repaired,
                doubted: false,
            };
            (read, false)
        };
        let decoded = match document.decoded_within(stream, crate::icc::MAX_PROFILE) {
            Ok(decoded) if !decoded.damage.is_some_and(pdf_syntax::Damage::stops_short) => decoded,
            // The filter stopped at the bound the parse would have refused the bytes at, so it is
            // the same bound reached and is answered under its name (ADR 9541). How many bytes the
            // profile has is not known past it, so what is stated is one more than it admits.
            Err(pdf_syntax::StreamRefusal::Filter {
                why: pdf_syntax::filter::FilterRefusal::TooLarge { .. },
                ..
            }) => {
                let over = crate::icc::Overrun::inflating_past_a_profile();
                return without(Some(over), Vec::new());
            }
            // A chain this document's own budget did not run is a cut the document has recorded,
            // and says nothing of the bytes.
            Err(pdf_syntax::StreamRefusal::Cut(_)) => {
                return without(None, Vec::new());
            }
            // Bytes this reader has no filter for, or that the file damaged, are the file's defect
            // and no bound of this reader's.
            Ok(_) | Err(_) => {
                return without(None, vec![&crate::repair::ICC_PROFILE_UNUSABLE]);
            }
        };
        let doubted = decoded
            .damage
            .is_some_and(pdf_syntax::Damage::questions_the_bytes);
        if let Some(same) = kept.and_then(|kept| kept.same(&decoded.data, range)) {
            return (same, doubted);
        }
        let mut met = crate::icc::Met::default();
        let parsed = crate::icc::Profile::parse_stated(&decoded.data, &mut met);
        // The bytes ride along, shared with the decoded stream rather than copied, for a print job
        // that sends a colour under the document's own profile (ADR 4619).
        let profile = parsed.map(|profile| {
            Arc::new(
                profile
                    .with_range(range)
                    .with_source(Arc::clone(&decoded.data)),
            )
        });
        let read = ProfileRead {
            profile,
            over: met.over,
            repaired: met.repaired,
            doubted: false,
        };
        (read, doubted)
    }

    /// Reads a `CalGray` dictionary: ISO 32000-2 §8.6.5.2, Table 62.
    fn parse_cal_gray(
        document: &Document,
        dictionary: Option<&Object>,
        told: (Reading<'_>, Site),
    ) -> Self {
        let dict = dictionary.map(|item| document.resolve(item));
        let dict = dict.as_ref().and_then(Object::as_dict);
        Self::CalGray {
            white: white_point(document, dict, told),
            black: numbers(document, dict, "BlackPoint").unwrap_or([0.0, 0.0, 0.0]),
            // Table 62: "G shall be positive". A non-positive exponent is not a gamma, and
            // `powf` would answer with an infinity rather than a colour.
            gamma: dict
                .map(|dict| document.get_key(dict, "Gamma"))
                .and_then(|value| value.as_number())
                .map(narrow)
                .filter(|gamma| *gamma > 0.0)
                .unwrap_or(1.0),
        }
    }

    /// Reads a `CalRGB` dictionary: ISO 32000-2 §8.6.5.3, Table 63.
    fn parse_cal_rgb(
        document: &Document,
        dictionary: Option<&Object>,
        told: (Reading<'_>, Site),
    ) -> Self {
        let dict = dictionary.map(|item| document.resolve(item));
        let dict = dict.as_ref().and_then(Object::as_dict);
        let gamma = numbers(document, dict, "Gamma").unwrap_or([1.0, 1.0, 1.0]);
        Self::CalRgb {
            white: white_point(document, dict, told),
            black: numbers(document, dict, "BlackPoint").unwrap_or([0.0, 0.0, 0.0]),
            gamma: gamma.map(|value| if value > 0.0 { value } else { 1.0 }),
            matrix: numbers(document, dict, "Matrix")
                .unwrap_or([1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]),
        }
    }

    /// Reads an `Indexed` space: a base space, a maximum index, and a palette.
    ///
    /// The table is read to `m x (hival + 1)` bytes and no further, hival taken at most
    /// [`MAX_HIVAL`] (ISO 32000-2 §8.6.6.3; ADR 5808).
    fn parse_indexed(
        document: &Document,
        items: &[Object],
        resources: &Dictionary,
        (reading, at): (Reading<'_>, Site),
        depth: usize,
    ) -> Option<Self> {
        let base = Self::parse_at(
            document,
            items.get(1)?,
            resources,
            reading,
            depth.saturating_add(1),
        )?;
        // §8.6.6.3: the base "shall be any device or CIE-based colour space or (PDF 1.3) a
        // Separation or DeviceN space, but shall not be a Pattern space or another Indexed
        // space". The table's bytes are numeric components, and §8.7.1 says a `Pattern` space
        // has none — it uses "pattern objects as the equivalent of colour values instead of the
        // numeric component values used with other spaces" — so no entry of the table names a
        // colour, and the space is unsupported rather than drawn in a `Pattern` space's
        // fallback. Of an `Indexed` base every entry would be an index of a second table, which
        // nothing says how to scale a byte to.
        if matches!(base, Self::Pattern { .. } | Self::Indexed { .. }) {
            return None;
        }
        let high = usize::try_from(
            items
                .get(2)
                .map(|item| document.resolve(item))
                .and_then(|item| document.integer(&item, Site::WholeFile))?,
        )
        .ok()?;
        let table = items.get(3).map(|item| document.resolve(item))?;
        // §8.6.6.3: "The colour table shall be indexed by integers in the range 0 to hival", and
        // an index outside it "shall be adjusted to the nearest value within that range", so no
        // byte past m x (hival + 1) is ever read, and none is decoded or scaled: a lookup stream
        // that inflates to a gibibyte was a 4 GiB table (review 2491, Q10; ADR 5808). "hival
        // shall be no greater than 255", so a larger one is read as 255: past it no index has an
        // entry, and the last one is the nearest (ADR 10424).
        if high > MAX_HIVAL {
            reading.repaired(document, &crate::repair::INDEXED_HIVAL_PAST_255, at);
        }
        let high = high.min(MAX_HIVAL);
        let components = base.components().max(1);
        let usable = components.saturating_mul(high.saturating_add(1));
        let bytes = match &table {
            Object::String(bytes) => bytes.get(..usable).unwrap_or(bytes).to_vec(),
            Object::Stream(stream) => {
                let decoded = document.decoded_prefix(stream, usable).ok()?.data;
                decoded.get(..usable).unwrap_or(&decoded).to_vec()
            }
            _ => return None,
        };
        // §8.6.6.3 has the table m × (hival + 1) bytes long. A longer table states every
        // entry and then some, and nothing is read in place of anything. A shorter one leaves
        // entries unstated, which `entry_of` reads as 0.0 a component (ADR 10424).
        if bytes.len() < usable {
            reading.repaired(document, &crate::repair::INDEXED_TABLE_SHORT, at);
        }
        // §8.6.6.3: "Each byte shall be an unsigned integer in the range 0 to 255 that shall
        // be scaled to the range of the corresponding colour component in the base colour
        // space; that is, 0 corresponds to the minimum value in the range for that
        // component, and 255 corresponds to the maximum."
        //
        // Dividing by 255 is that scaling only where the base's components run 0 to 1, which
        // is every space but `Lab`. `issue2761.pdf` indexes into a `Lab` base and drew a
        // black square where four renderers draw a pale grey gradient: its lightest entry is
        // L = 253, which is 0.99 as a fraction and 99 out of 100 as a lightness.
        let scaled: Vec<f32> = bytes
            .chunks(components)
            .flat_map(|entry| {
                entry.iter().enumerate().map(|(component, byte)| {
                    let (low, high) = base.component_range(component);
                    low + f32::from(*byte) * (high - low) / 255.0
                })
            })
            .collect();
        Some(Self::Indexed {
            base: Box::new(base),
            lookup: scaled,
            high,
        })
    }

    /// Resolves a space named directly, looking it up in the resources if need be.
    fn by_name(
        document: &Document,
        name: &Name,
        resources: &Dictionary,
        reading: Reading<'_>,
        depth: usize,
    ) -> Option<Self> {
        if reserved(name.as_bytes()) {
            // A bare `/Pattern` names no underlying space; the caller falls back on the
            // operand count when one is needed.
            return Self::device_family(document, name.as_bytes(), resources, reading, depth)
                .or(Some(Self::Pattern { base: None }));
        }
        // Anything else is a name in the page's `/ColorSpace` resource dictionary — the
        // document's own name, so §7.3.5's exact binary match decides it (ADR 0439).
        let table = document.get_key(resources, "ColorSpace");
        if let Some(entry) = table.as_dict().and_then(|table| table.get_by_name(name)) {
            return Self::parse_at(document, entry, resources, reading, depth.saturating_add(1));
        }
        // A name the resources do not define names nothing. An inline image's word for a device
        // family, or a CIE-based family's own name without its dictionary, still says which device
        // space comes nearest, and that is drawn and said (ADR 10526).
        let space = Self::device_family(document, name.as_bytes(), resources, reading, depth)?;
        reading.repaired(
            document,
            &crate::repair::FAMILY_NAMED_IN_SHORT,
            Site::WholeFile,
        );
        Some(space)
    }

    /// What a device colour space family means on this page: four sources, in the order
    /// the standard puts them, and `None` for a name that is not a family.
    ///
    /// Choosing a device space is a request to use the *default* space standing in for it,
    /// where the resources name one. ISO 32000-2 §8.6.5.6: "If such an entry is present, its
    /// value shall be used as the colour space for the operation currently being performed."
    /// This is how a producer says "my `DeviceCMYK` means this press", and ignoring it renders
    /// those documents in the wrong colours entirely. Failing that, the page's output intent
    /// describes the device the document's colours were prepared for, which §8.6.5.7 NOTE 3
    /// names as the only thing in a PDF that can, and it stands in for the family with the same
    /// number of components; §14.11.5 makes the intent informational and this tree chooses to
    /// respect it, so a `/DefaultCMYK` — a `shall` about the current operation — outranks it.
    /// Between the two, for `DeviceCMYK` alone, §11.7.2's redefinition inside an isolated group
    /// or page whose blending space is an `ICCBased` CMYK one ([`Reading::within_cmyk_group`]),
    /// which is a `shall` about the group and so outranks the intent too (ADR 2012).
    /// `DeviceGray` beside a four-component intent has one source more: §10.3.2's conversion to
    /// the press, which makes it the intent's black ink alone in either view
    /// ([`super::GreyReading::IntentBlack`], `super::intent_grey`, ADR 2765), and on §10.8.3's
    /// simulated press of the assumed inks the same rule over that press
    /// ([`super::GreyReading::AssumedInksBlack`], ADR 3655).
    /// Failing all three, the device space itself — where §8.6.4.4 states no conversion,
    /// §10.4.2.5 states one and §10.4.2.1 ranks it below §10.3's ICC route, so what happens
    /// then is this processor's own choice between two answers the standard has already
    /// ordered, documented at [`super::device_cmyk::CMYK_CORNERS`].
    ///
    /// The families are ISO 32000-2's own names, so they are compared against literals — as
    /// bytes, which is §7.3.5's rule by the shorter route. A name of an inline image's, `/RGB`, and
    /// a bare `/CalGray` or `/CalRGB`, whose families take a dictionary (§8.6.3), come here only
    /// where the resources define nothing under them: a recovery rather than a reading, which
    /// [`Self::by_name`] says.
    fn device_family(
        document: &Document,
        family: &[u8],
        resources: &Dictionary,
        reading: Reading<'_>,
        depth: usize,
    ) -> Option<Self> {
        let (default, device) = Self::family_named(family)?;
        if let Some(space) = Self::named_default(document, default, resources, reading, depth) {
            return Some(space);
        }
        // §11.7.2's redefinition, a `shall` about the group the operation is in, before the
        // intent's informational description of the device (ADR 2012).
        if matches!(device, Self::Cmyk)
            && let Some(group) = reading.cmyk_group
        {
            return Some(group.clone());
        }
        if let Some(intent) = reading.intent
            && intent.components() == device.components()
        {
            return Some(intent.clone());
        }
        // Under a CMYK intent and where no `/DefaultGray` answered above: the grey is the press's
        // black ink alone, by §10.4.2.3, rendered through the intent's profile (ADR 2765).
        if matches!(device, Self::Gray)
            && reading.grey == super::GreyReading::IntentBlack
            && let Some(black) = reading.intent.and_then(Self::grey_as_intent_black)
        {
            return Some(black);
        }
        // On the simulated press of the assumed inks, the same rule over that press (ADR 3655).
        if matches!(device, Self::Gray) && reading.grey == super::GreyReading::AssumedInksBlack {
            return Some(Self::grey_as_assumed_inks_black());
        }
        Some(device)
    }

    /// Resolves a `/DefaultGray`, `/DefaultRGB` or `/DefaultCMYK` entry, if present.
    ///
    /// A default that resolves back to the device space it replaces would recurse for
    /// ever, so the lookup is bounded by the same depth limit as everything else here.
    /// The device family a name selects, and the resource key of the default standing in for
    /// it — the one table [`Self::device_family`] and [`Self::selected_device_family`] share,
    /// so that the space a selection resolves to and the family it was selected as cannot be
    /// read from two lists.
    fn family_named(family: &[u8]) -> Option<(&'static str, Self)> {
        match family {
            b"DeviceGray" | b"G" | b"CalGray" => Some(("DefaultGray", Self::Gray)),
            b"DeviceRGB" | b"RGB" | b"CalRGB" => Some(("DefaultRGB", Self::Rgb)),
            b"DeviceCMYK" | b"CMYK" => Some(("DefaultCMYK", Self::Cmyk)),
            _ => None,
        }
    }

    /// The device family `object` selects, where it selects one, before §8.6.5.6's default or
    /// §14.11.5's output intent stands in for it: the bare name, a resource name resolving to
    /// one, the array form ADR 1001 gives the same route, and `CalCMYK`, which §8.6.5.1 has a
    /// reader render as though the colours had been given in `DeviceCMYK`.
    ///
    /// `None` for every other space, which is its own family whatever the page says.
    pub(super) fn selected_device_family(
        document: &Document,
        object: &Object,
        resources: &Dictionary,
        depth: usize,
    ) -> Option<Self> {
        if depth > MAX_DEPTH {
            return None;
        }
        let resolved = document.resolve(object);
        if let Some(name) = resolved.as_name() {
            let family = || Self::family_named(name.as_bytes()).map(|(_, family)| family);
            if reserved(name.as_bytes()) {
                return family();
            }
            let table = document.get_key(resources, "ColorSpace");
            let Some(entry) = table.as_dict().and_then(|table| table.get_by_name(name)) else {
                return family();
            };
            return Self::selected_device_family(
                document,
                entry,
                resources,
                depth.saturating_add(1),
            );
        }
        let items = resolved.as_array()?;
        let family = items.first().map(|item| document.resolve(item))?;
        match family.as_name()?.as_bytes() {
            b"CalCMYK" => Some(Self::Cmyk),
            // The array form of a Cal family takes a dictionary and is its own space; only the
            // device families' names select a device space from inside an array.
            b"CalGray" | b"CalRGB" => None,
            name => Self::family_named(name).map(|(_, family)| family),
        }
    }
}
