//! An embedded Type 1 program restated to follow the structure Adobe Type 1 Font Format gives it,
//! where that changes nothing a reader draws, or refused by the departure that stays (ADR 7325).
//!
//! ISO 32000-2 §9.9's Table 124 holds a `/FontFile` program to Adobe Type 1 Font Format, and ISO
//! 19005-2 section 6.2.11.2 and ISO 19005-4 section 6.2.10.2 hold the file to it (`pdf_archive`'s
//! `fonts/type1-programs-follow-their-format`, which `pdf_font::type1::conformance::judge`
//! decides). The answer is per program, and it is given for the program **this conversion writes**
//! at the object, not the source's bytes alone:
//!
//! - **A program the conversion files under another key** (`super::font_files`: a Type 1 program
//!   under a `CIDFontType0`, written as the CID-keyed CFF Table 124 files there) is no Type 1
//!   program in the output, and the row does not reach it.
//! - **What is written at the object is judged**: the metrics route's program with its advances
//!   restated where it restates one, else the refiling's program written unframed in binary with
//!   its lengths measured, else the embedding's, else the source's. The metrics route's copies,
//!   written at numbers of their own for a font whose descriptor another font shares, are judged
//!   too: each carries its source's structure. So are the programs the notdef-glyph restatement
//!   writes at numbers of its own (`super::fonts`' `CmapRestated`, ADR 7725): each is its source's
//!   program with glyphs appended, and carries its source's charstrings.
//! - **What `pdf_font::type1::with_format_followed` restates** — a Private dictionary entry the
//!   specification requires and gives the one value of (section 5.3's empty `BlueValues` for a font
//!   stating no zones, section 5.13's `MinFeature` and `password`), and a fixed-content portion
//!   written as the 512 zeros and `cleartomark` section 2.3 gives it — is written, only where every
//!   glyph of the restated program draws the outline it drew, segment for segment. Neither invents
//!   a mark: each states content the specification fixes itself.
//! - **A charstring's `hstem3` or `vstem3` that breaks the restrictions section 6.4 states for it,
//!   and bytes after a glyph's `endchar`**, which `pdf_font::type1::with_format_followed` restates
//!   too (ADR 7445): the three-stem command written as the three zones it declares, by the
//!   producer's numbers, and the bytes no interpreter reads removed. No outline moves; the first
//!   drops the counter control the command asked for, a hint, at the loss `counter-control-hint`,
//!   which [`Followed::drops_counter_control`] tells the decision about.
//! - **A `Subrs` entry that finishes the glyph with `endchar`**, where chapter 8 has a subroutine
//!   end with `return`, which `pdf_font::type1::with_format_followed` restates too (ADR 7910): the
//!   entry written ending with `return` and each glyph calling it last given the `endchar` after
//!   the call, so the commands run as they ran and no outline moves.
//! - **A program calling hint replacement's `OtherSubrs` entry with no `OtherSubrs` array**, which
//!   chapter 8 has every program using the entry include, and which
//!   `pdf_font::type1::with_format_followed` writes (ADR 7973): `[{} {} {} {pop 3}]`, Appendix 3's
//!   null procedures where Flex is unused and section 8.1's entry 3 for an interpreter that does
//!   not discard hints. Every interpreter reads entries 0 to 3 by their meaning, so no charstring
//!   reads the array and no outline moves. A program calling Flex with no array is refused by name.
//! - **A blues array of integers written as reals, and a `vmoveto` or `hmoveto` inside a Flex
//!   sequence**, which `pdf_font::type1::with_format_followed` restates too (ADRs 8021 and 8022):
//!   `-10.000` written `-10`, the number the producer wrote, where sections 5.3 to 5.5 have the
//!   arrays hold integers; and `dy vmoveto` written `0 dy rmoveto`, the same point, where section
//!   8.3 gives every point of the sequence as an `rmoveto`. No zone and no point changes.
//! - **A `BlueScale` past section 5.6's restriction**, which `pdf_font::type1::with_format_followed`
//!   writes as the largest six-place decimal within it (ADR 8805). The value decides only how a
//!   hinting rasterizer suppresses overshoot, and this reader draws a Type 1 program without its
//!   hints, so a value within the restriction draws what it drew: the loss `content-as-drawn`, which
//!   [`Followed::restates_blue_scale`] tells the decision about and a profile withholding it answers
//!   with the refusal.
//! - **A negative `lenIV`, an accented glyph's sidebearing other than its base glyph's, and a zone
//!   inside another of its side with the same flat edge**, which
//!   `pdf_font::type1::with_format_followed` restates too (ADRs 9182, 9183 and 9184): every
//!   charstring stored behind section 5.12's four bytes under section 7.3's encryption, its
//!   commands byte for byte; the `hsbw` section 6.4 fixes written with `seac`'s `adx` taking the
//!   difference, so the accent lands where it landed; and the redundant zone taken out, every
//!   alignment kept. No outline and no advance moves, and no loss is named.
//! - **Every other departure is refused by name**, with the section it breaks: what such a program
//!   states — zones closer than section 5.8 allows where neither is redundant, a real with a
//!   fraction where Figure 2b gives an integer, an accented glyph's width other than its base
//!   glyph's, a charstring read and never defined — is the producer's value, and choosing another
//!   would be this converter's decision rather than its producer's.

use std::collections::{BTreeMap, BTreeSet};

use pdf_syntax::{Dictionary, Document, Name, Object, ObjectId, Stream};

use super::decision::{Because, Cause};
use super::font_files::Refiled;
use super::fonts::{CmapRestated, Metrics, Substitutes};
use super::unshown_programs::Unshown;

/// The requirement this module answers, by the identifier the validator reports it under.
pub(super) const ROW: &str = "fonts/type1-programs-follow-their-format";

/// Why a program is not restated to follow the specification's structure.
const NOT_FOLLOWED: &str = "an embedded Type 1 program departs from the structure or the \
     charstring commands Adobe Type 1 Font Format gives it, which ISO 32000-2 section 9.9's Table \
     124 and ISO 19005-2 section 6.2.11.2 (ISO 19005-4 section 6.2.10.2) require it to follow. \
     This conversion restates such a program only where the restatement moves no outline: a \
     Private dictionary entry the specification requires and gives the one value of written with \
     it (its section 5.3's empty BlueValues, its section 5.13's MinFeature and password), a \
     fixed-content portion written as the 512 zeros and cleartomark its section 2.3 gives, an \
     hstem3 or vstem3 breaking its section 6.4's restrictions written as the three zones it \
     declares, bytes after a glyph's endchar removed, and a subroutine finishing the glyph with \
     endchar written ending with return where every glyph calls it last, the endchar after the \
     call, and an OtherSubrs array of its Appendix 3's null procedures and its section 8.1's \
     entry 3 that declines to replace hints written where the charstrings call hint replacement \
     and no Flex and the program defines none, a blues array's integers written as reals written \
     as those integers, and a vmoveto or hmoveto inside a Flex sequence written as the rmoveto \
     its section 6.4 makes it, a negative lenIV written as its section 5.12's 4 over the same \
     commands, an accented glyph's hsbw written with its base glyph's sidebearing and seac's adx \
     taking the difference, an alignment zone inside another with the same flat edge taken out, \
     and, where the profile grants content-as-drawn, a BlueScale past its section 5.6's \
     restriction written within it, since this reader draws Type 1 outlines without their \
     hints. This program departs otherwise, at the place the cause names, and the value it states there is the producer's, so \
     choosing another would be this converter's decision rather than its producer's";

/// Why a program that would be restated is not: a stream not of its own, or not decoded here.
const NOT_READ: &str = "an embedded Type 1 program departs from the structure Adobe Type 1 Font \
     Format gives it, and this conversion restates such a program only where it is a stream of \
     its own that this reader decodes and writes again; this program is not that";

/// The restated programs, each keyed by the object it goes into, in the source's numbering.
#[derive(Debug, Default)]
pub(super) struct Followed {
    /// Each program stream, whole: new bytes, the `/Filter` they are written under, and the three
    /// lengths Table 125 states.
    pub(super) programs: BTreeMap<ObjectId, Object>,
    /// The programs whose `hstem3` or `vstem3` commands were written as three one-stem commands,
    /// with how many each.
    pub(super) counters_dropped: BTreeMap<ObjectId, usize>,
    /// The programs whose `BlueScale` was written within section 5.6's restriction (ADR 8805).
    pub(super) blue_scale_restated: BTreeSet<ObjectId>,
    /// Whether a program the requirement failed at is a damaged one no page shows text with, which
    /// is removed rather than restated: the loss `unshown-damaged-program` (ADR 9815).
    pub(super) removes_an_unshown_program: bool,
}

impl Followed {
    /// Whether a program was written without the counter control a three-stem hint asked for,
    /// the loss `counter-control-hint` (ADR 7445).
    pub(super) fn drops_counter_control(&self) -> bool {
        !self.counters_dropped.is_empty()
    }

    /// Whether a program was written with a `BlueScale` of this converter's in place of the
    /// producer's, which draws what this reader drew: the loss `content-as-drawn` (ADR 8805).
    pub(super) fn restates_blue_scale(&self) -> bool {
        !self.blue_scale_restated.is_empty()
    }

    fn insert(&mut self, id: ObjectId, restated: Restated) {
        self.programs.insert(id, restated.stream);
        if restated.stem_threes > 0 {
            self.counters_dropped.insert(id, restated.stem_threes);
        }
        if restated.blue_scale {
            self.blue_scale_restated.insert(id);
        }
    }
}

/// Every program [`ROW`] failed at, as the module comment answers it.
///
/// # Errors
///
/// [`NOT_FOLLOWED`] with the departure as its cause where a program departs otherwise than the
/// restatement repairs, or where a glyph of the restatement would draw otherwise; [`NOT_READ`]
/// where a program is not a stream of its own or does not decode. A requirement half answered is
/// a requirement refused.
pub(super) fn followed(
    document: &Document,
    input: &pdf_archive::Report,
    refiled: Option<&Refiled>,
    substitutes: Option<&Substitutes>,
    metrics: Option<&Metrics>,
    cmaps: Option<&CmapRestated>,
    unshown: &Unshown,
) -> Result<Followed, Because> {
    let unread = Because::NotBuiltYet(NOT_READ);
    let (named, elsewhere) = super::sites::objects_named(input, &[ROW])?;
    if elsewhere {
        return Err(unread);
    }
    let mut followed = Followed::default();
    for id in named {
        // A damaged program no page shows text with leaves its descriptor, so the output has none
        // of it to follow anything (`doc/questions/A2637`, ADR 9815).
        if unshown.contains(id) {
            followed.removes_an_unshown_program = true;
            continue;
        }
        if refiled.is_some_and(|refiled| filed_otherwise(refiled, id)) {
            continue;
        }
        let written = metrics
            .and_then(|metrics| metrics.at.get(&id))
            .or_else(|| refiled.and_then(|refiled| refiled.faces.get(&id)))
            .or_else(|| substitutes.and_then(|substitutes| substitutes.written.get(&id)));
        let stream = match written {
            Some(Object::Stream(stream)) => stream.clone(),
            Some(_) => return Err(unread),
            None => match document.get(id) {
                Object::Stream(stream) => stream,
                _ => return Err(unread),
            },
        };
        if let Some(restated) = restated(document, &stream)? {
            followed.insert(id, restated);
        }
    }
    // not a repair: no metrics route ran, so it wrote no copies.
    for (id, stream) in metrics.map_or_default(|metrics| copies(metrics.written.iter())) {
        if let Some(restated) = restated(document, stream)? {
            followed.insert(id, restated);
        }
    }
    // not a repair: no glyph was given, so no program was written with one (ADR 7725).
    for (id, stream) in cmaps.map_or_default(|cmaps| copies(cmaps.written())) {
        if let Some(restated) = restated(document, stream)? {
            followed.insert(id, restated);
        }
    }
    Ok(followed)
}

/// Whether `super::font_files` files the program at `id` under a key other than `/FontFile`,
/// which makes it no Type 1 program in the output.
fn filed_otherwise(refiled: &Refiled, id: ObjectId) -> bool {
    refiled.at.get(&id).is_some_and(|row| row.key != "FontFile")
}

/// The Type 1 programs a route writes at numbers of their own among `written`: each stream a
/// descriptor among them names under `/FontFile`.
fn copies<'a>(
    written: impl Iterator<Item = (&'a ObjectId, &'a Object)>,
) -> Vec<(ObjectId, &'a Stream)> {
    let written: BTreeMap<ObjectId, &Object> = written.map(|(id, object)| (*id, object)).collect();
    written
        .values()
        .filter_map(|object| match object {
            Object::Dictionary(descriptor) => descriptor.get("FontFile")?.as_reference(),
            _ => None,
        })
        .filter_map(|program| match written.get(&program).copied() {
            Some(Object::Stream(stream)) => Some((program, stream.as_ref())),
            _ => None,
        })
        .collect()
}

/// One program restated, and what the restatement cost.
struct Restated {
    /// The program stream, whole.
    stream: Object,
    /// How many three-stem hints were written as one-stem ones.
    stem_threes: usize,
    /// Whether `BlueScale` was written within section 5.6's restriction.
    blue_scale: bool,
}

/// The program `stream` holds restated, as a whole stream, with what it cost; `None` where it
/// follows the specification already.
fn restated(document: &Document, stream: &Stream) -> Result<Option<Restated>, Because> {
    let unread = Because::NotBuiltYet(NOT_READ);
    let decoded = document.decoded_stream_data(stream).ok_or(unread.clone())?;
    let stated = |name: &str| {
        document
            .get_key(&stream.dict, name)
            .as_integral()
            .and_then(|length| usize::try_from(length).ok())
    };
    // §9.9's Table 125: a `/Length3` of 0 says the zeros and `cleartomark` were left out, for the
    // PDF processor to add.
    let fixed_included = document.get_key(&stream.dict, "Length3").as_integral() != Some(0);
    let (program, portions) = pdf_archive::type1_portions(
        &decoded,
        stated("Length1"),
        stated("Length2"),
        fixed_included,
    );
    let restated = match pdf_font::type1::with_format_followed(&program, portions) {
        Ok(Some(restated)) => restated,
        Ok(None) => return Ok(None),
        Err(refused) => {
            return Err(Because::NotBuiltYetFrom(
                NOT_FOLLOWED,
                Box::new(Cause::Type1Format(refused)),
            ));
        }
    };
    let mut dict: Dictionary = stream.dict.clone();
    for (key, length) in ["Length1", "Length2", "Length3"]
        .into_iter()
        .zip(restated.lengths)
    {
        let length = i64::try_from(length).map_err(|_| unread.clone())?;
        dict.insert(Name::new(key.as_bytes()), Object::Integer(length));
    }
    super::remedies::restated_stream(&dict, &restated.program)
        .map(|stream| {
            Some(Restated {
                stream,
                stem_threes: restated.hints.stem_threes,
                blue_scale: restated.blue_scale_restated,
            })
        })
        .ok_or(unread)
}
