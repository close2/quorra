//! A font whose program draws nothing must say so.
//!
//! `Interpretation::is_complete` is the claim that the interpreter drew everything the page
//! asked for, and trap 1 is the standing warning about how little that can mean. This is the
//! narrowest version of it: a page of text whose font program answers **every** code with no
//! outline draws a blank page, and a reader that does not count that reports `unsupported: []`
//! while doing it (ADR 0157).
//!
//! `issue13316_reduced.pdf` is the witness — 200×50 points, one `Tj` of nine codes through an
//! embedded `TrueType` program, and `0 commands` — and the condition is the one ADR 0152 wrote
//! for a substituted face, applied where the code had been applying something else: **no code
//! reached an outline**. What keeps it from firing on ordinary pages is that a code reading
//! back as whitespace is not counted at all: a space is *meant* to be blank, and counting one
//! took the corpus's incomplete documents from 79 to 109.
//!
//! **That is the only exemption the condition has.** Excluding a code §9.10.2 could not *name*
//! as well would let a font whose codes reach no glyph *and* no character draw a blank page in
//! silence — which is the failure this file exists for, wearing the exemption written to
//! prevent a different one. `issue17333.pdf` is that page and ADR 0520 is the reading.
//!
//! The tests are against real documents, which is trap 4's rule: a hand-built font program with
//! no outlines would be built by the same reading of the format the code under test uses.

#![expect(
    clippy::panic,
    reason = "test code: a document that stops opening should fail loudly, naming itself"
)]

use std::path::{Path, PathBuf};

use pdf_syntax::Document;

/// Page one's interpretation. An absent corpus submodule fails the test rather than passing it
/// unjudged.
fn page_one(name: &str) -> pdf_model::Interpretation {
    let path: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../doc/pdf.js/test/pdfs")
        .join(name);
    let bytes = std::fs::read(&path).unwrap_or_else(|error| {
        panic!(
            "{} is unreadable ({error}): run `git submodule update --init doc/pdf.js`",
            path.display()
        )
    });
    let document = Document::open(bytes).unwrap_or_else(|e| panic!("{name} does not open: {e}"));
    let page = pdf_model::Pages::new(&document)
        .get(0)
        .unwrap_or_else(|| panic!("{name} has no page one"));
    pdf_model::interpret(&document, &page)
}

/// Every report the interpretation carries, as one string.
fn reports(interpretation: &pdf_model::Interpretation) -> String {
    format!("{:?}", interpretation.unsupported)
}

/// A page whose only text draws nothing says so, and names the font.
///
/// **The reason this page is blank changed in the round that took ADR 0343, and the new one is
/// nearer the file.** Its `/FontFile2` is a damaged flate stream, and what it used to report —
/// no code reached an outline — was the symptom rather than the cause. Now the filter says what
/// the damage is and the program is refused for it, which names the cause.
///
/// **What that damage *is* was read wrongly for as long as it was reported, and ADR 0836 read it
/// again.** This stream is not a prefix at all: it reaches RFC 1951's final block and produces
/// **168 808 bytes, which is its `/Length1` to the byte**, and what disagrees is RFC 1950's
/// Adler-32 over them. So the refusal stands on the check value — the bytes are not the bytes
/// that were compressed — and not on an extent that was never short.
///
/// **The refusal is the point rather than a detail, and what it costs is measured rather than
/// assumed.** Admitted, this program loads and the page draws `A C E F` where `pdftoppm` draws
/// five CJK glyphs, in silence. **The four letters are not the damage either**, which the same
/// round found by opening the file: the `/Differences` array names `/g5167` and four neighbours,
/// which reach no glyph through the Adobe Glyph List and which the program's stripped table
/// directory has no `post` to answer for — so §9.6.5.4's closing permission takes over ("a PDF
/// processor may supply a mapping of its choosing") and supplies the codes' own characters. The
/// marks stand *in place of* the producer's rather than beside them, which is ADR 0106's
/// substitutive failure and is what ADR 0459 refuses. Trap 1 in one page: admitting the stream
/// raises the count and ruins the picture.
#[test]
fn a_font_that_draws_none_of_its_codes_is_reported() {
    let interpretation = page_one("issue13316_reduced.pdf");
    assert!(
        interpretation.display_list.commands().is_empty(),
        "the page still draws nothing: that is the defect this reports, not one it fixes"
    );
    let said = reports(&interpretation);
    // Two substrings, and the second is the *reason* rather than the fact of a report, because
    // this document has now worn three different sentences and an assertion on the fact alone
    // would have passed under all of them (trap 27).
    assert!(
        said.contains("/F1") && said.contains("check value disagrees"),
        "a blank page of text must not be silent, and must name why: {said}"
    );
}

/// And the mechanism the document above used to witness still has three of its own.
///
/// Worth keeping as a test rather than a note: the report above moved to a different sentence,
/// and a rule whose only witness moves is a rule nothing checks any more. `recursiveCompositGlyf.pdf`
/// is the narrowest — ten codes through `/F1`, not one of which the program draws.
#[test]
fn a_program_that_parses_and_draws_no_code_is_still_reported() {
    let interpretation = page_one("recursiveCompositGlyf.pdf");
    let said = reports(&interpretation);
    assert!(
        said.contains("/F1") && said.contains("no outline for any"),
        "a program that parses and draws nothing is the other report, and it still fires: {said}"
    );
    // And it says why, because the file does: every code reaches `space`, a composite whose
    // components are glyph 1 and `space` itself — no depth of nesting the program's `maxp`
    // could state describes it (Table 124, ADR 1411).
    assert!(
        said.contains("glyph 2 is a composite glyph whose components include itself"),
        "the cause is the program's own cycle: {said}"
    );
}

/// A descriptor that sets both of Table 121's Symbolic and Nonsymbolic flags is named as the
/// cause when the reading §9.8.2 prescribes draws nothing.
///
/// `issue20232.pdf`'s `/F1` states `/Flags 36` — bits 3 and 6 — over a `TrueType` subset whose
/// `/Differences` names code 71 `/Ccedilla`. §9.8.2: "This flag and the Nonsymbolic flag shall not
/// both be set or both be clear", and "[a] PDF processor should always check the Symbolic flag";
/// read as symbolic, §9.6.5.4 ignores the `/Encoding` and the (3, 0) subtable takes code 71 to the
/// program's empty `G`. ADR 1411.
#[test]
fn a_descriptor_setting_both_symbol_flags_is_named_as_the_cause() {
    let interpretation = page_one("issue20232.pdf");
    let said = reports(&interpretation);
    assert!(
        said.contains("/F1") && said.contains("sets both the Symbolic and the Nonsymbolic flag"),
        "the file's contradiction is the cause the report names: {said}"
    );
}

/// A program with no outline for any glyph it holds draws nothing by §9.7.6.3's own route, and the
/// page reports nothing.
///
/// `issue12963.pdf`'s `HiddenHorzOCR` is an OCR layer's font: a CID-keyed CFF holding one glyph,
/// CID 0, whose charstring is `endchar` alone. Every CID the page shows is absent, so §9.7.6.3
/// substitutes "the glyph for CID 0 (which shall be present)", and CID 0 is empty. That is the
/// page the file states, and a report saying its text "is not drawn" described the font rather
/// than a mark this reader lost (ADR 1411). Its text is still read back, from its `/ToUnicode`.
#[test]
fn a_program_with_no_outline_anywhere_is_what_the_file_states() {
    let interpretation = page_one("issue12963.pdf");
    let said = reports(&interpretation);
    assert!(
        interpretation.is_complete(),
        "an outline-free program draws what §9.7.6.3 says: {said}"
    );
    assert!(
        !interpretation.text.trim().is_empty(),
        "and the invisible layer's text is still read back"
    );
}

/// And a page whose text draws normally says nothing about its fonts.
///
/// The discriminating half. `tracemonkey.pdf` is fourteen pages of dense embedded text with
/// spaces in every line — the exact shape that a report counting *blank* glyphs as missing
/// marks would fire on, and it fired on thirty such documents before the whitespace codes were
/// excluded.
#[test]
fn a_page_of_ordinary_text_reports_nothing_about_its_fonts() {
    let interpretation = page_one("tracemonkey.pdf");
    let said = reports(&interpretation);
    assert!(
        !said.contains("no outline for any"),
        "a page that draws its text must not report: {said}"
    );
    assert!(interpretation.is_complete(), "and it is complete: {said}");
}

/// A code whose glyph the font *contains* and draws as empty is not a mark missed.
///
/// `pr12564.pdf` was the largest single contributor to the corpus's silent missing-glyph count
/// — 26 of 62 — and not one of them is a missing mark: every one is code 35 through `/TT3`,
/// whose glyph 1 the program contains and describes with no contours, which is how an sfnt
/// stores a space. What made it look like a loss is the `/ToUnicode`, which reads that code
/// back as `#`, so the whitespace exemption in front of the count could not see it — and
/// `pdftotext` renders the page as `1101#Strayer#Drive`, which is the same statement from
/// outside. §9.6.5.4's routes ended at a glyph; what that glyph draws is the program's to say.
#[test]
fn a_code_whose_font_contains_an_empty_glyph_is_counted_apart_from_a_missing_mark() {
    let interpretation = page_one("pr12564.pdf");
    assert_eq!(
        (
            interpretation.codes_without_a_glyph,
            interpretation.codes_reaching_a_blank_glyph
        ),
        (0, 26),
        "all 26 reach a glyph the program describes as empty"
    );
    assert!(
        interpretation.is_complete(),
        "and the page is drawn: {}",
        reports(&interpretation)
    );
}

/// And a code that reaches no glyph, or `.notdef`, still counts as one.
///
/// `issue14821.pdf` is the corpus's other half of the same branch and both ends of it appear on
/// one page. Five of its codes are `Identity-H` CIDs whose `loca` entries are empty by the
/// glyph table's own statement — the program contains those glyphs and draws them as nothing.
/// Three are ASCII codes in a nonsymbolic `TrueType` subset whose `(3, 1)` `cmap` maps all
/// three to glyph 0 and whose `post` is version 3.0 with no names at all, so every route
/// §9.6.5.4 states ends at `.notdef`: those three are text the reader loses.
#[test]
fn a_code_that_reaches_notdef_is_still_a_mark_missed() {
    let interpretation = page_one("issue14821.pdf");
    assert_eq!(
        (
            interpretation.codes_without_a_glyph,
            interpretation.codes_reaching_a_blank_glyph
        ),
        (3, 5),
        "three codes reach .notdef and five reach an empty glyph"
    );
}

/// And a code §9.10.2 cannot *name* is still a mark missed, which cost this page its report.
///
/// `issue17333.pdf` is 100 × 100 and shows **character code 0** through an embedded two-glyph
/// `SymbolMT` subset: `/Encoding /MacRomanEncoding` over a descriptor whose `/Flags 32` sets
/// Table 121's Nonsymbolic bit, so §9.6.5.4's named-encoding branch applies and every route it
/// states ends at nothing — `MacRomanEncoding` gives code 0 no glyph name, the `StandardEncoding`
/// fill gives it none either, and the font's one `cmap` subtable is a (1, 0) format 6 covering
/// code 165 alone. That is the subclause's closing permission rather than a defect, and it is
/// diagnosed in `oracle.rs`'s `NOT_COMPARABLE_A_MARK_ONE_REFERENCE_DRAWS`.
///
/// **What was a defect is the silence.** The count above excluded a code whose readback is
/// empty, on the argument that §9.10.2 "could not name" it and so nothing knows what the page
/// owed — but whether the *program* answered is decided by the glyph the code reached, not by
/// the character, and this code reached none. So the page drew **zero commands**, reported
/// `unsupported: []`, and every counter that measures the picture read zero. ADR 0520.
#[test]
fn a_code_with_no_character_and_no_glyph_is_a_mark_missed_and_is_reported() {
    let interpretation = page_one("issue17333.pdf");
    assert_eq!(
        (
            interpretation.codes_without_a_glyph,
            interpretation.codes_reaching_a_blank_glyph,
            interpretation.codes_without_a_character.total()
        ),
        (1, 0, 1),
        "the one code the page shows reaches no glyph and §9.10.2 cannot name it"
    );
    let said = reports(&interpretation);
    assert!(
        said.contains("no outline for any of the 1 code(s)") && said.contains("/TT3"),
        "and the font that drew nothing is named: {said}"
    );
    assert!(!interpretation.is_complete(), "so the page is not complete");
}

/// A page that draws its text and can name none of it says how much it lost.
///
/// `french_diacritics.pdf` is the sharpest case in the corpus, and refusing it **silently** is
/// the failure this guards (ADR 0311). A pdfTeX Type 3 font whose
/// `/Differences` names the Latin-1 accented letters `/a192`, `/a194`, `/a196` …, which is the
/// character code in decimal and is the producer's own label: §9.10.2's first method has no
/// `/ToUnicode` to read, its second looks the name up in "the Adobe Glyph List and Adobe Glyph
/// List for New Fonts" and neither holds it, its third is for composite fonts, and the closing
/// permission is taken only for 0x21–0x7E — which is why the `1` at code 49 comes back and the
/// twenty-eight accented codes do not. `doc/todo/21` §5 has the reading; ADR 0311 has why the
/// clause reaches no further.
///
/// The page is **right**: all twenty-nine glyphs mark it, nothing is reported, and the picture
/// agrees with every reference. What was missing was any statement that a reader gets one
/// character of it.
#[test]
fn a_page_whose_codes_no_method_can_name_says_how_many() {
    let interpretation = page_one("french_diacritics.pdf");
    assert_eq!(
        (
            interpretation.glyphs,
            interpretation.codes_without_a_character.total(),
            interpretation.text.trim()
        ),
        (29, 28, "1"),
        "the page draws every glyph and §9.10.2 names one of its twenty-nine codes"
    );
    assert!(
        interpretation.is_complete(),
        "and it is a *readback* refusal rather than a drawing one: {}",
        reports(&interpretation)
    );
}

/// The same count on a page that reads back nothing at all.
///
/// `complex_ttf_font.pdf` is the archetype the text gate carries (ADR 0066) — 527 glyphs on the
/// page and nothing but the placement pass's own inferred breaks out
/// of it — and the discriminating half of the test above: a page with no text and a page whose
/// text nothing can name produce the same readback and are not the same page. This count is the
/// only thing that tells them apart, and the readback being *whitespace* rather than empty is
/// what makes it the sharper illustration: a rule that asked the buffer would call all 616 of
/// these spaces.
#[test]
fn a_page_that_reads_back_nothing_is_distinguishable_from_a_page_with_no_text() {
    let interpretation = page_one("complex_ttf_font.pdf");
    assert!(
        interpretation.text.trim().is_empty() && interpretation.glyphs == 527,
        "527 glyphs and a readback of nothing but separators: {} glyphs, {:?}",
        interpretation.glyphs,
        interpretation.text
    );
    assert_eq!(
        interpretation.codes_without_a_character.total(),
        616,
        "and every code the page showed is one §9.10.2 could not name"
    );
}

/// A `ZapfDingbats` page reads back its dingbats, and none of its codes is left unnamed.
///
/// The other side of the two tests above, and the reason the census `doc/todo/21` §5 asked for was
/// worth taking: 114 of the corpus's 1342 unnamed codes were this font, whose glyph names the
/// Adobe Glyph List does not hold and whose characters ISO 32000-2 prints itself in Table D.6
/// (ADR 0318). **Both halves of the defect are here**, and only one of them was visible as a
/// count: codes 191 and up read back as nothing at all, and codes 0x21 to 0x7E read back as
/// *ASCII* — §9.10.2's closing permission taken for a font whose set the standard documents, so
/// the page's first dingbat came back as `!`.
///
/// The document is a specimen sheet, which is what makes it the witness: beside each dingbat it
/// prints, in Helvetica, the name and the Unicode value that dingbat has — so the page states the
/// expected answer next to the glyph, and the assertion below reads both out of one line. That
/// agreement is **evidence** and not the source: the table these characters come from is ISO
/// 32000-2's own Annex D.6, and a specimen sheet published in 2000 agreeing with it is what
/// `CLAUDE.md` principle 5 says such agreement is worth.
#[test]
fn a_dingbats_page_reads_back_the_characters_annex_d6_states() {
    let interpretation = page_one("ZapfDingbats.pdf");
    assert_eq!(
        interpretation.codes_without_a_character.total(),
        0,
        "every code of the page is one Annex D.6 names"
    );
    for (dingbat, name, scalar) in [
        ('\u{2701}', "a1", 0x2701_u32),
        ('\u{2723}', "a30", 0x2723),
        ('\u{2792}', "a158", 0x2792),
    ] {
        let stated = format!("{dingbat} {name} [x{scalar:04X}]");
        assert!(
            interpretation.text.contains(&stated),
            "the page prints its own answer beside the glyph, and we read back {stated:?}: {:?}",
            interpretation.text.get(..400)
        );
    }
    assert!(
        !interpretation.text.contains("! a1 "),
        "and no dingbat reads back as the ASCII byte of its code"
    );
}

/// A font-program stream that decodes to no bytes has embedded no program, so a substitute draws.
///
/// `bug866395.pdf` is 200 × 50 points and shows one line, `l’impayé`, through a `/Type1` font
/// whose descriptor names `/SSHIDR+Optima-Bold`. Its `/FontFile3` is a ten-byte `FlateDecode`
/// stream that reaches the filter's own end-of-data and produces **zero bytes** — no damage, no
/// prefix, no shortfall against an extent, nothing at all.
///
/// **Zero bytes are not a program**, which ISO 32000-2 §9.8.1's Table 120 says by saying what
/// the entry is: `/FontFile3` is
///
/// > A stream containing a font program whose format is specified by the Subtype entry in the
/// > stream dictionary
///
/// So the descriptor states no program, and that is the state §9.8.1 gives the rest of the
/// descriptor for — "[t]hese font metrics provide information that enables a PDF processor to
/// synthesise a substitute font or select a similar font when the font program is unavailable".
/// The `/FontWeight 700`, the `/FontFamily (Optima)` and Table 121's Nonsymbolic bit are what
/// choose the face; the font dictionary's own `/Widths` keep the layout.
///
/// **An empty decode is no program** (ADR 0940). Handed to the sfnt reader as though it were one,
/// it comes back `An offset was out of bounds` — a `FontError::Malformed`, which this crate
/// refuses where it substitutes for a `FontError::NotEmbedded`, and the page draws nothing. That
/// refusal is right where the bytes are *partly* the producer's
/// (ADR 0343, ADR 0836: a prefix of a program draws glyphs in place of the producer's), and there
/// are no bytes here to be partly anything.
///
/// The page was `ambiguous` at ink 0.000 against four references between 8.55 and 11.80, which no
/// distance ranking could see — `doc/todo/00` step 7's ink sweep is what found it.
#[test]
fn an_empty_font_program_stream_is_substituted_for_rather_than_refused() {
    let interpretation = page_one("bug866395.pdf");
    let said = reports(&interpretation);
    assert!(
        interpretation.is_complete() && said == "[]",
        "an empty /FontFile3 states no program, so the substitute draws the line: {said}"
    );
    assert_eq!(
        (interpretation.glyphs, interpretation.text.trim()),
        (8, "l’impayé"),
        "and the page's eight glyphs are the producer's own codes through a substituted face"
    );
}

/// And the stream this file's witness turns on really is empty, read out of the document.
///
/// The discriminating half of the test above, and trap 27's rule: an assertion on the page alone
/// would pass under any reason the page drew. This one states the *file's* shape — a
/// `/FontFile3` whose decode reaches the filter's end-of-data and yields nothing — so that a
/// document silently replaced, or a filter that started keeping a prefix, fails here rather than
/// leaving the test above passing for a new reason.
#[test]
fn the_witness_states_a_font_program_stream_of_no_bytes() {
    let path: PathBuf =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../doc/pdf.js/test/pdfs/bug866395.pdf");
    let Ok(bytes) = std::fs::read(path) else {
        return;
    };
    let document = Document::open(bytes).unwrap_or_else(|e| panic!("bug866395.pdf: {e}"));
    let mut seen = 0_usize;
    for number in document.xref().object_numbers() {
        let object = document.get(pdf_syntax::ObjectId {
            number,
            generation: 0,
        });
        let Some(dict) = object.as_dict() else {
            continue;
        };
        let entry = document.get_key(dict, "FontFile3");
        let Some(stream) = entry.as_stream() else {
            continue;
        };
        let decoded = document
            .decoded_stream_data_reported(stream)
            .unwrap_or_else(|e| panic!("/FontFile3 did not decode: {e:?}"));
        assert_eq!(
            (decoded.data.len(), decoded.damage),
            (0, None),
            "the stream decodes whole and holds no byte of a font program"
        );
        seen += 1;
    }
    assert_eq!(seen, 1, "the document states exactly one /FontFile3");
}

/// A font the file did not embed is refused beside one it did, in the same sentence.
///
/// §9.7.5.2 states the prohibition about the *file* rather than about the reader:
///
/// > The Identity-H and Identity-V CMaps shall not be used with a non-embedded font. Only
/// > standardized character sets may be used.
///
/// `issue6127.pdf` page 1 is the corpus's control for that sentence, because it breaks it and
/// keeps it in one text object. The attestation paragraph is set in `/C2_2` — `DPOKGC+Times`
/// `NewRoman`, `/Encoding /Identity-H`, whose descendant carries a `/FontFile2` — up to
/// *"…Assurance Maladie Maternité et "*; the next operator selects `/C2_14`, which is
/// `/TimesNewRoman` under the same `/Encoding /Identity-H` with **no** `/FontFile2` and no
/// `/ToUnicode`, and continues *"ne pas remplir les…"*. Same face, same `CMap`, same sentence,
/// adjacent operators: the only thing that differs is whether the producer supplied the program,
/// which is exactly what the clause makes decide.
///
/// So the drawn half of the sentence is the discriminating control trap 27 asks for — the
/// assertion cannot pass on a page that drew nothing — and the refused half is what §9.7.4.2
/// forbids being guessed at: with the program absent "CIDs shall not participate in glyph
/// selection".
///
/// ADR 0433 is the decision that no code changes for this construction and the measurement of
/// what the other renderers do instead.
#[test]
fn an_identity_cmap_over_a_font_the_file_did_not_embed_is_refused_beside_one_it_did() {
    let interpretation = page_one("issue6127.pdf");
    let said = reports(&interpretation);
    assert_eq!(
        said.matches("§9.7.5.2 says shall not be used").count(),
        2,
        "the two fonts the file left unembedded are refused, and only those two: {said}"
    );
    assert!(
        said.contains("/C2_7") && said.contains("/C2_14"),
        "and each is named: {said}"
    );
    assert!(
        !interpretation.is_complete(),
        "so the page is not complete: {said}"
    );
    let text = &interpretation.text;
    assert!(
        text.contains("J'atteste sur l'honneur ne pas relever d'un régime obligatoire"),
        "the half of the sentence set in the embedded font is drawn: {text:?}"
    );
    assert!(
        !text.contains("ne pas remplir"),
        "and the half set in the font nobody supplied is not: {text:?}"
    );
}

/// And the two halves of that sentence really are one embedded font and one absent one.
///
/// The discriminating half of the test above, read out of the document rather than off the page:
/// `/C2_2` and `/C2_14` are both `/Type0` with `/Encoding /Identity-H`, and exactly one of the
/// two descendants states a `/FontFile2`. A document silently replaced, or a producer's resource
/// names shifting, fails here rather than leaving the test above passing for a new reason.
#[test]
fn the_witness_states_one_embedded_program_and_one_absent_one() {
    let path: PathBuf =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../doc/pdf.js/test/pdfs/issue6127.pdf");
    let Ok(bytes) = std::fs::read(path) else {
        return;
    };
    let document = Document::open(bytes).unwrap_or_else(|e| panic!("issue6127.pdf: {e}"));
    let page = pdf_model::Pages::new(&document)
        .get(0)
        .unwrap_or_else(|| panic!("issue6127.pdf has no page one"));
    let fonts = document.get_key(&page.resources, "Font");
    let fonts = fonts
        .as_dict()
        .unwrap_or_else(|| panic!("page one states a /Font resource dictionary"));
    let shape = |name: &str| {
        let dict = document.get_key(fonts, name);
        let dict = dict
            .as_dict()
            .unwrap_or_else(|| panic!("/{name} names a font dictionary"));
        let encoding = document.get_key(dict, "Encoding");
        let identity = encoding.as_name().is_some_and(|n| &*n.0 == b"Identity-H");
        let descendants = document.get_key(dict, "DescendantFonts");
        let Some(object) = descendants
            .as_array()
            .and_then(<[pdf_syntax::Object]>::first)
        else {
            panic!("/{name} states a one-element /DescendantFonts array")
        };
        let first = document.resolve(object);
        let descendant = first
            .as_dict()
            .unwrap_or_else(|| panic!("/{name}'s descendant is a dictionary"));
        let descriptor = document.get_key(descendant, "FontDescriptor");
        let embedded = descriptor
            .as_dict()
            .is_some_and(|d| document.get_key(d, "FontFile2").as_stream().is_some());
        (identity, embedded)
    };
    assert_eq!(
        (shape("C2_2"), shape("C2_14")),
        ((true, true), (true, false)),
        "both fonts state /Identity-H and exactly one of them states a /FontFile2"
    );
}

/// A Type 0 font whose `/DescendantFonts` selects nothing is refused as a **dictionary**.
///
/// `issue12823.pdf` writes `/DescendantFonts [ null ]` on `/FT19` (`NUKKLY+NotoColorEmoji`,
/// `/Encoding /Identity-H`). ISO 32000-2 §9.7.6.1's Table 119 makes that entry "A one-element
/// array specifying the CIDFont dictionary that is the descendant of this Type 0 font", and
/// §9.7.6.2 makes the array what the CMap's font number indexes to select a CIDFont, so there is
/// nothing to select and nothing this reader can draw the two `Tj`s through. We draw nothing, and
/// so does `poppler`; `mupdf` says *unknown cid font type* twice and `ghostscript` neither says
/// nor draws anything for it — the page is `agrees` either way, because what is lost is two
/// emoji.
///
/// **What this test holds is the sentence rather than the silence.** The refusal used to read
/// *font /FT19 could not be parsed: no descendant font*, which claims bytes a `/FontFile`
/// supplied were read and rejected, and `tests/corpus.rs`'s classification read that phrase as
/// "an embedded font program that would not parse" — a mechanism row whose population was 4
/// where its clause's is 3. Calibrated the way trap 13 asks: with the raise site put back on
/// `FontError::Malformed`, this test goes red on the first assertion and the composition's
/// program row counts four documents again.
#[expect(
    clippy::doc_markdown,
    reason = "the comment quotes Table 119 verbatim, and a quotation is not marked up"
)]
#[test]
fn a_type_0_font_that_selects_no_descendant_is_refused_as_a_dictionary() {
    let interpretation = page_one("issue12823.pdf");
    let reports = reports(&interpretation);
    assert!(
        reports.contains("/DescendantFonts selects no CIDFont dictionary"),
        "the refusal names the entry and the table that requires it: {reports}"
    );
    assert!(
        !reports.contains("/FT19 could not be parsed"),
        "and it does not send a reader looking for a font program that was never read: {reports}"
    );
}

/// And the witness really is an array of one null rather than a missing entry.
///
/// The discriminating half of the test above, read out of the document: a `/DescendantFonts`
/// that is *absent* would be a different defect of the same table, and §7.3.9 makes a null
/// **dictionary entry** equivalent to omitting it — a rule this file's null does not fall under,
/// because it is an array element. A producer's resource names shifting, or the fixture being
/// replaced, fails here rather than leaving the test above passing for a new reason.
#[test]
fn the_witness_states_a_one_element_descendant_array_holding_null() {
    let path: PathBuf =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../doc/pdf.js/test/pdfs/issue12823.pdf");
    let Ok(bytes) = std::fs::read(path) else {
        return;
    };
    let document = Document::open(bytes).unwrap_or_else(|e| panic!("issue12823.pdf: {e}"));
    let page = pdf_model::Pages::new(&document)
        .get(0)
        .unwrap_or_else(|| panic!("issue12823.pdf has no page one"));
    let fonts = document.get_key(&page.resources, "Font");
    let fonts = fonts
        .as_dict()
        .unwrap_or_else(|| panic!("page one states a /Font resource dictionary"));
    let dict = document.get_key(fonts, "FT19");
    let dict = dict
        .as_dict()
        .unwrap_or_else(|| panic!("/FT19 names a font dictionary"));
    assert!(
        document
            .get_key(dict, "Subtype")
            .as_name()
            .is_some_and(|n| &*n.0 == b"Type0"),
        "the witness is a Type 0 font"
    );
    let descendants = document.get_key(dict, "DescendantFonts");
    let array = descendants
        .as_array()
        .unwrap_or_else(|| panic!("/DescendantFonts is present and is an array"));
    assert_eq!(array.len(), 1, "Table 119's one element is there");
    assert!(
        document.resolve(&array[0]).as_dict().is_none(),
        "and it is not the CIDFont dictionary Table 119 says it specifies"
    );
}
