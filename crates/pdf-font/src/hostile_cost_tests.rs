//! Font programs written to cost out of all proportion to their size, each held to what the
//! reader spends on it, counted by [`crate::cost`] and never timed.

#![allow(
    clippy::arithmetic_side_effects,
    reason = "a fixture's sizes are a few megabytes at most, written here"
)]

use std::collections::BTreeSet;

use pdf_syntax::{Document, ObjectId};

use crate::cff::conformance as compact;
use crate::cost;
use crate::sfnt::{be16, be32};
use crate::sfnt_conformance::{judge, with_format_followed};
use crate::type1::conformance as type1;

fn short(value: usize) -> [u8; 2] {
    u16::try_from(value)
        .expect("a fixture field fits")
        .to_be_bytes()
}

fn long(value: usize) -> [u8; 4] {
    u32::try_from(value)
        .expect("a fixture field fits")
        .to_be_bytes()
}

/// An sfnt directory of `records`, each a tag, an offset and a length, its search fields and
/// checksums left zero.
fn directory(records: &[([u8; 4], usize, usize)]) -> Vec<u8> {
    let mut out = vec![0, 1, 0, 0];
    out.extend(short(records.len()));
    out.extend([0; 6]);
    for (tag, at, length) in records {
        out.extend(tag);
        out.extend([0; 4]);
        out.extend(long(*at));
        out.extend(long(*length));
    }
    out
}

/// The `index`th tag of four letters, in ascending order.
fn tag(index: usize) -> [u8; 4] {
    let letter = |place: usize| {
        b'a' + u8::try_from(index / 26usize.pow(u32::try_from(place).expect("small")) % 26)
            .expect("a letter")
    };
    [letter(3), letter(2), letter(1), letter(0)]
}

/// A program of one table, `cmap`.
fn with_cmap(cmap: &[u8]) -> Vec<u8> {
    let mut out = directory(&[(*b"cmap", 28, cmap.len())]);
    out.extend_from_slice(cmap);
    out
}

/// A format 4 subtable of `segments` segments that all end at 0xFFFE, the first reaching glyph 1
/// at every code from 0 and the rest reached for none, and the 0xFFFF segment.
fn sharing_one_end(segments: usize) -> Vec<u8> {
    let count = segments + 1;
    let mut out = Vec::new();
    for field in [4, 16 + 8 * count, 0, 2 * count, 0, 0, 0] {
        out.extend(short(field));
    }
    let array = |out: &mut Vec<u8>, each: u16, last: u16| {
        for _ in 0..segments {
            out.extend(each.to_be_bytes());
        }
        out.extend(last.to_be_bytes());
    };
    array(&mut out, 0xFFFE, 0xFFFF);
    out.extend([0; 2]);
    array(&mut out, 0, 0xFFFF);
    array(&mut out, 1, 1);
    array(&mut out, 0, 0);
    out
}

/// A `cmap` of `subtables`, each named by a record of its own.
fn cmap_of(subtables: &[Vec<u8>]) -> Vec<u8> {
    let mut out = [[0; 2], short(subtables.len())].concat();
    let mut at = 4 + 8 * subtables.len();
    for (index, subtable) in subtables.iter().enumerate() {
        out.extend(short(3));
        out.extend(short(index));
        out.extend(long(at));
        at += subtable.len();
    }
    for subtable in subtables {
        out.extend(subtable);
    }
    out
}

/// The proof of a restated subtable reads its segments a bounded number of times, not
/// once for each of the 65 536 codes.
#[test]
fn a_restated_cmap_is_proved_in_one_walk_of_its_segments() {
    let program = with_cmap(&cmap_of(&[sharing_one_end(7000)]));
    let (repaired, read) = cost::of("cmap segments read", || {
        crate::sfnt::repaired_font_program(&program).into_owned()
    });
    assert_ne!(repaired, program, "the subtable is restated");
    // One step for each code, and a few walks of the segments.
    assert!(read <= 65_536 + 6 * 7001, "{read} segments read of 7 001");
}

/// A `cmap` of a hundred such subtables stops at the one bound its program is given,
/// and the font's own table stands.
#[test]
fn the_proofs_of_one_cmap_stop_at_one_bound() {
    let program = with_cmap(&cmap_of(&vec![sharing_one_end(7000); 100]));
    let (repaired, read) = cost::of("cmap segments read", || {
        crate::sfnt::repaired_font_program(&program).into_owned()
    });
    assert_eq!(
        repaired, program,
        "past the bound the font's own table stands"
    );
    assert!(read <= 1 << 21, "{read} segments read");
}

/// A program whose thousand records each span everything after the directory.
fn overlapping_records() -> Vec<u8> {
    let count = 1000;
    let at = 12 + 16 * count;
    let length = 64 * 1024 - at;
    let records: Vec<_> = (0..count).map(|index| (tag(index), at, length)).collect();
    let mut out = directory(&records);
    out.resize(64 * 1024, 0);
    out
}

/// A writer copies no more than a small multiple of the program, whatever its records
/// claim.
#[test]
fn records_that_overlap_are_not_copied_once_each() {
    // One table of four bytes is laid out and counted, so the counts below are the writer stopping.
    let sound = with_cmap(&[0; 4]);
    let (_, copied) = cost::of("sfnt bytes laid out", || {
        crate::sfnt::with_tables(&sound, &[])
    });
    assert_eq!(copied, 4);
    let program = overlapping_records();
    let (written, copied) = cost::of("sfnt bytes laid out", || {
        crate::sfnt::with_tables(&program, &[])
    });
    assert_eq!(written, None);
    assert!(copied <= 4 * 64 * 1024, "{copied} bytes laid out");
    let (followed, copied) = cost::of("sfnt bytes laid out", || with_format_followed(&program));
    assert!(followed.is_err());
    assert!(copied <= 4 * 64 * 1024, "{copied} bytes laid out");
}

/// The repair of a `cmap`'s segment order finds a subtable two records share without
/// comparing each record with every other.
#[test]
fn the_records_of_a_cmap_are_not_each_compared_with_all() {
    let records = 65_535;
    let mut cmap = [[0; 2], short(records)].concat();
    for index in 0..records {
        cmap.extend([0, 3, 0, 1]);
        cmap.extend(long(4 + 8 * records + index));
    }
    cmap.resize(cmap.len() + records + 1, 0);
    let program = with_cmap(&cmap);
    let (_, compared) = cost::of("cmap offsets compared", || {
        crate::sfnt::repaired_font_program(&program).into_owned()
    });
    // A search of a set of 65 535: at most eleven keys a node, five nodes down.
    assert!(compared > 0, "the search is counted");
    assert!(compared <= 65_535 * 55, "{compared} offsets compared");
}

/// The padding after each table is judged without asking every other record.
#[test]
fn the_padding_of_a_table_is_not_asked_of_every_record() {
    let count = 65_535;
    let at = 12 + 16 * count;
    let records: Vec<_> = (0..count).map(|index| (tag(index), at, 0)).collect();
    let program = directory(&records);
    let (_, compared) = cost::of("sfnt records compared", || judge(&program));
    assert!(
        (65_535..=65_535 * 34).contains(&compared),
        "{compared} records compared"
    );
}

/// `text` as a Type 1 program's clear-text portion alone.
fn clear_alone(text: &[u8]) -> (Vec<u8>, type1::Portions) {
    let program = [b"%!\n", text].concat();
    let portions = type1::Portions {
        clear: program.len(),
        encrypted: 0,
        fixed_included: false,
    };
    (program, portions)
}

/// Arrays nested as each other's elements are read without a stack frame for each.
#[test]
fn nested_array_elements_are_judged_without_recursion() {
    let text = [b"/Subrs ".to_vec(), b"1 array dup 0 ".repeat(100_000)].concat();
    let (program, portions) = clear_alone(&text);
    assert!(!type1::judge(&program, portions).conforms());
}

/// A bracket left open is matched once, not searched for to the end at each opener.
#[test]
fn brackets_left_open_are_matched_in_one_walk() {
    for unit in [&b"/a { "[..], b"/a [ ", b"0 1 2 { "] {
        let (program, portions) = clear_alone(&unit.repeat(20_000));
        let (_, searched) = cost::of("type 1 tokens searched", || {
            type1::judge(&program, portions)
        });
        // Every token is noted once, so fewer than there are is a walk nothing counts.
        assert!(
            (40_000..=4 * 80_000).contains(&searched),
            "{searched} tokens searched"
        );
    }
}

/// The procedure a `readstring` stands in is remembered, not searched for.
#[test]
fn each_readstring_does_not_search_back() {
    let (program, portions) = clear_alone(&b"readstring ".repeat(20_000));
    let (_, searched) = cost::of("type 1 tokens searched", || {
        type1::judge(&program, portions)
    });
    assert!(
        (20_000..=4 * 20_000).contains(&searched),
        "{searched} tokens searched"
    );
}

/// An INDEX of `items` with four-byte offsets (Technical Note #5176 section 5).
fn index(items: &[Vec<u8>]) -> Vec<u8> {
    let mut out = short(items.len()).to_vec();
    if items.is_empty() {
        return out;
    }
    out.push(4);
    let mut offset = 1;
    out.extend(long(offset));
    for item in items {
        offset += item.len();
        out.extend(long(offset));
    }
    out.extend(items.concat());
    out
}

fn int5(value: usize) -> Vec<u8> {
    [&[29][..], &long(value)].concat()
}

/// A CFF set of `fonts` fonts whose Top DICTs all locate one `CharStrings` INDEX of `glyphs` and
/// one Private DICT, or, where `font_dicts` is not zero, one CID-keyed font of that many Font
/// DICTs all naming the Private DICT.
fn compact_set(
    (fonts, font_dicts): (usize, usize),
    glyphs: &[Vec<u8>],
    private: &[u8],
    after: &[u8],
) -> Vec<u8> {
    let cid_keyed = font_dicts > 0;
    let strings = index(&[b"Adobe".to_vec(), b"Identity".to_vec()]);
    let names = index(&vec![b"F".to_vec(); fonts]);
    let charstrings = index(glyphs);
    // Format 2: one range of CIDs from 1; `FDSelect` format 3: every glyph under Font DICT 0.
    let charset = [&[2, 0, 1][..], &short(glyphs.len().saturating_sub(2))].concat();
    let fd_select = [&[3, 0, 1, 0, 0, 0][..], &short(glyphs.len())].concat();
    let top_len = if cid_keyed { 43 } else { 17 };
    let start = 4
        + names.len()
        + index(&vec![vec![0; top_len]; fonts]).len()
        + strings.len()
        + index(&[]).len();
    let charset_at = start;
    let fd_select_at = charset_at + charset.len();
    let charstrings_at = fd_select_at + fd_select.len();
    let private_at = charstrings_at + charstrings.len();
    let fd_array_at = private_at + private.len() + after.len();
    let private_entry = [int5(private.len()), int5(private_at), vec![18]].concat();
    let top = if cid_keyed {
        [
            [int5(391), int5(392), int5(0), vec![12, 30]].concat(),
            [int5(charset_at), vec![15]].concat(),
            [int5(fd_select_at), vec![12, 37]].concat(),
            [int5(charstrings_at), vec![17]].concat(),
            [int5(fd_array_at), vec![12, 36]].concat(),
        ]
        .concat()
    } else {
        [int5(charstrings_at), vec![17], private_entry.clone()].concat()
    };
    assert_eq!(top.len(), top_len);
    [
        vec![1, 0, 4, 4],
        names,
        index(&vec![top; fonts]),
        strings,
        index(&[]),
        charset,
        fd_select,
        charstrings,
        private.to_vec(),
        after.to_vec(),
        index(&vec![private_entry; font_dicts]),
    ]
    .concat()
}

/// A Local Subr INDEX every Font DICT's Private DICT names is read and held once.
#[test]
fn a_local_subr_index_many_font_dicts_share_is_read_once() {
    let private = [int5(6), vec![19]].concat();
    let subrs = index(&vec![Vec::new(); 1000]);
    let program = compact_set((1, 1000), &[vec![14], vec![14]], &private, &subrs);
    let (judged, read) = cost::of("CFF INDEX objects read", || {
        compact::charstrings::judge(&program)
    });
    assert!(judged.conforms(), "{:?}", judged.departures);
    assert!(read <= 10_000, "{read} objects read");
    let (judged, read) = cost::of("CFF INDEX objects read", || compact::judge(&program));
    assert!(judged.conforms(), "{:?}", judged.departures);
    assert!(read <= 10_000, "{read} objects read");
}

/// So is a `CharStrings` INDEX every Top DICT names.
#[test]
fn a_charstrings_index_many_top_dicts_share_is_read_once() {
    let program = compact_set((1000, 0), &vec![vec![14]; 1000], &[], &[]);
    let (_, read) = cost::of("CFF INDEX objects read", || {
        compact::charstrings::judge(&program)
    });
    assert!(read <= 10_000, "{read} objects read");
    let (judged, read) = cost::of("CFF INDEX objects read", || compact::judge(&program));
    assert!(!judged.conforms(), "a program holds one font");
    assert!(read <= 100_000, "{read} objects read");
}

/// The proof that a restatement draws alike opens each Private DICT once a program, not
/// once a glyph.
#[test]
fn a_restated_program_is_proved_with_each_private_dict_opened_once() {
    let mut glyphs = vec![vec![14]; 2000];
    // Bytes after `endchar`, which the restatement removes.
    glyphs[1] = vec![14, 14];
    let private = [139, 10].repeat(50_000);
    let program = compact_set((1, 1), &glyphs, &private, &[]);
    let (restated, opened) = cost::of("Private DICTs opened", || {
        crate::cff::with_charstrings_followed(&program)
    });
    assert!(
        matches!(restated, Ok(Some(_))),
        "{:?}",
        restated.map(|made| made.is_some())
    );
    // Of each program, once for its widths and once for its outlines.
    assert!(opened <= 4, "{opened} openings");
}

/// A font drawn glyph by glyph reads its Private DICT once, for the walk and for the drawing
/// (ADR 11157), and not once a glyph.
#[test]
fn a_drawn_font_reads_its_private_dict_once() {
    let program = compact_set((1, 0), &vec![vec![139, 22, 149, 6, 14]; 200], &[], &[]);
    let kept = std::sync::Mutex::default();
    let clean = std::sync::Mutex::default();
    let mut pen = skrifa::outline::pen::NullPen;
    let ((), opened) = cost::of("Private DICTs opened", || {
        for glyph in 0..200 {
            let drawn =
                crate::cff::draw_unless_defect(&program, glyph, &mut pen, Some(&clean), &kept);
            assert!(matches!(drawn, Ok(None)), "glyph {glyph}: {drawn:?}");
        }
    });
    assert_eq!(opened, 1);
}

/// The same of a name-keyed program written CID-keyed.
#[test]
fn a_rekeyed_program_is_proved_with_each_private_dict_opened_once() {
    let glyphs = vec![vec![14]; 500];
    let program = compact_set((1, 0), &glyphs, &[139, 10].repeat(500), &[]);
    let map: Vec<u16> = (0..500).collect();
    let system = crate::embed::SystemInfo {
        registry: b"Adobe".to_vec(),
        ordering: b"Identity".to_vec(),
        supplement: 0,
    };
    let (written, opened) = cost::of("Private DICTs opened", || {
        crate::cff::cid_keyed_by_map(&program, &map, &system)
    });
    assert!(written.is_ok(), "{:?}", written.err());
    // Of each program, once for its widths and once for its outlines.
    assert!(opened <= 4, "{opened} openings");
}

/// A CID-keyed program of a thousand Font DICTs, each locating a Private DICT at one offset and of
/// a size of its own, about a hundred thousand bytes, so that no two are one DICT.
fn overlapping_privates() -> Vec<u8> {
    let private = [139, 10].repeat(50_000);
    let mut program = compact_set((1, 1000), &[vec![14], vec![14]], &private, &[]);
    // The Font DICTs, eleven bytes each, end the program; `size` follows the first byte of each.
    let dicts = program.len() - 11 * 1000;
    for (each, dict) in program[dicts..]
        .as_chunks_mut::<11>()
        .0
        .iter_mut()
        .enumerate()
    {
        dict[1..5].copy_from_slice(&long(private.len() - 2 * each));
    }
    program
}

/// A program of `count` Font DICTs, each naming a Private DICT of its own that locates a Local Subr
/// INDEX of its own, one beginning at each byte of a run of 1s: two hundred and fifty-seven
/// objects of no byte.
fn overlapping_subrs(count: usize) -> Vec<u8> {
    let mut program = compact_set((1, 1), &[vec![14]], &[139, 10], &[]);
    let first = program.len();
    // Six bytes a DICT, and the run after the last of them.
    let run = first + 6 * count;
    let mut font_dicts = Vec::new();
    for each in 0..count {
        let at = first + 6 * each;
        program.extend(int5(run + each - at));
        program.push(19);
        font_dicts.push([int5(6), int5(at), vec![18]].concat());
    }
    program.extend(vec![1; count + 400]);
    let fd_array = program.len();
    program.extend(index(&font_dicts));
    // The Top DICT ends in the `FDArray`'s offset and its operator.
    let operator = program
        .windows(2)
        .position(|pair| pair == [12, 36])
        .expect("an FDArray");
    program[operator - 4..operator].copy_from_slice(&long(fd_array));
    program
}

/// Local Subr INDEXes that overlap are bounded as Private DICTs are: one program's hold no more
/// bytes together than it does, and a writer takes no other apart (ADR 9562).
#[test]
fn local_subr_indexes_that_overlap_are_no_program_a_writer_takes_apart() {
    assert!(crate::cff::Parts::read(&overlapping_subrs(2)).is_some());
    let program = overlapping_subrs(1000);
    assert!(crate::cff::Parts::read(&program).is_none());
}

/// Private DICTs that overlap are no two of them one, so sharing a read by where it is does not
/// bound them: every reader stops at its bound and says so (ADR 9562).
#[test]
fn private_dicts_that_overlap_stop_every_reader_by_name() {
    let program = overlapping_privates();
    // The two readers below spend the whole budget; its exhaustion reads the same under less.
    let judged = compact::judge_within(&program, 1 << 16);
    assert!(judged.past_budget);
    assert!(!judged.conforms());
    assert_eq!(judged.departures, []);
    assert!(matches!(
        compact::charstrings::judge(&program).reach,
        compact::charstrings::Reach::PastBudget {
            judged: 0,
            glyphs: 0
        }
    ));
    assert_eq!(
        crate::cff::with_layout_followed(&program),
        Err(crate::cff::NotFollowed::Unjudged)
    );
    assert_eq!(
        crate::cff::digitless_reals(&program),
        Err(crate::cff::CffError::PrivatesOverlap)
    );
    assert!(crate::cff::Parts::read(&program).is_none());
}

/// A layout one step past its budget is not judged whole, and departs nowhere it was not read.
#[test]
fn a_layout_past_its_budget_is_neither_conforming_nor_departing() {
    let program = compact_set((1, 0), &vec![vec![14]; 10], &[139, 20], &[]);
    assert!(compact::judge(&program).conforms());
    for budget in 0..100 {
        let judged = compact::judge_within(&program, budget);
        assert!(judged.past_budget, "within {budget}");
        assert!(!judged.conforms());
        assert_eq!(judged.departures, []);
    }
}

/// A document whose object 1 is the font dictionary `font`, and whose object 2 is `program`, a
/// stream whose dictionary holds `entries` too, with that dictionary.
fn embedding(font: &str, entries: &str, program: &[u8]) -> (Document, pdf_syntax::Dictionary) {
    let mut out = format!("%PDF-1.7\n1 0 obj\n<< /Type /Font {font} >>\nendobj\n").into_bytes();
    let stream_at = out.len();
    out.extend(
        format!(
            "2 0 obj\n<< {entries} /Length {} >>\nstream\n",
            program.len()
        )
        .bytes(),
    );
    out.extend(program);
    out.extend(b"\nendstream\nendobj\n");
    let xref_at = out.len();
    out.extend(
        format!(
            "xref\n0 3\n0000000000 65535 f \n0000000009 00000 n \n{stream_at:010} 00000 n \n\
             trailer\n<< /Size 3 /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
        )
        .bytes(),
    );
    let document = Document::open(out).expect("the fixture is a valid PDF");
    let dict = document
        .get(ObjectId {
            number: 1,
            generation: 0,
        })
        .as_dict()
        .expect("object 1 is the font dictionary")
        .clone();
    (document, dict)
}

/// The names of the cuts on `document`'s channel.
fn cuts(document: &Document) -> Vec<&'static str> {
    document.cuts().iter().map(|cut| cut.bound.name).collect()
}

/// A directory whose records claim the program's bytes a thousand times over is given no repair,
/// and the document says which bound stopped them (ADR 9718).
#[test]
fn a_directory_past_its_bound_is_a_cut() {
    let (document, dict) = embedding(
        "/Subtype /TrueType /BaseFont /F /FontDescriptor << /Flags 32 /FontFile2 2 0 R >>",
        "",
        &overlapping_records(),
    );
    let _ = crate::LoadedFont::load(&document, &dict, "F");
    assert_eq!(cuts(&document), ["font/sfnt-table-bytes"]);
    let descriptor = document.get_key(&dict, "FontDescriptor");
    let written = crate::as_read::program_as_read(
        &document,
        descriptor.as_dict().expect("a descriptor"),
        "F",
    );
    assert_eq!(
        written.map(|_| ()),
        Err(crate::as_read::NotAsRead::PastABound(
            "font/sfnt-table-bytes"
        ))
    );
}

/// A CID-keyed program with a Font DICT to replace, whose unselected ones locate a hundred
/// million bytes of Private DICT, opens and draws without the replacement, and the document says
/// which bound stopped it (ADR 9718).
#[test]
fn font_dicts_past_their_bound_are_a_cut() {
    let mut program = overlapping_privates();
    // Font DICT 0, which every glyph selects, names a Private DICT past the program's end.
    let first = program.len() - 11 * 1000;
    program[first + 6..first + 10].copy_from_slice(&long(1 << 30));
    let (document, dict) = embedding(
        "/Subtype /Type0 /BaseFont /F /Encoding /Identity-H /DescendantFonts [<< /Type /Font \
         /Subtype /CIDFontType0 /BaseFont /F /CIDSystemInfo << /Registry (Adobe) \
         /Ordering (Identity) /Supplement 0 >> /FontDescriptor << /Flags 4 \
         /FontFile3 2 0 R >> >>]",
        "/Subtype /CIDFontType0C",
        &program,
    );
    let loaded = crate::LoadedFont::load(&document, &dict, "F");
    assert!(loaded.is_ok(), "{:?}", loaded.err());
    assert_eq!(cuts(&document), ["font/cff-private-dict-bytes"]);
}

/// The fixtures are the shapes their tests name: distinct ascending tags, and records and offsets
/// where the readers look for them.
#[test]
fn the_fixtures_are_what_they_say() {
    let tags: Vec<_> = (0..65_535).map(tag).collect();
    assert!(tags.is_sorted());
    assert_eq!(tags.iter().collect::<BTreeSet<_>>().len(), 65_535);
    let program = with_cmap(&cmap_of(&[sharing_one_end(3)]));
    assert_eq!(be32(&program, 12 + 8), Some(28));
    assert_eq!(be16(&program, 28 + 12), Some(4));
}
