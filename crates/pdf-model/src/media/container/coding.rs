//! Whether this program's own player decodes what a clip's file holds, told from how the file says it is
//! coded (ADR 11636).
//!
//! Table 285's `/CT` names a container and not what is in it: a RIFF WAVE file holds ADPCM as well as PCM,
//! and an MP4 file MP3 as well as AAC. A clip judged by its type alone is called viable and then refused at
//! play, which is neither played nor handed to a player that could, where §13.2.3.3 has a selector go on to
//! the next rendition.
//!
//! The player itself is the confined media worker, and this reads what it will refuse: RFC 2361's format
//! tag of a WAVE file's `fmt ` chunk, the sample entry of an MP4 file's track (ISO/IEC 14496-12 clause
//! 8.5.2), and, for H.264, whether its pictures are fields. Nothing is decoded. A file that does not read
//! as its type is no coding told, and stays the player's to refuse in its own words.
//!
//! **Fields.** Rec. ITU-T H.264 clause 7.3.2.1.1's `frame_mbs_only_flag` of 0 only allows them, and a
//! recorder states it over pictures that are all frames. A sequence whose `mb_adaptive_frame_field_flag` is
//! set is coded in both ways throughout; otherwise clause 7.3.3's slice header says it for each picture, so
//! each picture's first slice is asked. That header is the one thing read from a sample, a few bytes of each.

use super::{
    Atom, Budget, Bytes, Family, boxes, children, chunk_offsets, chunk_runs, family, first, form,
    full, riff_chunks, table_box, track,
};

/// RFC 2361's tags of the codings the player reads: PCM, IEEE float, A-law and µ-law.
const PCM: u16 = 1;
const IEEE_FLOAT: u16 = 3;
const ALAW: u16 = 6;
const MULAW: u16 = 7;
/// The tag whose real one is in the `SubFormat` of the longer chunk.
const EXTENSIBLE: u16 = 0xFFFE;

/// ISO/IEC 14496-1's object type for MPEG-4 audio, which AAC is.
const MPEG4_AUDIO: u8 = 0x40;

/// Most bytes of a slice's header that are looked at: what comes before `field_pic_flag` is three numbers
/// and a counter of sixteen bits at most.
const SLICE_HEAD: usize = 32;

/// How the file is coded, where that is a way this program's player does not decode; `None` where it does,
/// or where the file does not read as what `content_type` names.
#[must_use]
pub fn undecoded(content_type: &str, bytes: &[u8]) -> Option<String> {
    match family(content_type)? {
        Family::Wave => wave(bytes),
        Family::BaseMedia => base_media(bytes, super::is_mp4_video(content_type)),
        _ => None,
    }
}

/// What was read, where it was: a file that does not read as its type is no coding told.
fn told<T, E>(read: Result<T, E>) -> Option<T> {
    // not a repair: nothing stands in for the file; the player is given it and refuses it in its own words.
    read.ok()
}

fn wave(bytes: &[u8]) -> Option<String> {
    let body = told(form(bytes, *b"RIFF", &[*b"WAVE"], Bytes::u32_le))?;
    let chunks = told(riff_chunks(body, &mut Budget { visited: 0 }))?;
    let (_, chunk) = chunks.into_iter().find(|(id, _)| id == b"fmt ")?;
    let mut fields = Bytes { rest: chunk };
    let stated = fields.u16_le()?;
    fields.take(12)?;
    let bits = fields.u16_le()?;
    let tag = if stated == EXTENSIBLE {
        // The size of the tail, the bits that count and the speakers' mask come before it.
        fields.take(8)?;
        fields.u16_le()?
    } else {
        stated
    };
    match tag {
        PCM if (1..=32).contains(&bits) => None,
        IEEE_FLOAT if bits == 32 => None,
        ALAW | MULAW => None,
        PCM | IEEE_FLOAT => Some(format!("samples of {bits} bits in a WAVE file")),
        other => Some(format!(
            "format {other:#06x} of a WAVE file, which is neither PCM nor G.711 (RFC 2361)"
        )),
    }
}

fn base_media(bytes: &[u8], video: bool) -> Option<String> {
    let mut budget = Budget { visited: 0 };
    let top = told(boxes(bytes, 0, &mut budget))?;
    let movie = told(children(first(&top, *b"moov")?, &mut budget))?;
    if first(&movie, *b"mvex").is_some() {
        return Some("a movie in fragments".to_owned());
    }
    let wanted = if video { *b"vide" } else { *b"soun" };
    let track = movie
        .iter()
        .filter(|item| &item.kind == b"trak")
        .filter_map(|trak| told(track(trak, &mut budget)))
        .find(|track| track.handler == Some(wanted))?;
    let table = told(children(track.table.as_ref()?, &mut budget))?;
    let mut descriptions = told(table_box(&table, *b"stsd"))?;
    descriptions.take(4)?;
    let entries = told(boxes(descriptions.rest, 0, &mut budget))?;
    let entry = entries.first()?;
    if video {
        pictures(bytes, &table, entry, &mut budget)
    } else {
        sound(entry, &mut budget)
    }
}

fn sound(entry: &Atom<'_>, budget: &mut Budget) -> Option<String> {
    if &entry.kind != b"mp4a" {
        return Some(format!("sound coded as {}", four(entry.kind)));
    }
    let mut fields = Bytes {
        rest: entry.payload,
    };
    // Six reserved bytes and the data reference, then the version and the fields of version 0.
    fields.take(8)?;
    if fields.u16_be()? != 0 {
        return Some("sound described in QuickTime's own way".to_owned());
    }
    fields.take(18)?;
    let inside = told(boxes(fields.rest, 0, budget))?;
    match object_type(first(&inside, *b"esds")?.payload)? {
        MPEG4_AUDIO => None,
        other => Some(format!(
            "sound of MPEG-4's object type {other:#04x}, which is not AAC"
        )),
    }
}

/// ISO/IEC 14496-1 clause 7.2.6.6's object type: the first byte of the decoder's description in an `esds`.
fn object_type(esds: &[u8]) -> Option<u8> {
    let (_, mut fields) = full(esds)?;
    descriptor(&mut fields, 3)?;
    fields.take(2)?;
    let flags = fields.u8()?;
    if flags & 0x80 != 0 {
        fields.take(2)?;
    }
    if flags & 0x40 != 0 {
        let length = usize::from(fields.u8()?);
        fields.take(length)?;
    }
    if flags & 0x20 != 0 {
        fields.take(2)?;
    }
    descriptor(&mut fields, 4)?;
    fields.u8()
}

/// A descriptor's tag and its length, of up to four bytes of seven bits.
fn descriptor(fields: &mut Bytes<'_>, tag: u8) -> Option<()> {
    if fields.u8()? != tag {
        return None;
    }
    for _ in 0..4 {
        if fields.u8()? & 0x80 == 0 {
            return Some(());
        }
    }
    None
}

fn pictures(
    bytes: &[u8],
    table: &[Atom<'_>],
    entry: &Atom<'_>,
    budget: &mut Budget,
) -> Option<String> {
    if &entry.kind != b"avc1" && &entry.kind != b"avc3" {
        return Some(format!("pictures coded as {}", four(entry.kind)));
    }
    // ISO/IEC 14496-12 clause 8.5.2's visual sample entry is 78 bytes before its boxes.
    let inside = told(boxes(entry.payload.get(78..)?, 0, budget))?;
    let coding = Avc::read(first(&inside, *b"avcC")?.payload)?;
    if coding.sequences.iter().any(|sequence| sequence.adaptive) {
        return Some("H.264 pictures with fields among their blocks".to_owned());
    }
    // Where no sequence allows a field there is none, and no picture is looked at.
    if coding.sequences.iter().all(|sequence| sequence.frames_only) {
        return None;
    }
    has_a_field(bytes, table, &coding)?.then(|| "H.264 pictures coded as fields".to_owned())
}

/// Whether any picture's first slice is of a field; `None` where the sample table does not read.
fn has_a_field(bytes: &[u8], table: &[Atom<'_>], coding: &Avc) -> Option<bool> {
    let mut sizes = told(table_box(table, *b"stsz"))?;
    let common = sizes.u32_be()?;
    let mut left = sizes.u32_be()?;
    let runs = told(chunk_runs(table))?;
    let mut run = runs.iter().peekable();
    let mut in_each = 0;
    for (chunk, offset) in (1_u32..).zip(told(chunk_offsets(table))?) {
        while let Some((_, samples)) = run.next_if(|(from, _)| *from <= chunk) {
            in_each = *samples;
        }
        let mut at = told(usize::try_from(offset))?;
        for _ in 0..in_each.min(left) {
            let size = if common == 0 { sizes.u32_be()? } else { common };
            let end = at.checked_add(told(usize::try_from(size))?)?;
            if coding.is_a_field(bytes.get(at..end)?) {
                return Some(true);
            }
            at = end;
            left = left.saturating_sub(1);
        }
    }
    Some(false)
}

/// What a slice's header needs of its sequence, and what the sequence says of fields.
#[derive(Debug, Clone, Copy)]
struct Sequence {
    id: u32,
    planes_apart: bool,
    frame_number_bits: u32,
    frames_only: bool,
    adaptive: bool,
}

/// An `avcC` record: how long a length is, the sequences, and which of them each picture set belongs to.
#[derive(Debug)]
struct Avc {
    length_bytes: usize,
    sequences: Vec<Sequence>,
    pictures: Vec<(u32, u32)>,
}

impl Avc {
    fn read(record: &[u8]) -> Option<Self> {
        let mut fields = Bytes { rest: record };
        fields.take(4)?;
        let length_bytes = usize::from(fields.u8()? & 3).saturating_add(1);
        let mut sequences = Vec::new();
        for _ in 0..fields.u8()? & 0x1F {
            let length = usize::from(fields.u16_be()?);
            sequences.push(Sequence::read(fields.take(length)?)?);
        }
        let mut pictures = Vec::new();
        for _ in 0..fields.u8()? {
            let length = usize::from(fields.u16_be()?);
            let unit = plain(fields.take(length)?, SLICE_HEAD);
            let mut bits = Bits::of(unit.get(1..)?);
            pictures.push((bits.ue()?, bits.ue()?));
        }
        Some(Self {
            length_bytes,
            sequences,
            pictures,
        })
    }

    /// Whether the first slice in `sample` is one of a field. A sample that does not read says nothing.
    fn is_a_field(&self, sample: &[u8]) -> bool {
        let mut units = Bytes { rest: sample };
        while let Some(length) = units.take(self.length_bytes) {
            let length = length
                .iter()
                .fold(0_usize, |sum, byte| sum << 8 | usize::from(*byte));
            let Some(unit) = units.take(length) else {
                return false;
            };
            // Clause 7.4.1's types of a slice: whole, its first partition, and one of a refresh.
            if matches!(unit.first().map(|head| head & 0x1F), Some(1 | 2 | 5)) {
                return self.slice_is_of_a_field(unit) == Some(true);
            }
        }
        false
    }

    fn slice_is_of_a_field(&self, unit: &[u8]) -> Option<bool> {
        let unit = plain(unit, SLICE_HEAD);
        let mut bits = Bits::of(unit.get(1..)?);
        bits.ue()?;
        bits.ue()?;
        let picture = bits.ue()?;
        let (_, of) = self.pictures.iter().find(|(id, _)| *id == picture)?;
        let sequence = self.sequences.iter().find(|one| one.id == *of)?;
        if sequence.planes_apart {
            bits.u(2)?;
        }
        bits.u(sequence.frame_number_bits)?;
        Some(!sequence.frames_only && bits.u(1)? == 1)
    }
}

impl Sequence {
    /// Clause 7.3.2.1.1, as far as the flags about fields.
    fn read(unit: &[u8]) -> Option<Self> {
        let unit = plain(unit, unit.len());
        let mut bits = Bits::of(unit.get(1..)?);
        let profile = bits.u(8)?;
        bits.u(16)?;
        let id = bits.ue()?;
        let mut planes_apart = false;
        if matches!(
            profile,
            100 | 110 | 122 | 244 | 44 | 83 | 86 | 118 | 128 | 138 | 139 | 134 | 135
        ) {
            let chroma = bits.ue()?;
            if chroma == 3 {
                planes_apart = bits.u(1)? == 1;
            }
            bits.ue()?;
            bits.ue()?;
            bits.u(1)?;
            if bits.u(1)? == 1 {
                for list in 0..if chroma == 3 { 12 } else { 8 } {
                    if bits.u(1)? == 1 {
                        bits.scaling_list(if list < 6 { 16 } else { 64 })?;
                    }
                }
            }
        }
        let frame_number_bits = bits.ue()?.checked_add(4)?;
        match bits.ue()? {
            0 => {
                bits.ue()?;
            }
            1 => {
                bits.u(1)?;
                bits.ue()?;
                bits.ue()?;
                for _ in 0..bits.ue()? {
                    bits.ue()?;
                }
            }
            _ => {}
        }
        bits.ue()?;
        bits.u(1)?;
        bits.ue()?;
        bits.ue()?;
        let frames_only = bits.u(1)? == 1;
        let adaptive = !frames_only && bits.u(1)? == 1;
        Some(Self {
            id,
            planes_apart,
            frame_number_bits,
            frames_only,
            adaptive,
        })
    }
}

/// The first `most` bytes of a unit without clause 7.4.1's `emulation_prevention_three_byte`s.
fn plain(unit: &[u8], most: usize) -> Vec<u8> {
    let mut out = Vec::new();
    let mut zeros = 0_u8;
    for &byte in unit.iter().take(most) {
        if zeros >= 2 && byte == 3 {
            zeros = 0;
            continue;
        }
        zeros = if byte == 0 {
            zeros.saturating_add(1)
        } else {
            0
        };
        out.push(byte);
    }
    out
}

/// Bits from the front, the highest of each byte first.
struct Bits<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Bits<'a> {
    const fn of(bytes: &'a [u8]) -> Self {
        Self { bytes, at: 0 }
    }

    /// `u(n)` of clause 7.2.
    fn u(&mut self, count: u32) -> Option<u32> {
        let mut value = 0_u32;
        for _ in 0..count {
            let byte = *self.bytes.get(self.at / 8)?;
            value = value << 1 | u32::from(byte >> 7_usize.saturating_sub(self.at % 8) & 1);
            self.at = self.at.saturating_add(1);
        }
        Some(value)
    }

    /// Clause 9.1's `ue(v)`; `se(v)` is as many bits.
    fn ue(&mut self) -> Option<u32> {
        let mut zeros = 0_u32;
        while self.u(1)? == 0 {
            zeros = zeros.saturating_add(1);
            if zeros > 31 {
                return None;
            }
        }
        let rest = self.u(zeros)?;
        1_u32.checked_shl(zeros)?.checked_sub(1)?.checked_add(rest)
    }

    /// Clause 7.3.2.1.1.1, whose numbers decide how many of them there are.
    fn scaling_list(&mut self, size: u32) -> Option<()> {
        let mut last = 8_i64;
        let mut next = 8_i64;
        for _ in 0..size {
            if next != 0 {
                let coded = i64::from(self.ue()?);
                // Table 9-3: 1, -1, 2, -2 and so on.
                let half = coded.saturating_add(1) / 2;
                let delta = if coded % 2 == 1 {
                    half
                } else {
                    half.saturating_neg()
                };
                next = last.saturating_add(delta).rem_euclid(256);
            }
            if next != 0 {
                last = next;
            }
        }
        Some(())
    }
}

/// A sample entry's type as a person can read it.
fn four(kind: [u8; 4]) -> String {
    String::from_utf8_lossy(&kind)
        .chars()
        .filter(|one| !one.is_control())
        .collect()
}
