//! An image written into the content stream itself: ISO 32000-2 §8.9.7.
//!
//! An inline image is a stream object with its syntax taken away. `BI` opens a dictionary
//! written as bare key–value pairs, `ID` begins the data and `EI` ends it, so the two things
//! an ordinary stream carries in the file — the braces around its dictionary and its
//! `/Length` — are exactly what this clause has to replace.
//!
//! What comes out of [`scan`] is the [`Stream`] the same image would have been as an image
//! `XObject`, key for key, so `crate::image::decode` reads it by the route every other image
//! takes. A second decode path is the shape trap 6 in `doc/HANDOVER.md` is about.
//!
//! # The three things this clause has that an `XObject` does not
//!
//! **Abbreviations.** Table 91 abbreviates the dictionary's keys and Table 92 the colour
//! space and filter names they may hold. Both are expanded here, once, so that nothing
//! downstream needs to know an inline image from any other.
//!
//! **A colour space that may be a resource.** `/CS /DeviceRGB` and its abbreviation `/RGB`
//! always mean the device space — NOTE 3 says so in as many words — but any other name is a
//! key into the resource dictionary's `/ColorSpace`, which is a lookup an image `XObject`
//! never has to do because its own dictionary carries the space outright.
//!
//! **No length, unless the file is PDF 2.0.** `/L` was added in ISO 32000-2 and older files
//! do not have it, so where the data ends has to be *derived*. Four answers, in the order
//! this module tries them, and each is checked against the `EI` that must follow it:
//!
//! 1. `/L` (or `/Length`), which the clause requires of a PDF 2.0 file and defines exactly:
//!    "the length of the data between the ID and EI operators excluding the white-space
//!    delimiting those operators".
//! 2. For unfiltered data, arithmetic: §8.9.3 fixes the layout of samples, so the width, the
//!    height, the bit depth and the colour space's component count give the byte count with
//!    nothing left to guess.
//! 3. For *filtered* data, the filter's own end-of-data. §8.9.7 makes these bytes "a
//!    stream object's data (see 7.3.8, "Stream objects")", and §7.3.8.2 says of a stream
//!    object's data that "most filters are defined so that the data shall be self-limiting;
//!    that is, they use an encoding scheme in which an explicit end-of-data (EOD) marker
//!    delimits the extent of the data". So the first filter of the chain is asked where it
//!    ends — `pdf_syntax::Document::filtered_extent`, over `pdf_syntax::Delimiting`.
//! 4. Failing all three, a search for the first `EI` that stands as its own token. This is the
//!    one guess in the module and it is wrong exactly when the encoded bytes contain a
//!    whitespace-`EI`-delimiter sequence.
//!
//! The order matters: it puts the three answers the file states, implies or delimits ahead of
//! the one that reads the data looking for something that might not be a token at all.
//!
//! **Answer 4 alone is not enough for a filtered image.** `7926872.pdf` states `/W 1200 /H 1790 /CS
//! /RGB /BPC 8 /F /FlateDecode` and no `/L`, and the first `EI` token stands 24 822 bytes into 2.9
//! MB of Flate: searching for it draws 477 217 samples of 6 444 000 and tokenises 1.4 MB of the
//! photograph as operators. ADR 0466. `doc/traps/parsers-and-streams.md`'s trap 5 states the rule
//! it is an instance of — ask first whether the standard states the thing's *extent*.
//!
//! **And the order only holds if the first three can be checked**, which is why [`scan`] is
//! told whether its bytes are all there are. Each derived end is verified against the `EI` it
//! predicts, and a page's `/Contents` arrives through a window — so an end the window cannot
//! reach is a request for more bytes ([`InlineImageError::Truncated`]) rather than a failed
//! check that lets the search run — which would make the claim above about the search false
//! for every unfiltered image larger than a window (ADR 0454).
//!
//! **Answer 3 reaches every filter §8.9.7 admits, in three pieces.** Running the first filter and
//! asking where it stopped answers `FlateDecode` and `LZWDecode` — the two with a resumable decoder
//! here; reading §7.4.2's GREATER-THAN SIGN and §7.4.3's (7Eh)(3Eh) straight out of the data needs
//! no decoder at all and answers `ASCII85Decode` and `ASCIIHexDecode`; and walking the framing
//! answers the remaining three — §7.4.5's run headers, §7.4.8's ISO/IEC 10918-1 marker segments and
//! §7.4.6 Table 11's end-of-block bit pattern. **Which filter is asked is Table 5's answer rather
//! than a preference**: "\[m]ultiple filters shall be specified in the order in which they are to be
//! applied", so the bytes after `ID` are the *first* stage's input, `/F [/A85 /Fl]` is answered by
//! the base-85 marker and `/F /FlateDecode` by the decoder. `pdf_syntax::Delimiting` is the five
//! shapes the seven filters this clause admits divide into. ADRs 0464, 0466, 0467.
//!
//! **What still falls to answer 4 is now a statement about the standard rather than about this
//! tree**: `CCITTFaxDecode` under Table 11's `/EndOfBlock false`, where the clause itself puts
//! the end of the data outside it — the filter "shall stop when it has decoded the number of
//! lines indicated by Rows or when its data has been exhausted, whichever occurs first" — and a
//! Group 3 or Group 4 stream whose producer wrote no end-of-block pattern although the default
//! says it shall. §8.9.7 forbids `JBIG2Decode`, `JPXDecode` and `Crypt` to an inline image
//! outright, so there is no fourth.

use pdf_syntax::{
    Dictionary, Document, EncodedExtent, Lexer, Name, Object, Parser, RepairClass, Stream, Token,
};

/// Why an inline image could not be read.
///
/// Every one of these leaves the image undrawn and reported. None of them stops the page:
/// [`Scan::resume`] says where the content stream continues either way, because the
/// alternative — tokenising image data as operators — is how binary becomes drawing
/// commands.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum InlineImageError {
    /// The content stream ended before `ID` or before `EI`.
    #[error("the content stream ends inside the image")]
    Truncated,
    /// Something between `BI` and `ID` was not a key–value pair.
    #[error("{detail}")]
    Malformed {
        /// What was met instead.
        detail: String,
    },
    /// The pairs between `BI` and `ID` passed a bound this reader sets on any object it parses.
    ///
    /// Kept apart from [`Self::Malformed`] for the reason [`Self::Unbuffered`] is kept apart from
    /// [`Self::NoTerminator`]: that one is a statement about the file, this one about this reader.
    #[error("{detail}")]
    PastABound {
        /// Which bound, and where.
        detail: String,
        /// The bound's figure.
        limit: usize,
    },
    /// Where the data ends could not be established.
    #[error("no EI ends the image data")]
    NoTerminator,
    /// The data is longer than the lookahead a window-fed reader can hold.
    ///
    /// **Kept apart from [`Self::NoTerminator`] because the two are opposite statements**: that
    /// one is about the file, which states no end to its data, and this one is about this
    /// reader, which declined to buffer any more of it looking for one. A page's `/Contents` is
    /// read through a window rather than decoded whole (`crate::content::reader`), and an
    /// inline image is the one thing in a content stream whose extent a window cannot know in
    /// advance — so the lookahead grows to `crate::content::reader::LOOKAHEAD`, which is
    /// sixteen mebibytes against a measured largest of 9.01 MiB and a clause that recommends
    /// 4096 bytes, and says so here rather than reading the image short.
    #[error("the image data is longer than the {bound}-byte lookahead this reader holds")]
    Unbuffered {
        /// How many bytes past `ID` were buffered before the search was given up.
        bound: usize,
    },
}

/// One `BI` … `ID` … `EI` sequence, read.
#[derive(Debug)]
pub struct Scan {
    /// Where interpretation of the content stream resumes.
    ///
    /// Past the `EI`, or at the end of the content when no `EI` was found. Set on every
    /// path, including every error, because image data is not a program and must never be
    /// handed back to the lexer.
    pub resume: usize,
    /// The image, in the form an image `XObject` would have taken, or why it could not be
    /// read.
    pub image: Result<Stream, InlineImageError>,
    /// What reading the image needed that the file did not state as §8.9.7 asks, once each
    /// (ADR 3541): a caller holding the content stream's reader records them there
    /// ([`crate::content::reader::ContentReader::note_repair`]).
    pub repairs: Vec<&'static RepairClass>,
    /// Each entry of the image dictionary that reading it did not use, as the span from its key's
    /// first byte to its value's last: a key of Table 91 stated a second time, where the entry
    /// kept is the other (`read_dictionary`). Empty where the dictionary did not read. A writer
    /// that removes these spans leaves the dictionary this reader read (`doc/adr/3678`).
    pub set_aside: Vec<(usize, usize)>,
    /// Where the image's data ran past the end its own decoding states — §8.9.3's arithmetic for
    /// unfiltered samples, or the first filter's end-of-data marker (§7.3.8.2) — to the `EI` this
    /// reader found by searching: the span of bytes it held as data and the decoding never read,
    /// `None` everywhere else. Set only where `/L`, if stated, names the decoded extent, so that a
    /// writer removing the span leaves the data at the extent every answer of this module predicts
    /// (`doc/adr/3735`).
    pub unread_data: Option<(usize, usize)>,
    /// The name `/CS` gave, where it named an entry of the resources' `/ColorSpace` subdictionary
    /// (§8.9.7) that the dictionary in [`Self::image`] now holds in its place: what a report of
    /// that space names, as an image `XObject`'s report names its own resource (ADR 6174).
    pub colour_space_resource: Option<Name>,
}

/// Reads the inline image whose `BI` has just been consumed, from `at`.
///
/// `resources` supplies the `/ColorSpace` subdictionary a `/CS` name may refer into
/// (§8.9.7, and §7.8.3 for what it is a key into).
///
/// `complete` says whether `content` is all of the content stream that is left, and it is part
/// of the question rather than a convenience. A page's `/Contents` reaches the interpreter
/// through a window (`crate::content::reader`), and the three answers this module derives —
/// `/L`, the arithmetic below and the filter's own marker — are *checked* against the `EI` they
/// predict. A derived end the bytes held cannot reach is unchecked, and where more bytes exist
/// the honest answer is [`InlineImageError::Truncated`], which asks the caller for them.
/// Answering it with the forward search instead cost a crawled drawing 63% of an image (ADR
/// 0454), and it would cost the filtered answer above everything it is for: an image large
/// enough to matter is an image larger than a window.
pub fn scan(
    document: &Document,
    content: &[u8],
    at: usize,
    resources: &Dictionary,
    complete: bool,
) -> Scan {
    let mut lexer = Lexer::at(content, at);
    let mut repairs = Vec::new();
    let mut set_aside = Vec::new();
    let (dict, colour_space_resource) = match read_dictionary(
        document,
        &mut lexer,
        resources,
        (&mut repairs, &mut set_aside),
    ) {
        Ok(read) => read,
        Err(error) => {
            // The dictionary is what says where the data ends, so without it there is
            // nothing to do but look for the terminator and carry on from there.
            match error {
                // No repair: the bound is this reader's, and the caller records it as a cut from
                // the error (`ContentReader::note_scan`).
                InlineImageError::PastABound { .. } => {}
                InlineImageError::Truncated => {
                    note(&mut repairs, &crate::repair::INLINE_IMAGE_DATA_EXTENT);
                }
                _ => note(&mut repairs, &crate::repair::INLINE_OBJECT_MALFORMED),
            }
            return Scan {
                resume: search_for_terminator(content, at).map_or(content.len(), |found| found.1),
                image: Err(error),
                repairs,
                set_aside: Vec::new(),
                unread_data: None,
                colour_space_resource: None,
            };
        }
    };

    // §8.9.7: "the ID operator shall be followed by a single white-space character, and the
    // next character shall be interpreted as the first byte of image data". One character,
    // not any run of them — for unfiltered data every further byte is a sample.
    //
    // A carriage return followed by a line feed is *one* character for this purpose, because
    // §7.2.3 defines an end-of-line marker as "a CARRIAGE RETURN, a LINE FEED, or a CARRIAGE
    // RETURN followed immediately by a LINE FEED" — the same pair the `stream` keyword takes
    // as one marker in §7.3.8.1. `bug1065245.pdf` writes it, and reading the LINE FEED as
    // the first byte of its JPEG makes the codestream start one byte late.
    let mut start = lexer.position();
    if content
        .get(start)
        .copied()
        .is_some_and(pdf_syntax::lexer::is_whitespace)
    {
        let carriage_return = content.get(start) == Some(&b'\r');
        start = start.saturating_add(1);
        if carriage_return && content.get(start) == Some(&b'\n') {
            start = start.saturating_add(1);
        }
    }

    // §8.9.7: `/L` "shall be present on all inline images". A value that is no non-negative
    // integer states no length, so the extent is found without it — by §8.9.3's arithmetic, the
    // first filter's own marker, or the search — and that reading past the file's word is the
    // repair, whichever of the three then finds `EI`. An absent `/L` is the same requirement
    // unmet, and stays unlogged here: it predates the requirement in every file that omits it.
    let length = document.get_key(&dict, "Length");
    let stated = length
        .as_integer()
        .and_then(|value| usize::try_from(value).ok());
    if stated.is_none() && !matches!(length, Object::Null) {
        note(&mut repairs, &crate::repair::INLINE_IMAGE_DATA_EXTENT);
    }

    let mut unread_data = None;
    let (end, resume) = match data_extent(document, &dict, stated, content, start, complete) {
        Extent::At { end, resume } => (end, resume),
        Extent::Searched {
            end,
            resume,
            decoded_to,
        } => {
            note(&mut repairs, &crate::repair::INLINE_IMAGE_DATA_EXTENT);
            unread_data = decoded_to.filter(|&to| to < end).map(|to| (to, end));
            (end, resume)
        }
        Extent::PastTheBuffer => {
            return Scan {
                resume: content.len(),
                image: Err(InlineImageError::Truncated),
                repairs,
                set_aside,
                unread_data: None,
                colour_space_resource: None,
            };
        }
        Extent::Missing => {
            note(&mut repairs, &crate::repair::INLINE_IMAGE_DATA_EXTENT);
            return Scan {
                resume: content.len(),
                image: Err(InlineImageError::NoTerminator),
                repairs,
                set_aside,
                unread_data: None,
                colour_space_resource: None,
            };
        }
    };

    let data = content.get(start..end).unwrap_or_default();
    Scan {
        resume,
        image: Ok(Stream {
            dict,
            data: pdf_syntax::SharedBytes::from(data),
            // §7.6.2: strings and streams "inside streams … which themselves are
            // encrypted" are not encrypted again, and an inline image lives inside a
            // content stream.
            decryption_failed: false,
        }),
        repairs,
        set_aside,
        unread_data,
        colour_space_resource,
    }
}

/// Keeps `class` among `repairs`, once.
fn note(repairs: &mut Vec<&'static RepairClass>, class: &'static RepairClass) {
    if !repairs.iter().any(|kept| std::ptr::eq(*kept, class)) {
        repairs.push(class);
    }
}

/// Reads the key–value pairs between `BI` and `ID`, expanded into an image dictionary.
///
/// The lexer is left immediately after the `ID`.
///
/// Each entry it does not use is pushed onto `set_aside` as the span from its key to its value.
/// The second answer is the resource name `/CS` gave, as [`expand_names`] answers it.
fn read_dictionary(
    document: &Document,
    lexer: &mut Lexer<'_>,
    resources: &Dictionary,
    (repairs, set_aside): (&mut Vec<&'static RepairClass>, &mut Vec<(usize, usize)>),
) -> Result<(Dictionary, Option<Name>), InlineImageError> {
    let content = lexer.input();
    let limits = document.limits();
    let mut dict = Dictionary::new();
    // Which entries were filled from Table 91's abbreviated spelling.
    let mut by_abbreviation: Vec<&'static str> = Vec::new();
    // The span of the entry each key was filled from.
    let mut used: Vec<(&'static str, (usize, usize))> = Vec::new();

    loop {
        lexer.skip_whitespace();
        let entry_at = lexer.position();
        let Some(token) = lexer.next_token() else {
            return Err(InlineImageError::Truncated);
        };
        let key = match token {
            Token::Keyword(word) if word == b"ID" => break,
            Token::Name(bytes) => bytes,
            other => {
                return Err(InlineImageError::Malformed {
                    detail: format!("{other:?} where a key was expected"),
                });
            }
        };

        let mut parser = Parser::at(content, lexer.position(), limits);
        let value = parser.parse_object().map_err(|error| {
            let detail = format!("/{}: {error}", String::from_utf8_lossy(&key));
            if let pdf_syntax::SyntaxError::LimitExceeded { limit, .. } = error {
                let limit = match limit {
                    "max_depth" => limits.max_depth,
                    "max_array_len" => limits.max_array_len,
                    "max_dict_len" => limits.max_dict_len,
                    _ => limits.max_string_len,
                };
                InlineImageError::PastABound { detail, limit }
            } else {
                InlineImageError::Malformed { detail }
            }
        })?;
        lexer.seek(parser.position());

        if dict.len() >= limits.max_dict_len {
            return Err(InlineImageError::PastABound {
                detail: "more entries than max_dict_len allows".to_owned(),
                limit: limits.max_dict_len,
            });
        }
        // §8.9.7, of Table 91's keys: "Entries other than those listed shall be ignored."
        // Dropping them here rather than downstream is what makes the result a dictionary an
        // image `XObject` could have had: `/SMask` is not on that list, so an inline image
        // has no soft mask however it spells one.
        if let Some(full) = expand_key(&key) {
            let abbreviated = key.as_slice() != full.as_bytes();
            // Two rules, and only the first is anybody's convention. A key stated *twice the
            // same way* keeps the first, which is what `pdf-syntax`'s parser does for every
            // other dictionary in a file. A key stated once each way keeps the abbreviated
            // one whichever came first; see the note on `expand_key` for why.
            let already = dict.get(full).is_some();
            if already {
                note(repairs, &crate::repair::INLINE_IMAGE_KEY_TWICE);
            }
            let span = (entry_at, lexer.position());
            if !already || (abbreviated && !by_abbreviation.contains(&full)) {
                dict.insert(Name::new(full.as_bytes().to_vec()), value);
                if abbreviated {
                    by_abbreviation.push(full);
                }
                match used.iter_mut().find(|(key, _)| *key == full) {
                    Some((_, kept)) => set_aside.push(std::mem::replace(kept, span)),
                    None => used.push((full, span)),
                }
            } else {
                set_aside.push(span);
            }
        }
    }

    let colour_space_resource = expand_names(document, &mut dict, resources, repairs);
    Ok((dict, colour_space_resource))
}

/// Expands Table 91's abbreviated key, or passes a full name through.
///
/// Returns `None` for a key that is neither, which is what "shall be ignored" means.
///
/// # When a file writes both spellings, the abbreviation wins — and the standard says so
///
/// §8.9.7's own text says only that "the abbreviations shown in Table 91 … and Table 92 … may
/// be used in place of the full names", so the two spellings are one entry and a file writing
/// both with different values has written the same key twice. **Errata Collection 3 states the
/// rule for that outright**: Issue #3, `/State` `Review` `Completed`, whose caret inserts
/// "\[i]n the situation where both an abbreviated key name and the corresponding full key name
/// from Table 91 are present, the abbreviated key name shall take precedence" at that
/// paragraph. `doc/md/` carries the base text rather than the caret (ADR 0252), so the sentence
/// is the annotation's own words and is quoted here without a blockquote for that reason.
///
/// **It is the standard's rule rather than a silence and a choice.** `spec-errata emit` over
/// §8.9.7 is what shows it, which is `doc/errata-read.md`'s rule: `check` compares quotations
/// this tree has *written*, and no quotation of an inserted sentence can exist before somebody
/// writes it. The argument below is kept, because the evidence in it is what says the erratum is
/// right about real files.
///
/// It was decided by the one file that tests it, and by that file's *bytes* rather than by
/// its comments. `issue14256.pdf` is a `SafeDocs` conformance document whose eight inline
/// images are the same picture written eight ways, five of them pairing a correct
/// abbreviation with a contradicting full name. Two of those five can be settled without
/// anybody's opinion:
///
/// - `#4` writes `/F [/AHx] /Filter [/A85]` over data that is plainly ASCII hex. Under the
///   full name the stream does not decode to an image at all.
/// - `#8` writes `/DP [null << /Predictor 15 … >>] /DecodeParms [null null]` over a Flate
///   stream that *was* PNG-predicted. Under the full name every row is off by its predictor.
///
/// So the only rule under which that file decodes at all is "the abbreviation wins", and the
/// three cases it cannot settle — a colour space, a `/Decode` array, an `/Interpolate` flag —
/// are then decided the same way for consistency rather than separately. The alternative,
/// which this crate did before and `poppler` still does, is "the later spelling wins", and the
/// erratum above is what now rules it out rather than the file's bytes alone.
fn expand_key(key: &[u8]) -> Option<&'static str> {
    Some(match key {
        b"BPC" | b"BitsPerComponent" => "BitsPerComponent",
        b"CS" | b"ColorSpace" => "ColorSpace",
        b"D" | b"Decode" => "Decode",
        b"DP" | b"DecodeParms" => "DecodeParms",
        b"F" | b"Filter" => "Filter",
        b"H" | b"Height" => "Height",
        b"IM" | b"ImageMask" => "ImageMask",
        // Table 91 gives `Intent` no abbreviation at all, and `I` is `Interpolate`'s.
        b"Intent" => "Intent",
        b"I" | b"Interpolate" => "Interpolate",
        b"L" | b"Length" => "Length",
        b"W" | b"Width" => "Width",
        _ => return None,
    })
}

/// Expands Table 92's abbreviated colour space and filter names.
///
/// Table 92's abbreviations "are valid only in inline images; they shall not be used in image
/// `XObject`s", so this is the one place in the tree that has to know them, and after it the
/// dictionary says what a file written the long way would have said.
///
/// Answers the name `/CS` gave where it named an entry of the resources' `/ColorSpace`
/// subdictionary and that entry was found, since the dictionary holds the entry in its place.
fn expand_names(
    document: &Document,
    dict: &mut Dictionary,
    resources: &Dictionary,
    repairs: &mut Vec<&'static RepairClass>,
) -> Option<Name> {
    if let Some(filter) = dict.get("Filter").cloned() {
        let expanded = match filter {
            Object::Name(name) => Object::Name(expand_filter(&name)),
            Object::Array(items) => Object::Array(
                items
                    .iter()
                    .cloned()
                    .map(|item| match item {
                        Object::Name(name) => Object::Name(expand_filter(&name)),
                        other => other,
                    })
                    .collect(),
            ),
            other => other,
        };
        dict.insert(Name::new(b"Filter".to_vec()), expanded);
    }

    let mut resource = None;
    if let Some(space) = dict.get("ColorSpace").cloned() {
        let expanded = match space {
            // §8.9.7 NOTE 3, as Errata Collection 3 rewrites it (Issue #19, `/State` `Review`
            // `Completed`): the names `DeviceGray`, `DeviceRGB` and `DeviceCMYK` and their
            // abbreviations `G`, `RGB` and `CMYK` "never refer to resources in the ColorSpace
            // subdictionary; they always identify the corresponding colour spaces either
            // directly or via a default colour space (see 8.6.5.6 "Default colour spaces")".
            // Any other name does refer to the subdictionary — which is the whole reason this
            // function needs the resources at all.
            //
            // The quotation is the amended NOTE (ADR 0255), and the amendment costs no code: the
            // expanded name is parsed by `ColourSpace::parse`, which asks `/DefaultGray`,
            // `/DefaultRGB` and `/DefaultCMYK` before it answers with a device space — so the half
            // the erratum adds holds here without a line of its own.
            Object::Name(name) => match expand_device_space(&name) {
                Some(device) => Object::Name(device),
                // Probed with the operand's own bytes: §7.3.5 makes two names one object only
                // when "the resulting sequences of bytes are … an exact binary match", and this
                // key is the *document's* name rather than one ISO 32000-2 states.
                None => {
                    if let Some(entry) = document
                        .get_key(resources, "ColorSpace")
                        .as_dict()
                        .and_then(|table| table.get_by_name(&name).cloned())
                    {
                        resource = Some(name);
                        entry
                    } else {
                        note(
                            repairs,
                            &crate::repair::INLINE_IMAGE_COLOUR_SPACE_UNRESOLVED,
                        );
                        Object::Name(name)
                    }
                }
            },
            Object::Array(items) => Object::Array(
                items
                    .iter()
                    .cloned()
                    .map(|item| match item {
                        Object::Name(name) => Object::Name(expand_space(&name)),
                        other => other,
                    })
                    .collect(),
            ),
            other => other,
        };
        dict.insert(Name::new(b"ColorSpace".to_vec()), expanded);
    }
    resource
}

/// Expands one of Table 92's filter abbreviations.
fn expand_filter(name: &Name) -> Name {
    let full: &[u8] = match name.as_bytes() {
        b"AHx" => b"ASCIIHexDecode",
        b"A85" => b"ASCII85Decode",
        b"LZW" => b"LZWDecode",
        b"Fl" => b"FlateDecode",
        b"RL" => b"RunLengthDecode",
        b"CCF" => b"CCITTFaxDecode",
        b"DCT" => b"DCTDecode",
        other => other,
    };
    Name::new(full.to_vec())
}

/// Expands one of Table 92's device colour space abbreviations, or a full device name.
fn expand_device_space(name: &Name) -> Option<Name> {
    let full: &[u8] = match name.as_bytes() {
        b"G" | b"DeviceGray" => b"DeviceGray",
        b"RGB" | b"DeviceRGB" => b"DeviceRGB",
        b"CMYK" | b"DeviceCMYK" => b"DeviceCMYK",
        _ => return None,
    };
    Some(Name::new(full.to_vec()))
}

/// Expands a colour space name inside an array, where `I` means `Indexed`.
///
/// The same letter is `Interpolate` as a *key* and `Indexed` as a colour space family, which
/// is why the two expansions are separate functions rather than one table.
fn expand_space(name: &Name) -> Name {
    if name.as_bytes() == b"I" {
        return Name::new(b"Indexed".to_vec());
    }
    // not a repair: ISO 32000-2 §8.9.7 (Table 92) abbreviates only the names it lists; any other
    // name is already the full name.
    expand_device_space(name).unwrap_or_else(|| name.clone())
}

/// Where an inline image's data ends, as far as the bytes in hand can say.
enum Extent {
    /// The data ends at `end` and the content stream resumes at `resume`.
    At {
        /// End of the data, before the white space delimiting `EI`.
        end: usize,
        /// The offset after the terminator.
        resume: usize,
    },
    /// An end the file states, implies or delimits cannot be confirmed by the bytes held.
    ///
    /// Nothing here can be checked, and the caller holds only a window: more bytes exist and
    /// the answer is one of the other two once they arrive — which is what makes the reader's
    /// lookahead double rather than settle for the search.
    PastTheBuffer,
    /// The data ends at `end`, found by the search after a length the file states or §8.9.3
    /// computes ended elsewhere than at `EI`.
    Searched {
        /// End of the data, before the white space delimiting `EI`.
        end: usize,
        /// The offset after the terminator.
        resume: usize,
        /// Where the image's own decoding ends its data — §8.9.3's arithmetic, or the first
        /// filter's end-of-data marker — where it states one and `/L` names no other extent.
        decoded_to: Option<usize>,
    },
    /// No `EI` ends the data.
    Missing,
}

/// Finds where the image data ends, and where the content stream resumes past `EI`.
///
/// See this module's own documentation for why there are four answers and why they are tried
/// in this order. `complete` is what makes the order hold through a window: without it, a
/// derived end the buffer is merely too short to *check* falls through to the search, which is
/// the one answer this module calls a guess.
fn data_extent(
    document: &Document,
    dict: &Dictionary,
    stated: Option<usize>,
    content: &[u8],
    start: usize,
    complete: bool,
) -> Extent {
    // A derived end the buffer cannot confirm is unanswerable rather than wrong. Where
    // `content` is the whole of what is left, it *is* wrong — the file's own arithmetic
    // overruns its content stream, or its filter stops short of its own marker — and the search
    // below is what draws the samples that did arrive.
    let mut past_the_buffer = false;
    // Whether a length the file states or §8.9.3 computes ended somewhere other than at `EI`:
    // the search below then reads the image to an `EI` no stated length predicted (ADR 3541).
    let mut missed = false;
    // Where the image's own decoding ends the data, where that end missed `EI`.
    let mut decoded_to = None;

    // §8.9.7: `/L` (`stated`, read by the caller) is "the length of the data between the ID and
    // EI operators excluding the white-space delimiting those operators". It is still checked
    // against the `EI` it predicts rather than believed: a wrong length would swallow the rest
    // of the page's content stream as image data, and a file old enough to have no `/L` at all
    // is handled below anyway.
    if let Some(length) = stated {
        let end = start.saturating_add(length);
        match terminator_at(content, end) {
            Terminator::At(resume) => return Extent::At { end, resume },
            Terminator::PastTheBuffer => past_the_buffer |= !complete,
            Terminator::No => missed = true,
        }
    }

    if matches!(document.get_key(dict, "Filter"), Object::Null) {
        // Unfiltered data has exactly one possible length, and §8.9.3 gives it: samples run in
        // row order, each row padded to a byte boundary, so nothing about where it ends depends
        // on reading the data.
        if let Some(length) = unfiltered_length(document, dict) {
            let end = start.saturating_add(length);
            match terminator_at(content, end) {
                Terminator::At(resume) => return Extent::At { end, resume },
                Terminator::PastTheBuffer => past_the_buffer |= !complete,
                Terminator::No => {
                    missed = true;
                    decoded_to = Some(end);
                }
            }
        }
    } else {
        // Filtered data delimits itself. §8.9.7 makes these bytes "a stream object's data (see
        // 7.3.8, "Stream objects"), even though they do not follow the standard stream
        // syntax", and §7.3.8.2 says of a stream object's data:
        //
        // > In addition, most filters are defined so that the data shall be self-limiting;
        // > that is, they use an encoding scheme in which an explicit end-of-data (EOD) marker
        // > delimits the extent of the data.
        //
        // So the first filter of the chain is asked where its own data ends —
        // `pdf_syntax::Delimiting` is the shapes an answer takes, and
        // `Document::filtered_extent` is the one call that puts the question.
        // not a repair: a slice bound of the content held, not a value the file states.
        let tail = content.get(start..).unwrap_or_default();
        match document.filtered_extent(dict, tail) {
            EncodedExtent::Ends(length) => {
                let end = start.saturating_add(length);
                match terminator_at(content, end) {
                    Terminator::At(resume) => return Extent::At { end, resume },
                    Terminator::PastTheBuffer => past_the_buffer |= !complete,
                    Terminator::No => {
                        missed = true;
                        decoded_to = Some(end);
                    }
                }
            }
            // The filter ran out of input before its end-of-data. Through a window that is more
            // bytes to ask for; over the whole of what is left it is a file whose producer wrote
            // no marker, and the search is what recovers the `EI` it did write.
            EncodedExtent::Short => past_the_buffer |= !complete,
            EncodedExtent::Unknown => {}
        }
    }

    if past_the_buffer {
        return Extent::PastTheBuffer;
    }

    match search_for_terminator(content, start) {
        Some((end, resume)) if missed => Extent::Searched {
            end,
            resume,
            // A stated `/L` naming another extent would still miss once the data were cut.
            decoded_to: decoded_to
                .filter(|to| stated.is_none_or(|length| start.checked_add(length) == Some(*to))),
        },
        Some((end, resume)) => Extent::At { end, resume },
        None => Extent::Missing,
    }
}

/// The byte count of unfiltered sample data, from §8.9.3's layout.
///
/// The two dimensions are read through [`crate::integer_entry::dimension`] rather than with
/// `as_integer`, and that is the whole of ADR 0913's fix here: Table 87 types them integers and
/// §7.3.3 makes a real the file's error, but `crate::image` has answered that error since ADR
/// 0904 and this function had not — so a real `/W` gave a grid to the decoder and none to the
/// arithmetic that says where `EI` stands. The extent then fell back to the forward search, which
/// is the reading `data_that_contains_ei_is_not_cut_short_by_it` exists to show is wrong: two
/// readers of one entry inside one crate, which is the failure ADR 0904 named and the shape it
/// left one module away.
fn unfiltered_length(document: &Document, dict: &Dictionary) -> Option<usize> {
    // not a repair: `dimension` has read each entry as a `u32`, and widening one to `usize`
    // fails on no target this crate builds for.
    let width = usize::try_from(crate::integer_entry::dimension(document, dict, "Width")?).ok()?;
    let height =
        usize::try_from(crate::integer_entry::dimension(document, dict, "Height")?).ok()?;

    // §8.9.6.2, of a stencil mask: `/BitsPerComponent` "shall be 1", and no colour space is
    // consulted, so the one bit per sample is the whole of it.
    let is_mask = matches!(document.get_key(dict, "ImageMask"), Object::Boolean(true));
    let (bits, components) = if is_mask {
        (1usize, 1usize)
    } else {
        // A depth not given as Table 87 requires is read at the 8 `crate::image::dispatch` logs
        // (`model/image-depth-absent`) when it decodes. Here it only predicts where `EI` stands,
        // and a prediction the data does not confirm is searched past and logged by `scan` as the
        // extent's own repair.
        let bits = usize::try_from(
            document
                .get_key(dict, "BitsPerComponent")
                .as_integer()
                // not a repair: a prediction the bytes confirm, or `scan` logs, as said above.
                .unwrap_or(8),
        )
        .ok()?;
        let space = document.get_key(dict, "ColorSpace");
        // The resource lookup has already happened, so nothing here names anything outside
        // itself and an empty resource dictionary is the honest argument to pass. No output
        // intent either, for the same reason `crate::image::short_of_its_grid` gives: a count
        // of components is the same under any intent, since `ColourSpace::device_family`
        // substitutes one only for a family with as many. The space's *meaning* is read once,
        // in `crate::image::decode_parts`, under the intent the interpreter hands it.
        let components =
            crate::colour::ColourSpace::parse(document, &space, &Dictionary::new())?.components();
        (bits, components)
    };

    let row_bits = width.checked_mul(components)?.checked_mul(bits)?;
    let row_bytes = row_bits.checked_add(7)? / 8;
    row_bytes.checked_mul(height)
}

/// What stands where a derived end predicts the terminator.
///
/// Three answers rather than two, because a caller reading through a window has to tell a
/// prediction the bytes *refute* from one they merely cannot reach. Only the first is a
/// statement about the file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Terminator {
    /// `EI` stands there; the content stream resumes at this offset.
    At(usize),
    /// The bytes held run out before the question can be answered — past the end outright, or
    /// inside the white space delimiting the keyword, or inside the keyword itself.
    PastTheBuffer,
    /// Something that is not `EI` stands there.
    No,
}

/// Checks that `EI` stands at `at`, past any white space, and says where the content resumes.
fn terminator_at(content: &[u8], at: usize) -> Terminator {
    if at > content.len() {
        return Terminator::PastTheBuffer;
    }
    let mut cursor = at;
    while content
        .get(cursor)
        .copied()
        .is_some_and(pdf_syntax::lexer::is_whitespace)
    {
        cursor = cursor.saturating_add(1);
    }
    // `cursor` never passes the end, so this is `Some` and the empty slice is the case where
    // the white space ran to the last byte held.
    // not a repair: a slice bound of the content held, not a value the file states.
    let rest = content.get(cursor..).unwrap_or_default();
    if rest.len() < 2 {
        return if b"EI".starts_with(rest) {
            Terminator::PastTheBuffer
        } else {
            Terminator::No
        };
    }
    if !rest.starts_with(b"EI") {
        return Terminator::No;
    }
    let after = cursor.saturating_add(2);
    // `EI` is a keyword, so what follows it must end the token — otherwise this is the
    // start of something else that merely begins with those two letters. The bytes running out
    // exactly here is read as the end of the content rather than as an unanswered question:
    // the alternative would refuse every image a content stream ends with.
    if content
        .get(after)
        .copied()
        .is_none_or(|byte| !pdf_syntax::lexer::is_regular(byte))
    {
        Terminator::At(after)
    } else {
        Terminator::No
    }
}

/// Searches for the `EI` that ends the data, from `start`.
///
/// Returns the end of the data — before the white space delimiting `EI`, as §8.9.7 defines
/// the length — and the offset after the terminator.
///
/// This is the module's only guess, and it is reached only for filtered data in a file with
/// no `/L` whose first filter states no end-of-data marker of its own. Compressed bytes can
/// contain white space, `E`, `I` and a delimiter in that order; nothing in the format prevents
/// it, which is why the three answers above are tried first.
///
/// Two candidates, one walk. The clause's own sentence — "the bytes between the ID operator
/// and a white-space token, but before the EI operator" — puts white space before `EI`, so a
/// white-space-delimited one is taken as soon as it is seen, and demanding it is what keeps an
/// `EI` inside the data from ending the image early. One without white space before it is
/// remembered and used only if the walk reaches the end without finding a better answer:
/// `issue19532.pdf` ends thirteen inline images with the `EI` hard against the last data byte,
/// and refusing them loses thirteen images to a delimiter the producer omitted.
///
/// The preference is why both are collected in a single walk rather than by searching twice.
/// This runs once per inline image and can reach the end of the stream, so a second pass would
/// double the cost of the one input that provokes it — a content stream full of unterminated
/// `BI` operators, which is a shape a hostile file can write cheaply.
fn search_for_terminator(content: &[u8], start: usize) -> Option<(usize, usize)> {
    let mut at = start;
    let mut undelimited: Option<(usize, usize)> = None;

    while let Some(found) = content
        .get(at..)
        .and_then(|rest| rest.windows(2).position(|window| window == b"EI"))
    {
        let candidate = at.saturating_add(found);
        let preceded_by_space = candidate
            .checked_sub(1)
            .and_then(|index| content.get(index))
            .is_some_and(|&byte| pdf_syntax::lexer::is_whitespace(byte));
        if let Terminator::At(resume) = terminator_at(content, candidate) {
            if preceded_by_space {
                // The delimiting white space is not part of the data.
                return Some((candidate.saturating_sub(1), resume));
            }
            undelimited.get_or_insert((candidate, resume));
        }
        at = candidate.saturating_add(2);
    }
    undelimited
}
