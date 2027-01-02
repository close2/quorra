//! What the file reaches, what nothing reaches, and the one exemption that turns on the answer.
//!
//! `doc/todo/62` section 4's fourth point asks for this suite in as many words, and gives the
//! reason: the corpus cannot rank an exemption that withdraws failures no `-fail-` document
//! depends on, so the reach is pinned by fixtures or it is pinned by nothing. Every document here
//! is built to exercise exactly one edge of the answer.

#![expect(
    clippy::expect_used,
    reason = "test code: a fixture that cannot exercise the rule must fail loudly"
)]

use std::fmt::Write as _;

use pdf_archive::reach::exemption_narrows;
use pdf_archive::{Clauses, Entry, Examination, Flavour, Level, Outcome, Target, check};
use pdf_syntax::{Document, Name, ObjectId};

/// Wraps a body of numbered objects in a header, a cross-reference table and a trailer.
fn assemble(body: &str, trailer: &str) -> Vec<u8> {
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for object in body.split_inclusive("endobj\n") {
        offsets.push(out.len());
        out.push_str(object);
    }
    let xref_at = out.len();
    let size = offsets.len().saturating_add(1);
    let _ = writeln!(out, "xref\n0 {size}");
    out.push_str("0000000000 65535 f \n");
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R {trailer} >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    out.into_bytes()
}

/// A one-page document whose page states the given `/Resources` and content stream.
///
/// Object 4 is the content stream, so a fixture's own objects begin at 5.
fn page_with(resources: &str, content: &str, extra: &str) -> Document {
    let length = content.len();
    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] \
         /Contents 4 0 R /Resources {resources} >>\nendobj\n\
         4 0 obj\n<< /Length {length} >>\nstream\n{content}\nendstream\nendobj\n{extra}"
    );
    Document::open(assemble(&body, "")).expect("the fixture is a valid PDF")
}

/// The identifier of every requirement a report says was not met.
fn failed(document: &Document, target: Target) -> Vec<&'static str> {
    check(document, target)
        .judgements
        .into_iter()
        .filter(|judgement| matches!(judgement.outcome, Outcome::Failed { .. }))
        .map(|judgement| judgement.id)
        .collect()
}

/// A dictionary key, as a path entry reads.
fn key(name: &str) -> Entry {
    Entry::Key(Name(name.as_bytes().into()))
}

#[test]
fn the_path_to_a_page_names_the_entries_it_was_reached_through() {
    let document = page_with("<< >>", "", "");
    let exam = Examination::new(&document, Target::Four(Flavour::Plain));
    let path = exam
        .reaches()
        .path(ObjectId::new(3, 0))
        .expect("the page is reached from the trailer");
    assert_eq!(
        path,
        vec![key("Root"), key("Pages"), key("Kids"), Entry::Index(0)],
        "ISO 32000-2 §7.5.5's trailer, §7.7.2's catalog, §7.7.3.2's node and its first kid"
    );
}

#[test]
fn an_object_no_reference_names_is_unreferenced() {
    let document = page_with("<< >>", "", "5 0 obj\n<< /Type /Metadata >>\nendobj\n");
    let exam = Examination::new(&document, Target::Four(Flavour::Plain));
    let unreferenced = exam.reaches().unreferenced();
    assert!(
        unreferenced.contains(&ObjectId::new(5, 0)),
        "the cross-reference table names object 5 and no object does"
    );
    assert_eq!(
        unreferenced.len(),
        1,
        "and everything else in the fixture is reached: {unreferenced:?}"
    );
    assert!(
        exam.reaches().reaches(ObjectId::new(4, 0)),
        "the page's own content stream among them"
    );
}

/// The row that asks an `ICCBased` space for its profile.
const PROFILE_ROW: &str = "graphics/icc-profiles-carry-the-tags-a-permitted-edition-requires";

/// The exemption's premise: a category entry whose name the content stream never states.
const UNINVOKED_STATE: &str = "5 0 obj\n<< /Type /ExtGState /TR /Identity >>\nendobj\n";

#[test]
fn a_named_resource_nothing_invokes_exempts_what_only_it_reaches() {
    let document = page_with(
        "<< /ExtGState << /GS0 5 0 R >> >>",
        "0 0 200 200 re f",
        UNINVOKED_STATE,
    );
    let exam = Examination::new(&document, Target::Four(Flavour::Plain));
    let exempt = exam.exempt();
    assert!(
        exempt.holds(ObjectId::new(5, 0)),
        "nothing in the content stream states /GS0, so the only route to object 5 is that entry"
    );
    assert_eq!(exempt.entries(), 1, "one such entry, and one only");
    assert!(
        exempt.stopped_at().is_none(),
        "and no bound stopped either walk"
    );
}

#[test]
fn a_named_resource_the_stream_invokes_exempts_nothing() {
    let document = page_with(
        "<< /ExtGState << /GS0 5 0 R >> >>",
        "/GS0 gs 0 0 200 200 re f",
        UNINVOKED_STATE,
    );
    let exam = Examination::new(&document, Target::Four(Flavour::Plain));
    assert!(
        exam.exempt().is_empty(),
        "the associated content stream states /GS0, so the resource is used for rendering"
    );
}

/// ISO 32000-2 §8.6.5.6: where the resources hold a default for the device space `rg`, `g` or `k`
/// selects, that default is the space of the operation, and the stream never says its name. So what
/// it leads to is used for rendering, is judged, and is nothing a converter may remove.
#[test]
fn a_default_colour_space_is_used_though_no_stream_names_it() {
    for (default, paint) in [
        ("DefaultGray", "0.5 g"),
        ("DefaultRGB", "1 0 0 rg"),
        ("DefaultCMYK", "0 0 0 1 k"),
    ] {
        let document = page_with(
            &format!("<< /ColorSpace << /{default} 5 0 R /C0 6 0 R >> >>"),
            &format!("{paint} 0 0 200 200 re f"),
            "5 0 obj\n[/ICCBased 99 0 R]\nendobj\n6 0 obj\n[/ICCBased 98 0 R]\nendobj\n",
        );
        let exam = Examination::new(&document, Target::Two(Level::B));
        let exempt = exam.exempt();
        assert!(!exempt.holds(ObjectId::new(5, 0)), "{default}");
        assert!(exempt.holds(ObjectId::new(6, 0)), "a space nothing selects");
        assert!(
            exempt
                .removable_entries(&exam)
                .iter()
                .all(|entry| !entry.name.as_bytes().starts_with(b"Default")),
            "{default} would take the colour with it"
        );
        assert!(
            failed(&document, Target::Two(Level::B)).contains(&PROFILE_ROW),
            "{default} names no stream and the page paints through it"
        );
    }
}

/// ISO 32000-2 §8.9.7: an inline image's samples, between `ID` and `EI`, are data rather than
/// tokens, so a sample byte that is `(` opens no string. The image here is one 8-bit grey sample,
/// and that sample is `(`; read as a token it would swallow `/GS0 gs` up to the `)` of the `Tj`
/// after it, and the resource the page invokes would be called one nothing invokes.
#[test]
fn a_name_after_an_inline_images_data_is_still_read() {
    let document = page_with(
        "<< /ExtGState << /GS0 5 0 R >> >>",
        "BI /W 1 /H 1 /BPC 8 /CS /G ID (\nEI /GS0 gs 0 0 200 200 re f BT (x) Tj ET",
        UNINVOKED_STATE,
    );
    let exam = Examination::new(&document, Target::Four(Flavour::Plain));
    assert!(
        exam.exempt().is_empty(),
        "the content stream states /GS0 after the image, so the resource is used for rendering"
    );
}

/// ISO 32000-2 §8.9.7 lets an inline image's `/CS` name a colour space the resources define, so
/// the image's dictionary states a name the exemption must read. Where the content survey has
/// walked the stream it stepped over the image, dictionary and all, and the exemption takes the
/// survey's names for the rest of the stream and reads only the dictionary (ADR 6358); either way
/// the colour space is invoked.
#[test]
fn a_colour_space_an_inline_images_dictionary_names_is_invoked() {
    let document = || {
        page_with(
            "<< /ColorSpace << /Cs0 5 0 R >> >>",
            "BI /W 1 /H 1 /BPC 8 /CS /Cs0 ID x\nEI 0 0 200 200 re f",
            "5 0 obj\n[/Indexed /DeviceGray 0 <00>]\nendobj\n",
        )
    };
    let surveyed = document();
    let exam = Examination::new(&surveyed, Target::Four(Flavour::Plain));
    let _ = exam.survey();
    assert!(
        exam.exempt().is_empty(),
        "read after the survey, the image's dictionary still states /Cs0"
    );
    let unsurveyed = document();
    let exam = Examination::new(&unsurveyed, Target::Four(Flavour::Plain));
    assert!(
        exam.exempt().is_empty(),
        "and read with no survey walked, the whole stream states it"
    );
}

/// A form stating no `/Resources`, whose one operator invokes `/GS0`.
fn resourceless_form(number: u32) -> String {
    let content = "/GS0 gs";
    format!(
        "{number} 0 obj\n<< /Subtype /Form /BBox [0 0 1 1] /Length {} >>\nstream\n{content}\n\
         endstream\nendobj\n",
        content.len()
    )
}

/// ISO 32000-2 §7.8.3's last bullet: a form that omits `/Resources` draws with "the resource
/// dictionary of the page on which they are used", so `/GS0`, which only that form states, is a
/// name the page's dictionary answers and not an unreferenced one (pdf.js `issue6541`'s shape).
#[test]
fn a_name_a_form_stating_no_resources_invokes_is_the_pages() {
    let document = page_with(
        "<< /ExtGState << /GS0 5 0 R >> /XObject << /Fm0 6 0 R >> >>",
        "/Fm0 Do",
        &format!("{UNINVOKED_STATE}{}", resourceless_form(6)),
    );
    let exam = Examination::new(&document, Target::Four(Flavour::Plain));
    assert!(
        !exam.exempt().holds(ObjectId::new(5, 0)),
        "the form the page draws states /GS0 and draws with the page's resources"
    );
    let undrawn = page_with(
        "<< /ExtGState << /GS0 5 0 R >> /XObject << /Fm0 6 0 R >> >>",
        "0 0 200 200 re f",
        &format!("{UNINVOKED_STATE}{}", resourceless_form(6)),
    );
    let exam = Examination::new(&undrawn, Target::Four(Flavour::Plain));
    assert!(
        exam.exempt().holds(ObjectId::new(5, 0)),
        "a form the page never draws lends it nothing, so the control still exempts /GS0"
    );
}

/// The page lends its dictionary at any depth: a form stating no `/Resources`, drawn by a form
/// stating its own, still looks `/GS0` up in the page's (ADR 1059's reading in `pdf_model`).
#[test]
fn a_form_stating_no_resources_inside_one_that_does_still_draws_from_the_page() {
    let outer = "/Fm1 Do";
    let document = page_with(
        "<< /ExtGState << /GS0 5 0 R >> /XObject << /Fm0 7 0 R >> >>",
        "/Fm0 Do",
        &format!(
            "{UNINVOKED_STATE}{}7 0 obj\n<< /Subtype /Form /BBox [0 0 1 1] \
             /Resources << /XObject << /Fm1 6 0 R >> >> /Length {} >>\nstream\n{outer}\n\
             endstream\nendobj\n",
            resourceless_form(6),
            outer.len()
        ),
    );
    let exam = Examination::new(&document, Target::Four(Flavour::Plain));
    assert!(
        !exam.exempt().holds(ObjectId::new(5, 0)),
        "the inner form's /GS0 is the page's to answer"
    );
}

#[test]
fn the_exemption_withdraws_a_failure_outside_the_carve_out() {
    let invoked = page_with(
        "<< /ExtGState << /GS0 5 0 R >> >>",
        "/GS0 gs 0 0 200 200 re f",
        UNINVOKED_STATE,
    );
    assert!(
        failed(&invoked, Target::Four(Flavour::Plain))
            .contains(&"graphics/no-transfer-function-in-a-graphics-state"),
        "section 6.2.5 forbids the TR key of a graphics state the page uses"
    );
    let uninvoked = page_with(
        "<< /ExtGState << /GS0 5 0 R >> >>",
        "0 0 200 200 re f",
        UNINVOKED_STATE,
    );
    assert!(
        !failed(&uninvoked, Target::Four(Flavour::Plain))
            .contains(&"graphics/no-transfer-function-in-a-graphics-state"),
        "and section 6.2.2's last sentence puts the same dictionary outside section 6.2.5's \
         population when nothing states its name, section 6.2.5 being outside both carve-outs"
    );
}

/// A stream ISO 19005 forbids the filter of, reached only by an uninvoked name.
const UNINVOKED_LZW: &str = "5 0 obj\n<< /Subtype /Form /Filter /LZWDecode /Length 0 /BBox \
                             [0 0 1 1] >>\nstream\n\nendstream\nendobj\n";

#[test]
fn the_carve_out_keeps_a_failure_the_exemption_would_otherwise_withdraw() {
    let document = page_with(
        "<< /XObject << /Fm0 5 0 R >> >>",
        "0 0 200 200 re f",
        UNINVOKED_LZW,
    );
    let exam = Examination::new(&document, Target::Four(Flavour::Plain));
    assert!(
        exam.exempt().holds(ObjectId::new(5, 0)),
        "the exemption's population reaches the form XObject nothing invokes"
    );
    assert!(
        failed(&document, Target::Four(Flavour::Plain)).contains(&"file-structure/no-lzw-filter"),
        "and ISO 19005-4 section 6.1.6.2 is inside the four object-syntax subclauses its own \
         section 6.2.2 takes back, so the failure stands"
    );
    assert!(
        failed(&document, Target::Two(Level::B)).contains(&"file-structure/no-lzw-filter"),
        "as ISO 19005-2 section 6.1.7.2 is inside TechNote 0010 A010's sections 6.1.2 to 6.1.13"
    );
}

#[test]
fn each_carve_out_is_the_range_its_own_part_states() {
    let two = Target::Two(Level::B);
    let four = Target::Four(Flavour::Plain);
    // A010's file-structure and implementation-limit subclauses, and part 4's four object-syntax
    // ones, are the clauses each part takes back from its own exemption.
    assert!(!exemption_narrows(Clauses::both("6.1.2", "6.1.2"), two));
    assert!(!exemption_narrows(Clauses::both("6.1.13", "6.1.13"), two));
    assert!(!exemption_narrows(Clauses::both("6.1.7.2", "6.1.6.2"), two));
    assert!(exemption_narrows(Clauses::both("6.2.5", "6.2.5"), two));
    assert!(exemption_narrows(Clauses::both("6.1.1", "6.1.1"), two));
    assert!(!exemption_narrows(Clauses::both("6.1.6", "6.1.6"), four));
    assert!(!exemption_narrows(Clauses::both("6.1.9", "6.1.9"), four));
    assert!(exemption_narrows(Clauses::both("6.1.13", "6.1.13"), four));
    assert!(exemption_narrows(Clauses::both("6.2.5", "6.2.5"), four));
    // Section 5.1's base standard is kept for both, which is A010's second sentence for part 2
    // and the direction that withdraws nothing for part 4.
    assert!(!exemption_narrows(Clauses::both("5.1", "5.1"), two));
    assert!(!exemption_narrows(Clauses::both("5.1", "5.1"), four));
    // A requirement the part does not state is not judged at all.
    assert!(!exemption_narrows(Clauses::only_four("6.2.5"), two));
}

/// An annex clause is inside the exemption, and that is the clause's answer rather than a parser's.
///
/// Both parts exempt an unreferenced named resource from every requirement of the **document**,
/// and a normative annex is part of the document, so nothing in Annex A or Annex B is carved back
/// out — only the file-structure ranges are. Three rows of the table cite an annex *with a
/// predicate*, and this pins their answer to the clause rather than to a parser's fall-through. `pdf_archive::withdrawal` carries the reading subclause by subclause.
#[test]
fn an_annex_clause_is_narrowed_like_any_other_requirement_of_the_document() {
    let two = Target::Two(Level::B);
    let four = Target::Four(Flavour::Plain);
    // ISO 19005-2 Annex B.1, what signing produces.
    assert!(exemption_narrows(Clauses::only_two("B.1"), two));
    // ISO 19005-4 Annex A.2, the embedded files a PDF/A-4f file carries, and Annex B.2.2, the
    // format of a 3D stream.
    assert!(exemption_narrows(Clauses::only_four("A.2"), four));
    assert!(exemption_narrows(Clauses::only_four("B.2.2"), four));
    // And the carve-outs are still the only thing that keeps a clause, whatever it is written in.
    assert!(!exemption_narrows(Clauses::only_four("6.1.6.1"), four));
}

/// ISO 32000-2 §7.7.3.3's `/Contents` is "either a single stream or an array of streams"; an
/// item that is an array naming itself is neither, and the exemption's reading of a page's names
/// reads the stream beside it and ends there rather than following the array for ever.
#[test]
fn a_contents_array_that_names_itself_ends_the_exemptions_reading() {
    let body = "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
                2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
                3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] \
                /Contents [6 0 R 4 0 R] /Resources << /ExtGState << /GS0 5 0 R >> >> >>\nendobj\n\
                4 0 obj\n[4 0 R]\nendobj\n\
                5 0 obj\n<< /Type /ExtGState /TR /Identity >>\nendobj\n\
                6 0 obj\n<< /Length 16 >>\nstream\n0 0 200 200 re f\nendstream\nendobj\n";
    let document = Document::open(assemble(body, "")).expect("the fixture is a valid PDF");
    let exam = Examination::new(&document, Target::Four(Flavour::Plain));
    assert!(
        exam.exempt().holds(ObjectId::new(5, 0)),
        "the page's one stream states no /GS0, so the only route to object 5 is that entry"
    );
}

/// ISO 32000-2 §7.3.10 lets any object be labelled as an indirect one, so a dictionary written
/// directly may be led back to by an object it names. Two such graphs through a page's resources:
/// a graphics state whose soft mask's `/G` (Table 142) is again a dictionary stating that mask,
/// and a Type 3 font (§9.6.4) whose `/Resources` state the same font. Neither direct dictionary
/// has a number to be remembered by, and the reading of what the page lends ends all the same.
#[test]
fn a_direct_resource_its_own_objects_lead_back_to_ends_the_exemptions_reading() {
    let mask = page_with(
        "<< /ExtGState << /G << /SMask 5 0 R >> /Unused 6 0 R >> >>",
        "/G gs",
        "5 0 obj\n<< /S /Luminosity /G << /SMask 5 0 R >> >>\nendobj\n\
         6 0 obj\n<< /Type /ExtGState >>\nendobj\n",
    );
    let font = page_with(
        "<< /Font << /F << /CharProcs << /a 4 0 R >> /Resources 5 0 R >> /Unused 6 0 R >> >>",
        "/F 1 Tf",
        "5 0 obj\n<< /Font << /F << /CharProcs << /a 4 0 R >> /Resources 5 0 R >> >> >>\nendobj\n\
         6 0 obj\n<< /Type /Font >>\nendobj\n",
    );
    for document in [mask, font] {
        let exam = Examination::new(&document, Target::Two(Level::B));
        let exempt = exam.exempt();
        assert_eq!(exempt.stopped_at(), None);
        assert!(
            exempt.holds(ObjectId::new(6, 0)),
            "the one entry nothing names is read as it is beside the graph that ends"
        );
    }
}

/// Two fonts written directly, sharing one `/Resources` object and stating no name in common, are
/// two places: what is remembered is the font and not the dictionary it draws with, so the
/// second font's glyph procedures are read as the first's are (ISO 32000-2 §7.8.3).
#[test]
fn two_direct_fonts_sharing_one_resources_dictionary_are_both_read() {
    let form = |name: &str| {
        format!(
            "<< /Type /XObject /Subtype /Form /BBox [0 0 9 9] /Length 7 >>\nstream\n/{name} gs\nendstream"
        )
    };
    let glyph = |name: &str| format!("<< /Length 6 >>\nstream\n/{name} Do\nendstream");
    let extra = format!(
        "5 0 obj\n<< /XObject << /X1 8 0 R /X2 9 0 R >> >>\nendobj\n\
         6 0 obj\n{}\nendobj\n7 0 obj\n{}\nendobj\n8 0 obj\n{}\nendobj\n9 0 obj\n{}\nendobj\n\
         10 0 obj\n<< /Type /ExtGState >>\nendobj\n11 0 obj\n<< /Type /ExtGState >>\nendobj\n",
        glyph("X1"),
        glyph("X2"),
        form("GS1"),
        form("GS2"),
    );
    let document = page_with(
        "<< /Font << /F1 << /CharProcs << /a 6 0 R >> /Resources 5 0 R >> \
         /F2 << /CharProcs << /a 7 0 R >> /Resources 5 0 R >> >> \
         /ExtGState << /GS1 10 0 R /GS2 11 0 R >> >>",
        "/F1 1 Tf /F2 1 Tf",
        &extra,
    );
    let exam = Examination::new(&document, Target::Two(Level::B));
    for state in [10, 11] {
        assert!(
            !exam.exempt().holds(ObjectId::new(state, 0)),
            "a form a glyph draws names object {state} out of the page's resources"
        );
    }
}

/// ISO 19005-2 section 6.2.2 exempts a resource its content stream does not reference, and what a
/// stream that did not decode references is not known: nothing it owns is exempt, or removable.
#[test]
fn a_resource_of_content_that_did_not_decode_is_not_exempt() {
    let page = |contents: &str, streams: &str| {
        let body = format!(
            "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
             2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
             3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] \
             /Contents {contents} /Resources << /ExtGState << /GS0 5 0 R >> \
             /XObject << /Fm 6 0 R >> >> >>\nendobj\n\
             4 0 obj\n<< /Length 6 >>\nstream\n/Fm Do\nendstream\nendobj\n\
             {UNINVOKED_STATE}{streams}"
        );
        let document = Document::open(assemble(&body, "")).expect("the fixture is a valid PDF");
        let exam = Examination::new(&document, Target::Four(Flavour::Plain));
        let exempt = exam.exempt();
        let holds = exempt.holds(ObjectId::new(5, 0));
        assert_eq!(!exempt.removable_entries(&exam).is_empty(), holds);
        holds
    };
    let form = |entries: &str, data: &str| {
        format!(
            "6 0 obj\n<< /Type /XObject /Subtype /Form /BBox [0 0 1 1] {entries} /Length {} >>\n\
             stream\n{data}\nendstream\nendobj\n",
            data.len()
        )
    };
    let refused = "/Filter /NoSuchFilter";
    // `7801` opens a Flate stream and `4B` begins a block of it that never ends.
    let cut = "/Filter [/ASCIIHexDecode /FlateDecode]";
    assert!(page("4 0 R", &form("", "0 g")));
    for (entries, data) in [(refused, "0 g"), (cut, "78014B>")] {
        // The page's own content.
        let own = format!(
            "{}7 0 obj\n<< {entries} /Length {} >>\nstream\n{data}\nendstream\nendobj\n",
            form("", "0 g"),
            data.len()
        );
        assert!(!page("7 0 R", &own), "{entries}");
        assert!(!page("[4 0 R 7 0 R]", &own), "{entries}");
        // A form drawing with the page's dictionary, for stating none of its own.
        assert!(!page("4 0 R", &form(entries, data)), "{entries}");
    }
}
