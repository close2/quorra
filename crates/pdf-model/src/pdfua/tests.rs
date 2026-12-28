//! The identification read, the decision settled, and the check, each against a packet or a file
//! whose every entry comes from ISO 14289-1 or ISO 14289-2.
#![expect(
    clippy::doc_markdown,
    reason = "the font tests quote ISO 14289-1 verbatim, and a backtick inside a quotation would \
              make it something other than the standard's words"
)]

mod table_5;

use std::collections::BTreeMap;

use pdf_syntax::{Document, Object, ObjectId};

use super::{
    Claim, FontRule, FormBreach, HeaderBreach, How, Settlement, TableBreach, Unmet, Unshown, check,
    settle_packet, settle_update, warnings,
};
use crate::xmp::{DC, PDFUAID, Xmp};

/// Part 1's Table 1, written as child elements, beside `dc:title` (part 1 §7.1).
const PART_1: &str = "<?xpacket begin=\"\u{feff}\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\
<x:xmpmeta xmlns:x=\"adobe:ns:meta/\"><rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\
<rdf:Description rdf:about=\"\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\">\
<dc:title><rdf:Alt><rdf:li xml:lang=\"x-default\">A title</rdf:li></rdf:Alt></dc:title></rdf:Description>\
<rdf:Description rdf:about=\"\" xmlns:pdfuaid=\"http://www.aiim.org/pdfua/ns/id/\">\
<pdfuaid:part>1</pdfuaid:part></rdf:Description></rdf:RDF></x:xmpmeta><?xpacket end=\"w\"?>";

/// Part 2's Table 1, written as attributes under the prefix clause 5 requires.
const PART_2: &str = "<x:xmpmeta xmlns:x=\"adobe:ns:meta/\"><rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\
<rdf:Description rdf:about=\"\" xmlns:pdfuaid=\"http://www.aiim.org/pdfua/ns/id/\" pdfuaid:part=\"2\" pdfuaid:rev=\"2024\"/>\
</rdf:RDF></x:xmpmeta>";

/// Part 2's Table 1 under a prefix other than the required one: a prefix is not a name, so this
/// is still the identification, and clause 5's required prefix is a requirement of its own.
const PART_2_SPELLED_UA: &str = "<x:xmpmeta xmlns:x=\"adobe:ns:meta/\"><rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\
<rdf:Description rdf:about=\"\" xmlns:ua=\"http://www.aiim.org/pdfua/ns/id/\" ua:part=\"2\" ua:rev=\"2024\"/>\
</rdf:RDF></x:xmpmeta>";

/// A tagged one-page file whose catalog's packet is `packet`, with `catalog_extra` in the catalog.
fn tagged(packet: &str, catalog_extra: &str) -> Document {
    use std::fmt::Write as _;
    let objects = [
        format!(
            "<< /Type /Catalog /Pages 2 0 R /Metadata 4 0 R /StructTreeRoot 5 0 R \
             /MarkInfo << /Marked true >> {catalog_extra}>>"
        ),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] >>".to_owned(),
        format!(
            "<< /Type /Metadata /Subtype /XML /Length {} >>\nstream\n{packet}\nendstream",
            packet.len()
        ),
        "<< /Type /StructTreeRoot >>".to_owned(),
    ];
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        let _ = write!(out, "{} 0 obj\n{body}\nendobj\n", index.saturating_add(1));
    }
    let xref_at = out.len();
    let _ = write!(out, "xref\n0 6\n0000000000 65535 f \n");
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size 6 /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    Document::open(out.into_bytes()).expect("a valid file")
}

/// ISO 14289-1 clause 5: `pdfuaid:part` is the part; amendments and corrigenda are optional.
#[test]
fn part_1_s_identification_is_read() {
    let claim =
        Claim::in_packet(&Xmp::parse(PART_1.as_bytes()).expect("a packet")).expect("a claim");
    assert_eq!(claim.part_number(), Some(1));
    assert_eq!(claim.revision, None);
    assert_eq!(claim.name(), "PDF/UA-1");
}

/// ISO 14289-2 clause 5: `pdfuaid:rev` beside the part, read through the namespace whatever the
/// prefix.
#[test]
fn part_2_s_identification_is_read_with_its_revision() {
    let claim = Claim::in_packet(&Xmp::parse(PART_2_SPELLED_UA.as_bytes()).expect("a packet"))
        .expect("a claim");
    assert_eq!(claim.part_number(), Some(2));
    assert_eq!(claim.revision.as_deref(), Some("2024"));
    assert_eq!(claim.name(), "PDF/UA-2 (2024)");
}

/// Both parts' clause 5: "The required schema namespace prefix is pdfuaid." A claim spelled with
/// another prefix is still read as the claim, and the spelling is unmet; and part 2's
/// `pdfuaid:rev` "shall be the four digits of the year of publication or revision", which for
/// ISO 14289-2:2024 is 2024 alone (ADR 4861).
#[test]
fn the_identification_is_spelled_pdfuaid_and_part_2_s_revision_is_2024() {
    let extra = "/Lang (en-GB) /ViewerPreferences << /DisplayDocTitle true >> ";
    let part_1_amended = PART_1.replace(
        "<pdfuaid:part>1</pdfuaid:part>",
        "<pdfuaid:part>1</pdfuaid:part><pdfuaia:amd xmlns:pdfuaia=\"http://www.aiim.org/pdfua/ns/id/\">\
         2015</pdfuaia:amd>",
    );
    let document = tagged(&part_1_amended, extra);
    let claim = Claim::of(&document).expect("a claim");
    assert_eq!(claim.amendment.as_deref(), Some("2015"));
    assert_eq!(
        check(&document, &claim),
        vec![Unmet::IdentificationPrefix {
            property: "amd".to_owned(),
            prefix: "pdfuaia".to_owned(),
        }]
    );
    let spelled = tagged(PART_2_SPELLED_UA, extra);
    let found = check(&spelled, &Claim::of(&spelled).expect("a claim"));
    for property in ["part", "rev"] {
        assert!(
            found.contains(&Unmet::IdentificationPrefix {
                property: property.to_owned(),
                prefix: "ua".to_owned(),
            }),
            "{found:?}"
        );
    }
    let required = tagged(PART_2, extra);
    let found = check(&required, &Claim::of(&required).expect("a claim"));
    assert!(
        !found
            .iter()
            .any(|unmet| matches!(unmet, Unmet::IdentificationPrefix { .. } | Unmet::Revision)),
        "{found:?}"
    );
    let earlier = tagged(&PART_2.replace("2024", "2018"), extra);
    let found = check(&earlier, &Claim::of(&earlier).expect("a claim"));
    assert!(found.contains(&Unmet::Revision), "{found:?}");
}

/// A writer with nothing it cannot show keeps the claim and the packet's bytes.
#[test]
fn nothing_unshown_keeps_the_claim() {
    let (bytes, settlement) = settle_packet(PART_1.as_bytes(), &[]);
    assert_eq!(bytes, PART_1.as_bytes());
    assert!(matches!(settlement, Settlement::Kept(_)));
}

/// A writer that cannot show the part kept loses the identification, and only it: `dc:title`
/// stays, and the loss names the part.
#[test]
fn something_unshown_cuts_the_identification_and_names_the_loss() {
    for packet in [PART_1, PART_2] {
        let (bytes, settlement) = settle_packet(packet.as_bytes(), &[Unshown::TitleRemoved]);
        let read = Xmp::parse(&bytes).expect("still a packet");
        assert_eq!(read.text(PDFUAID, "part"), None);
        assert_eq!(read.text(PDFUAID, "rev"), None);
        if packet == PART_1 {
            assert_eq!(read.text(DC, "title"), Some("A title"));
        }
        assert!(matches!(
            &settlement,
            Settlement::Removed {
                how: How::Identification,
                ..
            }
        ));
        let loss = settlement.loss().expect("a loss");
        assert!(loss.starts_with("PDF/UA-"), "{loss}");
        assert!(loss.contains("identification removed"), "{loss}");
    }
}

/// The incremental writers' route: the update gains the packet without the claim, at the object
/// the catalog names.
#[test]
fn an_update_gains_the_packet_without_the_claim() {
    let document = tagged(PART_1, "");
    let mut replacements: BTreeMap<ObjectId, Object> = BTreeMap::new();
    let settlement = settle_update(
        &document,
        &[Unshown::AnnotationsOutsideTree],
        &mut replacements,
    );
    assert!(matches!(settlement, Settlement::Removed { .. }));
    let written = replacements
        .get(&ObjectId {
            number: 4,
            generation: 0,
        })
        .and_then(Object::as_stream)
        .expect("the packet replaced in its own object");
    let read = Xmp::parse(&written.data).expect("a packet");
    assert_eq!(read.text(PDFUAID, "part"), None);

    let mut untouched: BTreeMap<ObjectId, Object> = BTreeMap::new();
    assert!(matches!(
        settle_update(&document, &[], &mut untouched),
        Settlement::Kept(_)
    ));
    assert!(untouched.is_empty());
}

/// Part 1 §7.1's `dc:title` and `/DisplayDocTitle`, read by the check.
#[test]
fn the_check_reads_the_title_and_its_display() {
    let claim =
        Claim::in_packet(&Xmp::parse(PART_1.as_bytes()).expect("a packet")).expect("a claim");
    let meets = tagged(
        PART_1,
        "/Lang (en-GB) /ViewerPreferences << /DisplayDocTitle true >> ",
    );
    assert_eq!(check(&meets, &claim), Vec::new());
    let undisplayed = tagged(PART_1, "/Lang (en-GB) ");
    assert_eq!(check(&undisplayed, &claim), vec![Unmet::TitleNotDisplayed]);
}

/// Part 2 clause 5 requires `pdfuaid:rev`; a part 2 claim without it is unmet. The file's empty
/// structure tree root holds no `Document`, which ISO 14289-2 section 8.2.5.2 also requires.
#[test]
fn part_2_without_its_revision_is_unmet() {
    let claim = Claim {
        part: "2".to_owned(),
        revision: None,
        amendment: None,
        corrigenda: None,
    };
    let document = tagged(
        PART_1,
        "/Lang (en-GB) /ViewerPreferences << /DisplayDocTitle true >> ",
    );
    assert_eq!(
        check(&document, &claim),
        vec![Unmet::Revision, Unmet::DocumentRoot]
    );
}

/// 2505-P02: a markup a person adds is not filed into the structure tree, so the viewer's save
/// writes the packet without the claim and says so; a save that adds nothing keeps it.
#[test]
fn the_viewers_save_settles_the_claim() {
    let document = tagged(PART_1, "/ViewerPreferences << /DisplayDocTitle true >> ");
    let page = ObjectId {
        number: 3,
        generation: 0,
    };
    let mut view = crate::view::ViewState::of(&document);
    view.add_markup(
        &document,
        page,
        crate::view::Markup::Highlight,
        [1.0, 1.0, 0.0],
        &[[10.0, 110.0, 90.0, 110.0, 10.0, 100.0, 90.0, 100.0]],
    )
    .expect("one quadrilateral is something to mark up");
    let written = view.save(&document).expect("it can be written");
    let loss = written.accessibility.loss().expect("the claim went");
    assert!(
        loss.starts_with("PDF/UA-1 identification removed"),
        "{loss}"
    );
    let saved = Document::open(written.bytes).expect("what was written opens");
    assert_eq!(Claim::of(&saved), None);

    let untouched = crate::view::ViewState::of(&document)
        .save(&document)
        .expect("it can be written");
    assert!(matches!(untouched.accessibility, Settlement::Kept(_)));
    assert!(untouched.unchanged);
}

/// A file of `objects`, numbered from 1, with the first as the catalog.
fn file_of(objects: &[String]) -> Document {
    use std::fmt::Write as _;
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        let _ = write!(out, "{} 0 obj\n{body}\nendobj\n", index.saturating_add(1));
    }
    let xref_at = out.len();
    let size = objects.len().saturating_add(1);
    let _ = write!(out, "xref\n0 {size}\n0000000000 65535 f \n");
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    Document::open(out.into_bytes()).expect("a valid file")
}

/// A part 1 file meeting its part: one page whose one marked-content sequence is a `P` in a
/// `Document`, reached through §14.7.5.4's parent tree, and no annotation yet.
fn conforming_part_1() -> Document {
    part_1_drawing("/P <</MCID 0>> BDC EMC", "", &[])
}

/// [`conforming_part_1`]'s file with `content` as the page's content, `resources` inside its
/// resource dictionary, and `extra` numbered from object 10.
fn part_1_drawing(content: &str, resources: &str, extra: &[&str]) -> Document {
    part_1_drawing_with("", content, resources, extra)
}

/// [`part_1_drawing`] with `catalog_extra` in the catalog.
fn part_1_drawing_with(
    catalog_extra: &str,
    content: &str,
    resources: &str,
    extra: &[&str],
) -> Document {
    part_1_stating("/Lang (en-GB) ", catalog_extra, content, resources, extra)
}

/// [`part_1_drawing_with`] with `lang` as the catalog's language entry, or none where it is empty.
fn part_1_stating(
    lang: &str,
    catalog_extra: &str,
    content: &str,
    resources: &str,
    extra: &[&str],
) -> Document {
    let mut objects = vec![
        format!(
            "<< /Type /Catalog /Pages 2 0 R /Metadata 4 0 R /StructTreeRoot 5 0 R /MarkInfo << \
             /Marked true >> /ViewerPreferences << /DisplayDocTitle true >> {lang}{catalog_extra}>>"
        ),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /StructParents 0 /Contents 8 0 \
             R /Resources << {resources} >> >>"
        ),
        format!(
            "<< /Type /Metadata /Subtype /XML /Length {} >>\nstream\n{PART_1}\nendstream",
            PART_1.len()
        ),
        "<< /Type /StructTreeRoot /K 6 0 R /ParentTree 7 0 R /ParentTreeNextKey 1 >>".to_owned(),
        "<< /Type /StructElem /S /Document /P 5 0 R /K [9 0 R] >>".to_owned(),
        "<< /Nums [0 [9 0 R]] >>".to_owned(),
        format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        ),
        "<< /Type /StructElem /S /P /P 6 0 R /Pg 3 0 R /K 0 >>".to_owned(),
    ];
    objects.extend(extra.iter().map(|object| (*object).to_owned()));
    file_of(&objects)
}

/// What [`check`] finds of `document` under its own part 1 claim.
fn unmet_in(document: &Document) -> Vec<Unmet> {
    check(document, &Claim::of(document).expect("a claim"))
}

/// ADR 4687: part 1 section 7.1 with ISO 32000-1:2008 14.8.2.2.2 — a path painted in no
/// sequence is neither tagged nor an artifact, and an artifact sequence inside a tagged one is
/// both; a path inside either alone is neither breach.
#[test]
fn content_is_tagged_or_an_artifact_and_never_both() {
    let unmarked = part_1_drawing("0 0 10 10 re f /P <</MCID 0>> BDC EMC", "", &[]);
    assert_eq!(
        unmet_in(&unmarked),
        vec![Unmet::ContentUnmarked {
            part: 1,
            page: 1,
            what: "a painted path"
        }]
    );
    let both = part_1_drawing(
        "/P <</MCID 0>> BDC /Artifact BMC 0 0 10 10 re f EMC EMC",
        "",
        &[],
    );
    assert_eq!(
        unmet_in(&both),
        vec![Unmet::ArtifactTagged {
            part: 1,
            page: 1,
            what: "a painted path"
        }]
    );
    let either = part_1_drawing(
        "/P <</MCID 0>> BDC 0 0 10 10 re f EMC /Artifact BMC 0 0 5 5 re S EMC 0 0 1 1 re n",
        "",
        &[],
    );
    assert_eq!(
        unmet_in(&either),
        Vec::new(),
        "a path no operator paints is no mark"
    );
    let claimed = part_1_drawing("/Artifact <</MCID 0>> BDC 0 0 10 10 re f EMC", "", &[]);
    assert_eq!(
        unmet_in(&claimed),
        Vec::new(),
        "one sequence the tree claims is the tree's, whatever its tag"
    );
    let unclaimed = part_1_drawing(
        "/P <</MCID 7>> BDC 0 0 10 10 re f EMC /P <</MCID 0>> BDC EMC",
        "",
        &[],
    );
    assert_eq!(
        unmet_in(&unclaimed),
        vec![Unmet::ContentUnmarked {
            part: 1,
            page: 1,
            what: "a painted path"
        }],
        "an /MCID no element claims tags nothing"
    );
}

/// 3421-C08: a page past the allowance of nested streams is not read to its end, and what lies
/// there — here an unmarked path — is judged by no rule, so the check does not answer that the part
/// is met.
#[test]
fn a_page_not_read_to_its_end_keeps_no_claim() {
    let forms: Vec<String> = (0..40)
        .map(|level| {
            let (resources, content) = if level == 39 {
                (String::new(), "0 0 9 9 re f")
            } else {
                (
                    format!("/XObject << /F {} 0 R >>", level + 11),
                    "0 g /F Do /F Do",
                )
            };
            format!(
                "<< /Type /XObject /Subtype /Form /BBox [0 0 200 200] /Resources << {resources} >> \
                 /Length {} >>\nstream\n{content}\nendstream",
                content.len()
            )
        })
        .collect();
    let forms: Vec<&str> = forms.iter().map(String::as_str).collect();
    let document = part_1_drawing(
        "/P <</MCID 0>> BDC EMC /Artifact BMC /F Do EMC 0 0 9 9 re f",
        "/XObject << /F 10 0 R >>",
        &forms,
    );
    let found = unmet_in(&document);
    assert!(
        found.contains(&Unmet::ContentUnread { part: 1, page: 1 }),
        "{found:?}"
    );
    let survey = crate::content::survey(
        &document,
        &crate::Pages::new(&document).get(0).expect("a page"),
    );
    assert!(survey.truncated(), "the survey says that it stopped");
}

/// Part 2 section 8.3.1 makes ISO 32000-2's "should" of an explicit artifact a requirement, so
/// unmarked content is a breach under part 2 too, cited there.
#[test]
fn part_2_asks_unmarked_content_be_explicitly_an_artifact() {
    let unmarked = part_1_drawing("0 0 10 10 re f /P <</MCID 0>> BDC EMC", "", &[]);
    let claim = Claim {
        part: "2".to_owned(),
        revision: Some("2024".to_owned()),
        amendment: None,
        corrigenda: None,
    };
    let found = check(&unmarked, &claim);
    let breach = Unmet::ContentUnmarked {
        part: 2,
        page: 1,
        what: "a painted path",
    };
    assert!(found.contains(&breach), "{found:?}");
    assert!(breach.to_string().ends_with("(ISO 14289-2 8.3.1)"));
}

/// A form's marks stand by the sections around the `Do` that drew it as well as by its own.
#[test]
fn a_form_stands_by_the_sections_around_its_do() {
    let form = "<< /Type /XObject /Subtype /Form /BBox [0 0 10 10] /Length 14 >>\nstream\n0 0 10 10 re f\nendstream";
    let resources = "/XObject << /Fm0 10 0 R >>";
    let inside = part_1_drawing("/P <</MCID 0>> BDC /Fm0 Do EMC", resources, &[form]);
    assert_eq!(unmet_in(&inside), Vec::new());
    let outside = part_1_drawing("/Fm0 Do /P <</MCID 0>> BDC EMC", resources, &[form]);
    assert_eq!(
        unmet_in(&outside),
        vec![Unmet::ContentUnmarked {
            part: 1,
            page: 1,
            what: "a painted path"
        }]
    );
}

/// ADR 4687: part 1 section 7.21.4.1 — a font used for rendering embeds its program, and NOTE 2
/// exempts one shown only in rendering mode 3.
#[test]
fn a_font_rendered_from_no_program_is_unmet_and_mode_3_is_exempt() {
    let font = "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>";
    let resources = "/Font << /F1 10 0 R >>";
    let rendered = part_1_drawing(
        "/P <</MCID 0>> BDC BT /F1 12 Tf (A) Tj ET EMC",
        resources,
        &[font],
    );
    assert_eq!(
        unmet_in(&rendered),
        vec![Unmet::Font {
            part: 1,
            font: "10 0 R".to_owned(),
            rule: FontRule::NotEmbedded
        }]
    );
    let invisible = part_1_drawing(
        "/P <</MCID 0>> BDC BT 3 Tr /F1 12 Tf (A) Tj ET EMC",
        resources,
        &[font],
    );
    assert_eq!(unmet_in(&invisible), Vec::new());
}

/// The font rules [`check`] finds of `document` under `claim`, each with its font.
fn font_rules_shown(document: &Document, claim: &Claim) -> Vec<FontRule> {
    check(document, claim)
        .into_iter()
        .filter_map(|unmet| match unmet {
            Unmet::Font { rule, .. } => Some(rule),
            _ => None,
        })
        .collect()
}

/// A page showing `A` from a `TrueType` font embedding Liberation Sans, whose `cmap` carries
/// (0, 3), (1, 0) and (3, 1), with the descriptor `flags` and the font dictionary's `encoding`;
/// `mode` is the text rendering mode.
fn liberation_page(flags: u32, encoding: &str, mode: u32) -> Document {
    use std::fmt::Write as _;
    let program = include_bytes!("../../../../data/standard-fonts/LiberationSans-Regular.ttf");
    let mut hex = String::with_capacity(program.len().saturating_mul(2).saturating_add(1));
    for byte in program {
        let _ = write!(hex, "{byte:02X}");
    }
    hex.push('>');
    let font = format!(
        "<< /Type /Font /Subtype /TrueType /BaseFont /LiberationSans /FirstChar 65 /LastChar 65 \
         /Widths [667] /FontDescriptor 11 0 R {encoding} >>"
    );
    let descriptor = format!(
        "<< /Type /FontDescriptor /FontName /LiberationSans /Flags {flags} /ItalicAngle 0 \
         /Ascent 905 /Descent -212 /CapHeight 729 /StemV 80 /FontBBox [-544 -303 1302 980] \
         /FontFile2 12 0 R >>"
    );
    let stream = format!(
        "<< /Length {} /Length1 {} /Filter /ASCIIHexDecode >>\nstream\n{hex}\nendstream",
        hex.len(),
        program.len()
    );
    part_1_drawing(
        &format!("/P <</MCID 0>> BDC BT {mode} Tr /F1 12 Tf (A) Tj ET EMC"),
        "/Font << /F1 10 0 R >>",
        &[&font, &descriptor, &stream],
    )
}

/// ADR 4887: part 1 section 7.21.6 — a symbolic font's program carries "exactly one encoding" or
/// at least Microsoft Symbol (3, 0) — and part 2 section 8.4.5.7 — Microsoft Symbol "or the Mac
/// Roman" — read the same three subtables differently, and only of a font used for rendering; a
/// non-symbolic font carrying Microsoft Unicode meets both, `Differences` and all.
#[test]
fn a_rendered_truetype_program_s_cmap_is_read_by_each_part_s_wording() {
    let cmap = |rules: Vec<FontRule>| {
        rules
            .into_iter()
            .filter(|rule| {
                matches!(
                    rule,
                    FontRule::CmapSubtables(_) | FontRule::DifferencesWithoutUnicodeCmap
                )
            })
            .collect::<Vec<_>>()
    };
    let symbolic = liberation_page(4, "", 0);
    assert_eq!(
        cmap(font_rules_shown(&symbolic, &part_1())),
        vec![FontRule::CmapSubtables("(0, 3), (1, 0), (3, 1)".to_owned())]
    );
    assert_eq!(cmap(font_rules_shown(&symbolic, &part_2())), Vec::new());
    let unrendered = liberation_page(4, "", 3);
    assert_eq!(cmap(font_rules_shown(&unrendered, &part_1())), Vec::new());
    let non_symbolic = liberation_page(
        32,
        "/Encoding << /BaseEncoding /WinAnsiEncoding /Differences [65 /A] >>",
        0,
    );
    for claim in [part_1(), part_2()] {
        assert_eq!(cmap(font_rules_shown(&non_symbolic, &claim)), Vec::new());
    }
}

/// ADR 4887: part 1 section 7.21.7's and part 2 section 8.4.5.8's exemption for "Type 1 and Type 3
/// fonts where the glyph names of the glyphs referenced are all contained in the Adobe Glyph List
/// or the set of named characters in the Symbol font" — a Type 3 font with no `ToUnicode` that
/// shows only `A` meets it, in any rendering mode, and one that shows a glyph named outside both
/// lists does not.
#[test]
fn a_type_3_font_without_to_unicode_references_only_listed_names() {
    let font = "<< /Type /Font /Subtype /Type3 /FontBBox [0 0 1 1] /FontMatrix [0.001 0 0 0.001 0 \
                0] /CharProcs << /A 11 0 R /zzunlisted 11 0 R >> /Encoding << /Differences [65 /A \
                /zzunlisted] >> /FirstChar 65 /LastChar 66 /Widths [500 500] >>";
    let procedure = "<< /Length 8 >>\nstream\n500 0 d0\nendstream";
    let shown = |text: &str| {
        part_1_drawing(
            &format!("/P <</MCID 0>> BDC BT 3 Tr /T3 12 Tf ({text}) Tj ET EMC"),
            "/Font << /T3 10 0 R >>",
            &[font, procedure],
        )
    };
    let named = |rules: Vec<FontRule>| {
        rules
            .into_iter()
            .filter(|rule| matches!(rule, FontRule::ToUnicodeGlyphName(_)))
            .collect::<Vec<_>>()
    };
    for claim in [part_1(), part_2()] {
        assert_eq!(named(font_rules_shown(&shown("A"), &claim)), Vec::new());
        assert_eq!(
            named(font_rules_shown(&shown("AB"), &claim)),
            vec![FontRule::ToUnicodeGlyphName("zzunlisted".to_owned())]
        );
    }
}

/// Part 1 section 7.21.8: a code a Type 3 font's encoding sends to `.notdef` is a reference to it
/// "regardless of text rendering mode".
#[test]
fn a_type_3_code_named_notdef_is_a_reference_in_every_mode() {
    let font = "<< /Type /Font /Subtype /Type3 /FontBBox [0 0 1 1] /FontMatrix [0.001 0 0 0.001 0 \
                0] /CharProcs << /a 11 0 R >> /Encoding << /Differences [0 /.notdef /a] >> \
                /FirstChar 0 /LastChar 1 /Widths [0 500] /ToUnicode 12 0 R >>";
    let procedure = "<< /Length 8 >>\nstream\n500 0 d0\nendstream";
    let map = "/CIDInit /ProcSet findresource begin 12 dict begin begincmap /CMapName /T3 def 1 \
               begincodespacerange <00> <01> endcodespacerange 2 beginbfchar <00> <0041> <01> \
               <0061> endbfchar endcmap CMapName currentdict /CMap defineresource pop end end";
    let map = format!("<< /Length {} >>\nstream\n{map}\nendstream", map.len());
    let resources = "/Font << /T3 10 0 R >>";
    let shown = part_1_drawing(
        "/P <</MCID 0>> BDC BT 3 Tr /T3 12 Tf <0001> Tj ET EMC",
        resources,
        &[font, procedure, &map],
    );
    assert_eq!(
        unmet_in(&shown),
        vec![Unmet::Font {
            part: 1,
            font: "10 0 R".to_owned(),
            rule: FontRule::Notdef(0)
        }]
    );
}

/// ADR 4688: part 1 section 7.3's `Figure` states `/Alt` or `/ActualText`, and section 7.7's
/// `Formula` states `/Alt`, each read through the role map.
#[test]
fn a_figure_or_a_formula_without_a_description_is_unmet() {
    let undescribed =
        |element: &str| {
            let content = "/P <</MCID 0>> BDC EMC";
            let document = file_of(&[
            "<< /Type /Catalog /Pages 2 0 R /Metadata 4 0 R /StructTreeRoot 5 0 R /MarkInfo << \
             /Marked true >> /ViewerPreferences << /DisplayDocTitle true >> /Lang (en-GB) >>"
                .to_owned(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /StructParents 0 /Contents 8 0 \
             R >>"
                .to_owned(),
            format!(
                "<< /Type /Metadata /Subtype /XML /Length {} >>\nstream\n{PART_1}\nendstream",
                PART_1.len()
            ),
            "<< /Type /StructTreeRoot /K 6 0 R /ParentTree 7 0 R /ParentTreeNextKey 1 /RoleMap << \
             /Picture /Figure >> >>"
                .to_owned(),
            "<< /Type /StructElem /S /Document /P 5 0 R /K [9 0 R] >>".to_owned(),
            "<< /Nums [0 [9 0 R]] >>".to_owned(),
            format!("<< /Length {} >>\nstream\n{content}\nendstream", content.len()),
            format!("<< /Type /StructElem /S /{element} /P 6 0 R /Pg 3 0 R /K 0 >>"),
        ]);
            unmet_in(&document)
        };
    assert_eq!(
        undescribed("Picture"),
        vec![Unmet::Undescribed {
            part: 1,
            element: "Figure"
        }]
    );
    assert_eq!(
        undescribed("Formula"),
        vec![Unmet::Undescribed {
            part: 1,
            element: "Formula"
        }]
    );
    assert_eq!(undescribed("P"), Vec::new());
}

/// The page of [`conforming_part_1`].
const PAGE: ObjectId = ObjectId {
    number: 3,
    generation: 0,
};

/// 2505-P02: a note a person adds to a PDF/UA document is filed into the structure tree in the
/// same update — an `Annot` element holding Table 358's object reference, after the page's own
/// content, its key in the parent tree and `/Tabs /S` on the page (ISO 14289-1 sections 7.18.1 and
/// 7.18.3). Its appearance sets its text in a standard font that embeds no program, which part 1
/// section 7.21.4.1 refuses of a font used for rendering in any content stream, so the save takes
/// the claim and names that (ADR 4689) — and the filing is still what the parts ask.
#[test]
fn a_note_added_by_the_viewer_is_filed_and_its_unembedded_font_takes_the_claim() {
    let document = conforming_part_1();
    let claim = Claim::of(&document).expect("a claim");
    assert_eq!(
        check(&document, &claim),
        Vec::new(),
        "the input meets part 1"
    );
    let mut view = crate::view::ViewState::of(&document);
    let note = view
        .add_free_text(
            &document,
            PAGE,
            [20.0, 20.0, 120.0, 60.0],
            "A note",
            [0.0; 3],
        )
        .expect("a box is something to write in");
    let written = view.save(&document).expect("it can be written");
    assert!(
        matches!(
            &written.accessibility,
            Settlement::Removed { because, .. }
                if because == &[Unshown::AppearanceFontNotEmbedded]
        ),
        "{:?}",
        written.accessibility.loss()
    );
    let saved = Document::open(written.bytes).expect("what was written opens");
    assert!(
        check(&saved, &claim).iter().all(|unmet| matches!(
            unmet,
            Unmet::Font {
                rule: FontRule::NotEmbedded,
                ..
            }
        )),
        "the font is the only thing the part finds unmet"
    );
    let annot = saved.get(note);
    let key = saved
        .get_key(annot.as_dict().expect("a dictionary"), "StructParent")
        .as_integer()
        .expect("filed");
    assert_eq!(key, 1, "§14.7.5.4's next key");
    let document_element = saved.get(ObjectId {
        number: 6,
        generation: 0,
    });
    let kids = saved.get_key(document_element.as_dict().expect("an element"), "K");
    assert_eq!(
        kids.as_array().map(<[Object]>::len),
        Some(2),
        "after the page's P"
    );
}

/// ADR 4941: a note a person types into a PDF/UA document is filed under an element that states
/// the language their host says they type in, where what the element inherits — the catalog's
/// `/Lang`, ISO 32000-2 §14.9.2.2 — says another; the same tag in another case is the same
/// language, and the element states nothing.
#[test]
fn a_typed_note_s_element_states_the_host_s_language_where_the_catalog_states_another() {
    let lang_of_filed = |document: &Document, typing: Option<&str>| {
        let mut view = crate::view::ViewState::of(document);
        view.set_typing_language(
            typing.and_then(|tag| crate::view::LanguageTag::stated(tag).expect("a language tag")),
        );
        let note = view
            .add_free_text(
                document,
                PAGE,
                [20.0, 20.0, 120.0, 60.0],
                "Ein Hinweis",
                [0.0; 3],
            )
            .expect("a box is something to write in");
        let written = view.save(document).expect("it can be written");
        let saved = Document::open(written.bytes).expect("what was written opens");
        let annot = saved.get(note);
        let element = super::filed_element(
            &saved,
            saved
                .get_key(annot.as_dict().expect("a dictionary"), "StructParent")
                .as_integer()
                .expect("filed"),
            note,
        )
        .expect("an element");
        let lang = saved
            .get_key(&element, "Lang")
            .as_string()
            .map(<[u8]>::to_vec);
        (lang, written.accessibility, saved)
    };
    let document = conforming_part_1();
    let (lang, _, saved) = lang_of_filed(&document, Some("de-AT"));
    assert_eq!(lang.as_deref(), Some(&b"de-AT"[..]));
    // The free text's unembedded font takes the claim from the saved file; the part is read
    // all the same.
    assert!(
        !unmet_in_claim(&saved, &Claim::of(&document).expect("a claim"))
            .iter()
            .any(|unmet| matches!(unmet, Unmet::LanguageUndetermined { .. })),
        "the note's language is determined"
    );
    let (lang, _, _) = lang_of_filed(&document, Some("EN-gb"));
    assert_eq!(lang, None, "BCP 47 tags compare without case");
    let (lang, _, _) = lang_of_filed(&document, None);
    assert_eq!(lang, None, "no host statement, nothing written");
}

/// ADR 5126: the tag a host states is judged by RFC 5646's grammar, the one
/// `structure::well_formed_language_tag` keeps, and not by a subtag's shape alone: forms of
/// letters and digits joined by hyphens that the grammar has no production for are refused.
#[test]
fn a_stated_language_is_held_to_bcp_47_s_grammar() {
    for tag in ["de-AT", "sr-Latn-RS", "de-CH-x-phonebk", "i-klingon"] {
        assert!(super::is_language_tag(tag), "{tag} is a tag");
    }
    for tag in ["de-AT-a", "en-ab1", "de-419-DE", "en-a-bbb-x", ""] {
        assert!(!super::is_language_tag(tag), "{tag:?} is not a tag");
    }
}

/// ADR 5125: a save reads the host's typing language only where the document claims the part and
/// the save writes text the person typed — so a host asks its person only then. A note with no
/// text, and a typed note in a document that claims nothing, read none.
#[test]
fn a_save_reads_the_typing_language_where_typed_text_meets_a_claim() {
    let document = conforming_part_1();
    let mut view = crate::view::ViewState::of(&document);
    assert!(!view.save_reads_typing_language(&document), "nothing typed");
    view.add_free_text(&document, PAGE, [20.0, 20.0, 120.0, 60.0], "", [0.0; 3])
        .expect("a box is something to write in");
    assert!(
        !view.save_reads_typing_language(&document),
        "an empty note states no text"
    );
    let mut typed = crate::view::ViewState::of(&document);
    typed
        .add_free_text(
            &document,
            PAGE,
            [20.0, 20.0, 120.0, 60.0],
            "Ein Hinweis",
            [0.0; 3],
        )
        .expect("a box is something to write in");
    assert!(typed.save_reads_typing_language(&document));

    let unclaimed = file_of(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] >>".to_owned(),
    ]);
    assert_eq!(
        Claim::of(&unclaimed),
        None,
        "a file without a packet claims no part"
    );
    let mut view = crate::view::ViewState::of(&unclaimed);
    view.add_free_text(
        &unclaimed,
        PAGE,
        [20.0, 20.0, 120.0, 60.0],
        "Ein Hinweis",
        [0.0; 3],
    )
    .expect("a box is something to write in");
    assert!(!view.save_reads_typing_language(&unclaimed));
}

/// ADR 4941: in a PDF/UA document whose catalog states no `/Lang`, a note a person types is text
/// whose language nothing determines (ISO 14289-1 section 7.2) unless their host says it — then
/// the element states it and the part's language check finds nothing; without it the save takes
/// the claim and names the language among its reasons. A tag of the wrong shape is refused.
#[test]
fn a_typed_note_without_a_catalog_language_takes_the_host_s_or_the_claim() {
    let document = part_1_stating("", "", "/P <</MCID 0>> BDC EMC", "", &[]);
    let save = |typing: Option<&str>| {
        let mut view = crate::view::ViewState::of(&document);
        view.set_typing_language(
            typing.and_then(|tag| crate::view::LanguageTag::stated(tag).expect("a language tag")),
        );
        view.add_free_text(
            &document,
            PAGE,
            [20.0, 20.0, 120.0, 60.0],
            "A note",
            [0.0; 3],
        )
        .expect("a box is something to write in");
        let written = view.save(&document).expect("it can be written");
        let because = match &written.accessibility {
            Settlement::Removed { because, .. } => because.clone(),
            _ => Vec::new(),
        };
        let saved = Document::open(written.bytes).expect("what was written opens");
        (because, saved)
    };
    let (because, saved) = save(None);
    assert!(
        because.contains(&Unshown::LanguageUndetermined),
        "{because:?}"
    );
    assert!(
        unmet_in_claim(&saved, &Claim::of(&document).expect("a claim")).contains(
            &Unmet::LanguageUndetermined {
                of: "an annotation's /Contents"
            }
        ),
        "the part's own check agrees"
    );
    let (because, saved) = save(Some("en-GB"));
    assert!(
        !because.contains(&Unshown::LanguageUndetermined),
        "{because:?}"
    );
    assert!(
        !unmet_in_claim(&saved, &Claim::of(&document).expect("a claim")).contains(
            &Unmet::LanguageUndetermined {
                of: "an annotation's /Contents"
            }
        ),
        "the element states it"
    );
    assert!(crate::view::LanguageTag::stated("en GB").is_err());
    assert_eq!(
        crate::view::LanguageTag::stated(""),
        Ok(None),
        "an empty tag is no tag"
    );
}

/// A part 1 file whose page holds one annotation the producer wrote, `annot` (object 10), filed
/// under an element of its own (object 11) of type `element` stating `element_extra`, under a
/// catalog stating `/Lang (en-GB)` and `catalog_extra`.
fn with_a_producers_annotation(
    annot: &str,
    element: &str,
    element_extra: &str,
    catalog_extra: &str,
) -> Document {
    with_a_producers_annotation_and(annot, element, element_extra, catalog_extra, &[])
}

/// [`with_a_producers_annotation`]'s file, with `more` as objects 12 onwards.
fn with_a_producers_annotation_and(
    annot: &str,
    element: &str,
    element_extra: &str,
    catalog_extra: &str,
    more: &[String],
) -> Document {
    let content = "/P <</MCID 0>> BDC EMC";
    let mut objects = vec![
        format!(
            "<< /Type /Catalog /Pages 2 0 R /Metadata 4 0 R /StructTreeRoot 5 0 R /MarkInfo << \
             /Marked true >> /ViewerPreferences << /DisplayDocTitle true >> /Lang (en-GB) \
             {catalog_extra}>>"
        ),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /StructParents 0 /Contents 8 0 R \
         /Tabs /S /Annots [10 0 R] >>"
            .to_owned(),
        format!(
            "<< /Type /Metadata /Subtype /XML /Length {} >>\nstream\n{PART_1}\nendstream",
            PART_1.len()
        ),
        "<< /Type /StructTreeRoot /K 6 0 R /ParentTree 7 0 R /ParentTreeNextKey 2 >>".to_owned(),
        "<< /Type /StructElem /S /Document /P 5 0 R /K [9 0 R 11 0 R] >>".to_owned(),
        "<< /Nums [0 [9 0 R] 1 11 0 R] >>".to_owned(),
        format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        ),
        "<< /Type /StructElem /S /P /P 6 0 R /Pg 3 0 R /K 0 >>".to_owned(),
        annot.to_owned(),
        format!(
            "<< /Type /StructElem /S /{element} /P 6 0 R /Pg 3 0 R /K << /Type /OBJR /Obj 10 0 R \
             /Pg 3 0 R >> {element_extra}>>"
        ),
    ];
    objects.extend_from_slice(more);
    file_of(&objects)
}

/// The `/Lang` object 11 states in `saved`, and the content of the normal appearance object 10
/// draws there.
fn element_language_and_appearance(saved: &Document) -> (Option<Vec<u8>>, Vec<u8>) {
    let element = saved.get(ObjectId::new(11, 0));
    let lang = element.as_dict().and_then(|element| {
        saved
            .get_key(element, "Lang")
            .as_string()
            .map(<[u8]>::to_vec)
    });
    let annot = saved.get(ObjectId::new(10, 0));
    let appearance = annot
        .as_dict()
        .map(|annot| saved.get_key(annot, "AP"))
        .and_then(|ap| ap.as_dict().map(|ap| saved.get_key(ap, "N")))
        .and_then(|normal| match normal {
            Object::Stream(stream) => Some(stream.data.to_vec()),
            _ => None,
        })
        .unwrap_or_default();
    (lang, appearance)
}

/// The marked-content sequence §14.9.2.1 states a language for text with, as the viewer's
/// save writes it around an appearance.
fn span_of(language: &str) -> Vec<u8> {
    format!("/Span <</Lang ({language})>> BDC").into_bytes()
}

/// Whether `haystack` holds `needle`.
fn holds(haystack: &[u8], needle: &[u8]) -> bool {
    haystack
        .windows(needle.len())
        .any(|window| window == needle)
}

/// ADR 4958: a value a person types into a field of a document claiming part 1, in a language
/// other than the one the widget's `Form` element inherits, states the change where the text is
/// drawn — a `Span` marked-content sequence with `/Lang` around the appearance (ISO 32000-2
/// §14.9.2.1, §14.9.2.3; ISO 14289-1 section 7.2: "\[c]hanges in natural language shall be
/// declared") — and the producer's element is left as it was. The same language in another case is
/// no change.
#[test]
fn a_typed_field_value_states_its_language_around_its_appearance() {
    let document = with_a_producers_annotation(
        "<< /Type /Annot /Subtype /Widget /FT /Tx /T (Name) /TU (Your name) /Rect [20 20 120 40] \
         /F 4 /P 3 0 R /StructParent 1 >>",
        "Form",
        "",
        "/AcroForm << /Fields [10 0 R] /DA (/Helv 12 Tf 0 g) /DR << /Font << /Helv << /Type /Font \
         /Subtype /Type1 /BaseFont /Helvetica >> >> >> >> ",
    );
    let saved_with = |typing: &str| {
        let mut view = crate::view::ViewState::of(&document);
        view.set_typing_language(crate::view::LanguageTag::stated(typing).expect("a tag"));
        assert_eq!(
            view.set_field(
                &document,
                "Name",
                &crate::view::Entered::Text("Grüß Gott".into())
            ),
            1
        );
        let written = view.save(&document).expect("it can be written");
        Document::open(written.bytes).expect("what was written opens")
    };
    let (lang, appearance) = element_language_and_appearance(&saved_with("de-AT"));
    assert!(
        holds(&appearance, &span_of("de-AT")),
        "the change is stated"
    );
    assert!(holds(&appearance, b"/Tx BMC"), "§12.7.4.3's sequence stays");
    assert_eq!(lang, None, "the producer's element is as it was");
    let (_, appearance) = element_language_and_appearance(&saved_with("EN-gb"));
    assert!(
        !holds(&appearance, b"/Span"),
        "the inherited language is no change"
    );
}

/// Objects 12 to 14: a `TrueType` font embedding Liberation Sans, object 12 its dictionary. Its
/// `/Widths` states the space alone, since the rule read here asks only that a program be embedded.
fn embedded_liberation_objects() -> Vec<String> {
    use std::fmt::Write as _;
    let program = include_bytes!("../../../../data/standard-fonts/LiberationSans-Regular.ttf");
    let mut hex = String::with_capacity(program.len().saturating_mul(2).saturating_add(1));
    for byte in program {
        let _ = write!(hex, "{byte:02X}");
    }
    hex.push('>');
    vec![
        "<< /Type /Font /Subtype /TrueType /BaseFont /LiberationSans /FirstChar 32 /LastChar 32 \
         /Widths [278] /FontDescriptor 13 0 R /Encoding /WinAnsiEncoding >>"
            .to_owned(),
        "<< /Type /FontDescriptor /FontName /LiberationSans /Flags 32 /ItalicAngle 0 /Ascent 905 \
         /Descent -212 /CapHeight 729 /StemV 80 /FontBBox [-544 -303 1302 980] /FontFile2 14 0 R \
         >>"
        .to_owned(),
        format!(
            "<< /Length {} /Length1 {} /Filter /ASCIIHexDecode >>\nstream\n{hex}\nendstream",
            hex.len(),
            program.len()
        ),
    ]
}

/// ADR 4989: a value a person types into a field of a document claiming part 1 is drawn, as ISO
/// 32000-2 §12.7.4.3 builds it, in the font the producer's `/DA` names from `/DR`; where that font
/// embeds no program and the shipped face can be given to it neither unmodified (ADRs 5118, 5149)
/// nor fitted (ADRs 5341, 5469) — here a Times whose `/Differences` name `A` at code 97 as well as
/// 65, whose `/ToUnicode` makes 97 mean `a`, and whose widths state the two at 400 and 500, so a
/// typed "Aa" shows one glyph at two widths, which one program cannot state; the shipped face
/// holds both codes' glyph, so no machine's face is asked and the answer is the same on every
/// machine (ADR 5493) — the appearance breaks part 1 section 7.21.4.1, and the save removes the
/// claim naming it. A
/// `/DR` that keeps an unembedded font beside the embedded one the `/DA` names removes nothing,
/// since only the font the text is shown in is used for rendering.
#[test]
fn a_typed_field_value_in_an_unembedded_da_font_removes_the_claim_naming_it() {
    let widget = "<< /Type /Annot /Subtype /Widget /FT /Tx /T (Name) /TU (Your name) \
                  /Rect [20 20 120 40] /F 4 /P 3 0 R /StructParent 1 >>";
    let saved = |da_font: &str, value: &str| {
        let document = with_a_producers_annotation_and(
            widget,
            "Form",
            "",
            &format!(
                "/AcroForm << /Fields [10 0 R] /DA (/{da_font} 12 Tf 0 g) /DR << /Font << /Tim << \
                 /Type /Font /Subtype /Type1 /BaseFont /Times-Roman /Encoding << /Type /Encoding \
                 /BaseEncoding /WinAnsiEncoding /Differences [97 /A] >> /ToUnicode 15 0 R \
                 /FirstChar 32 /LastChar 126 /Widths [{}] >> /Lib 12 0 R >> >> >> ",
                (32_u8..=126)
                    .map(|code| if code == b'A' { "400" } else { "500" })
                    .collect::<Vec<_>>()
                    .join(" ")
            ),
            &[embedded_liberation_objects(), vec![a_means_a()]].concat(),
        );
        let mut view = crate::view::ViewState::of(&document);
        view.set_typing_language(crate::view::LanguageTag::stated("en-GB").expect("a tag"));
        assert_eq!(
            view.set_field(&document, "Name", &crate::view::Entered::Text(value.into())),
            1
        );
        view.save(&document)
            .expect("it can be written")
            .accessibility
    };
    let font_named = |settlement: &Settlement| {
        matches!(settlement, Settlement::Removed { because, .. }
            if because.contains(&Unshown::FieldFontNotEmbedded))
    };
    let unembedded = saved("Tim", "Aa");
    assert!(font_named(&unembedded), "{unembedded:?}");
    let embedded = saved("Lib", "Jane");
    assert!(!font_named(&embedded), "{embedded:?}");
}

/// A `/ToUnicode` CMap (ISO 32000-2 §9.10.3) mapping code 97 to U+0061 and nothing else.
fn a_means_a() -> String {
    let cmap = "/CIDInit /ProcSet findresource begin 12 dict begin begincmap /CMapName /A def \
                /CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def \
                1 begincodespacerange <00> <FF> endcodespacerange 1 beginbfchar <61> <0061> \
                endbfchar endcmap CMapName currentdict /CMap defineresource pop end end";
    format!("<< /Length {} >>\nstream\n{cmap}\nendstream", cmap.len())
}

/// A2096, ADR 5118: a value typed into a field of a document claiming part 1, in a `/DA` font
/// that is one of ISO 32000-2 §9.6.2.2's fourteen stated by name alone, is drawn from the shipped
/// face, and the save embeds that face as the font's program in the appearance's own resources —
/// a new font object beside the producer's, which is left as it was — so part 1 section 7.21.4.1
/// holds and the claim is kept. The embedded font is read back by the viewer's own reader: no
/// substitute, the same program, and every typed code advanced as the producer's font laid it out.
#[test]
fn a_typed_value_in_a_standard_da_font_embeds_the_shipped_face_and_keeps_the_claim() {
    let (document, saved) = jane_typed_in("<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>");
    let font = embedded_beside_the_producers(&document, &saved);
    assert_eq!(
        saved
            .get_key(&font, "Subtype")
            .as_name()
            .map(pdf_syntax::Name::as_bytes),
        Some(&b"TrueType"[..]),
        "Table 124 opens /FontFile2 to a glyf face under a TrueType dictionary alone"
    );
}

/// A2096, ADR 5149: a simple font outside the fourteen, stated by name alone, is drawn from the
/// shipped face as one of the fourteen is — Arial from Liberation Sans — and is given the same
/// construction, under the file's own `/BaseFont`, so the claim is kept.
#[test]
fn a_typed_value_in_a_da_font_outside_the_fourteen_embeds_the_face_it_is_drawn_from() {
    let (document, saved) = jane_typed_in("<< /Type /Font /Subtype /Type1 /BaseFont /Arial >>");
    let font = embedded_beside_the_producers(&document, &saved);
    let descriptor = saved
        .get_key(&font, "FontDescriptor")
        .as_dict()
        .cloned()
        .expect("a descriptor");
    assert_eq!(
        saved
            .get_key(&descriptor, "FontName")
            .as_name()
            .map(pdf_syntax::Name::as_bytes),
        Some(&b"Arial"[..]),
        "Table 120: FontName is the dictionary's BaseFont"
    );
}

/// A2096, ADR 5149: a font the producer describes without a program, at widths that are the
/// shipped face's own advances, is given the face under the producer's own descriptor and
/// widths, so the claim is kept and nothing the producer stated about its layout moves.
#[test]
fn a_typed_value_in_a_described_da_font_at_the_faces_widths_keeps_the_claim() {
    let widths = the_shipped_sans_widths();
    let (document, saved) = jane_typed_in(&format!(
        "<< /Type /Font /Subtype /TrueType /BaseFont /Arial /Encoding /WinAnsiEncoding \
         /FirstChar 32 /LastChar 126 /Widths [{widths}] /FontDescriptor << /Type /FontDescriptor \
         /FontName /Arial /Flags 32 /FontBBox [-665 -325 2000 1006] /ItalicAngle 0 /Ascent 905 \
         /Descent -212 /CapHeight 716 /StemV 80 >> >>"
    ));
    let font = embedded_beside_the_producers(&document, &saved);
    assert_eq!(
        saved
            .get_key(&font, "Widths")
            .as_array()
            .map(<[Object]>::len),
        Some(95),
        "the producer's widths"
    );
    let descriptor = saved
        .get_key(&font, "FontDescriptor")
        .as_dict()
        .cloned()
        .expect("a descriptor");
    assert_eq!(
        saved.get_key(&descriptor, "CapHeight").as_integer(),
        Some(716),
        "the producer's descriptor"
    );
}

/// A2116, ADR 5341: a font the producer describes without a program, at widths that are not the
/// shipped face's — every code 500 wide, which the viewer draws Liberation Sans fitted to — is
/// given a copy of the face with that fitting written into it and the typed glyphs' advances
/// restated to the widths, so ISO 14289-1 section 7.21.5's consistency holds and the claim is
/// kept. The copy is not the face; `pdf-font`'s own test reads its renamed identity records.
#[test]
fn a_typed_value_in_a_da_font_at_widths_not_the_faces_embeds_a_fitted_copy_and_keeps_the_claim() {
    let (document, saved) = jane_typed_in(&format!(
        "<< /Type /Font /Subtype /TrueType /BaseFont /Arial /Encoding /WinAnsiEncoding \
         /FirstChar 32 /LastChar 126 /Widths [{}] /FontDescriptor << /Type /FontDescriptor \
         /FontName /Arial /Flags 32 /FontBBox [-665 -325 2000 1006] /ItalicAngle 0 /Ascent 905 \
         /Descent -212 /CapHeight 716 /StemV 80 >> >>",
        ["500"; 95].join(" ")
    ));
    let (font, program) = written_beside_the_producers(&document, &saved, b"Jane");
    let producers = document.get(ObjectId::new(12, 0));
    let producers = producers.as_dict().expect("the producer's font");
    let shipped =
        pdf_font::standard::shipped_face(&document, producers, "Helv").expect("the shipped face");
    assert_ne!(&program[..], shipped.program, "a copy, not the face");
    let embedded = pdf_font::LoadedFont::load(&saved, &font, "Helv").expect("the embedded font");
    for byte in *b"Jane" {
        let code = pdf_font::Code::single_byte(byte);
        let own = embedded
            .program_advance(code)
            .expect("the program advances the glyph");
        assert!(
            (own - 0.5).abs() <= 0.001 && embedded.advance(code).to_bits() == 0.5_f32.to_bits(),
            "code {byte}: the program's {own} against the stated 500"
        );
    }
}

/// ADR 5469: the faces Times, Courier and Symbol ship as bare Compact Font Format programs, and a
/// font naming one at widths that are not the face's — narrower, so the viewer draws the face
/// fitted (ADR 0358) — is given a copy with the fitting written into its charstrings and the typed
/// glyphs' advances restated to the widths, under the `Type1` dictionary as §9.9's `/FontFile3`
/// `/Type1C`. Each typed glyph is read back through the viewer's own reader: its program advance
/// is the stated width within ISO 14289-1 section 7.21.5's 1/1000 unit, and its outline is the one
/// the window drew, within the rounding the writer states (`fitted::draws_as_written`).
#[test]
fn a_typed_value_in_a_bare_cff_da_font_at_widths_not_the_faces_embeds_a_fitted_copy() {
    // Symbol takes its built-in encoding (§9.6.5.1), so its value is three Greek letters, which
    // that encoding reaches at `a`, `b` and `g`.
    for (base_font, encoding, value, width) in [
        (
            "Times-Roman",
            "/Encoding /WinAnsiEncoding ",
            "Jane",
            0.4_f32,
        ),
        ("Courier", "/Encoding /WinAnsiEncoding ", "Jane", 0.5),
        ("Symbol", "", "\u{3b1}\u{3b2}\u{3b3}", 0.4),
    ] {
        let (document, saved) = typed_in(
            &format!(
                "<< /Type /Font /Subtype /Type1 /BaseFont /{base_font} {encoding}/FirstChar 32 \
                 /LastChar 126 /Widths [{}] >>",
                vec![format!("{}", width * 1000.0); 95].join(" ")
            ),
            value,
        );
        let shown: &[u8] = if base_font == "Symbol" {
            b"abg"
        } else {
            b"Jane"
        };
        let (font, program) = written_beside_the_producers(&document, &saved, shown);
        let producers = document.get(ObjectId::new(12, 0));
        let producers = producers.as_dict().expect("the producer's font");
        let shipped = pdf_font::standard::shipped_face(&document, producers, "Helv")
            .expect("the shipped face");
        assert_eq!(shipped.format, pdf_font::substitute::Format::BareCff);
        assert_ne!(
            &program[..],
            shipped.program,
            "{base_font}: a copy, not the face"
        );
        let descriptor = saved
            .get_key(&font, "FontDescriptor")
            .as_dict()
            .cloned()
            .expect("a descriptor");
        let Object::Stream(file) = saved.get_key(&descriptor, "FontFile3") else {
            panic!("{base_font}: Table 124's /FontFile3");
        };
        assert_eq!(
            saved
                .get_key(&file.dict, "Subtype")
                .as_name()
                .map(pdf_syntax::Name::as_bytes),
            Some(&b"Type1C"[..])
        );
        let source = pdf_font::LoadedFont::load(&document, producers, "Helv").expect("the source");
        assert!(
            source.stretch() < 1.0,
            "{base_font}: the window draws the face fitted"
        );
        let embedded =
            pdf_font::LoadedFont::load(&saved, &font, "Helv").expect("the embedded font");
        let within = pdf_font::stretch::within_in_ems(&program).expect("the copy's em");
        for &byte in shown {
            let code = pdf_font::Code::single_byte(byte);
            let own = embedded
                .program_advance(code)
                .expect("the program advances the glyph");
            assert!(
                (own - width).abs() <= 0.001 && embedded.advance(code).to_bits() == width.to_bits(),
                "{base_font} code {byte}: the program's {own} against the stated {width}"
            );
            let (drawn, written) = (
                source.outline(code).expect("the window draws the glyph"),
                embedded.outline(code).expect("the copy draws the glyph"),
            );
            assert!(
                pdf_font::fitted::draws_as_written(&drawn, &written, within),
                "{base_font} code {byte}: the copy draws what the window drew"
            );
        }
    }
}

/// The advances, in thousandths of an em, the viewer lays codes 32 to 126 out at in the shipped
/// Liberation Sans face — Helvetica's published metrics, which the face matches.
fn the_shipped_sans_widths() -> String {
    let document = with_a_producers_annotation_and(
        "<< /Type /Annot /Subtype /Widget /Rect [0 0 1 1] /P 3 0 R >>",
        "Form",
        "",
        "",
        &["<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned()],
    );
    let font = document.get(ObjectId::new(12, 0));
    let font = pdf_font::LoadedFont::load(&document, font.as_dict().expect("a font"), "F")
        .expect("the standard font");
    (32_u8..=126)
        .map(|byte| {
            format!(
                "{}",
                font.advance(pdf_font::Code::single_byte(byte)) * 1000.0
            )
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// The document whose form's `/DA` names `font` (object 12) from `/DR`, and its save once "Jane"
/// is typed into its one text field, the claim asserted kept.
fn jane_typed_in(font: &str) -> (Document, Document) {
    typed_in(font, "Jane")
}

/// The document whose form's `/DA` names `font` (object 12) from `/DR`, and its save once `value`
/// is typed into its one text field, the claim asserted kept.
fn typed_in(font: &str, value: &str) -> (Document, Document) {
    let widget = "<< /Type /Annot /Subtype /Widget /FT /Tx /T (Name) /TU (Your name) \
                  /Rect [20 20 120 40] /F 4 /P 3 0 R /StructParent 1 >>";
    let document = with_a_producers_annotation_and(
        widget,
        "Form",
        "",
        "/AcroForm << /Fields [10 0 R] /DA (/Helv 12 Tf 0 g) /DR << /Font << /Helv 12 0 R >> >> \
         >> ",
        &[font.to_owned()],
    );
    let mut view = crate::view::ViewState::of(&document);
    view.set_typing_language(crate::view::LanguageTag::stated("en-GB").expect("a tag"));
    assert_eq!(
        view.set_field(&document, "Name", &crate::view::Entered::Text(value.into())),
        1
    );
    let written = view.save(&document).expect("it can be written");
    assert!(
        matches!(written.accessibility, Settlement::Kept(_)),
        "{:?}",
        written.accessibility
    );
    let saved = Document::open(written.bytes).expect("what was written opens");
    (document, saved)
}

/// The font the saved field appearance names under `/Helv`: a new object beside the producer's
/// (object 12, left as it was), embedding the shipped face unmodified, and drawing the typed codes
/// as the viewer drew the producer's.
fn embedded_beside_the_producers(document: &Document, saved: &Document) -> pdf_syntax::Dictionary {
    let (font, program) = written_beside_the_producers(document, saved, b"Jane");
    let producers = document.get(ObjectId::new(12, 0));
    let producers = producers.as_dict().expect("the producer's font");
    let shipped =
        pdf_font::standard::shipped_face(document, producers, "Helv").expect("the shipped face");
    assert_eq!(
        &program[..],
        shipped.program,
        "the face is embedded unmodified"
    );
    font
}

/// The font the saved field appearance names under `/Helv`, a new object beside the producer's
/// (object 12, left as it was) and embedded, with its program decoded; held to drawing the typed
/// codes as the viewer drew the producer's.
fn written_beside_the_producers(
    document: &Document,
    saved: &Document,
    shown: &[u8],
) -> (pdf_syntax::Dictionary, Vec<u8>) {
    let producers = saved.get(ObjectId::new(12, 0));
    let producers = producers.as_dict().expect("the producer's font");
    let original = document.get(ObjectId::new(12, 0));
    assert_eq!(
        Some(producers),
        original.as_dict(),
        "the producer's font object is as it was"
    );
    let annot = saved.get(ObjectId::new(10, 0));
    let Some(Object::Stream(normal)) = annot
        .as_dict()
        .and_then(|annot| saved.get_key(annot, "AP").as_dict().cloned())
        .map(|ap| saved.get_key(&ap, "N"))
    else {
        panic!("the save wrote a normal appearance");
    };
    let fonts = saved
        .get_key(&normal.dict, "Resources")
        .as_dict()
        .map(|resources| saved.get_key(resources, "Font"))
        .and_then(|fonts| fonts.as_dict().cloned())
        .expect("the appearance's fonts");
    let Some(Object::Reference(written_at)) = fonts.get("Helv") else {
        panic!("the appearance names a font object of its own");
    };
    assert_ne!(*written_at, ObjectId::new(12, 0));
    let font = saved.get(*written_at);
    let font = font.as_dict().expect("a font dictionary").clone();
    assert_eq!(
        pdf_font::shown::embedding(saved, &font),
        pdf_font::shown::Embedding::Embedded,
    );
    let descriptor = saved
        .get_key(&font, "FontDescriptor")
        .as_dict()
        .cloned()
        .expect("a descriptor");
    let file = ["FontFile2", "FontFile3"]
        .into_iter()
        .find_map(|key| match saved.get_key(&descriptor, key) {
            Object::Stream(file) => Some(file),
            _ => None,
        })
        .expect("the program");
    let program = saved
        .decoded_stream_data(&file)
        .expect("the program decodes");
    read_back_as_drawn(document, producers, saved, &font, shown);
    (font, program.to_vec())
}

/// Whether the font `saved` holds as `font` draws, with no substitute, the glyphs and advances the
/// viewer drew `producers` with for the codes ADR 5118's test types.
fn read_back_as_drawn(
    document: &Document,
    producers: &pdf_syntax::Dictionary,
    saved: &Document,
    font: &pdf_syntax::Dictionary,
    shown: &[u8],
) {
    let source = pdf_font::LoadedFont::load(document, producers, "Helv").expect("the source");
    let embedded = pdf_font::LoadedFont::load(saved, font, "Helv").expect("the embedded font");
    assert_eq!(
        embedded.substitute_program(),
        None,
        "drawn from its own program"
    );
    for &byte in shown {
        let code = pdf_font::Code::single_byte(byte);
        assert!(
            (source.advance(code) - embedded.advance(code)).abs() < 1.0e-6,
            "code {byte} advances as the producer's font laid it out"
        );
        assert_eq!(
            source.glyph_index(code),
            embedded.glyph_index(code),
            "code {byte} selects the glyph the viewer drew"
        );
    }
}

/// ADR 4958: a producer's text note a person retypes, filed under an element that holds it alone,
/// states the person's language on that element, whose every text §14.9.2.1 gives the entry's
/// language to is now theirs; an element stating a description of its own keeps its language.
#[test]
fn a_retyped_producers_note_states_its_language_on_an_element_it_holds_alone() {
    let note = "<< /Type /Annot /Subtype /Text /Rect [20 20 40 40] /Contents (A note) /P 3 0 R \
                /StructParent 1 >>";
    let retyped = |element_extra: &str| {
        let document = with_a_producers_annotation(note, "Annot", element_extra, "");
        let mut view = crate::view::ViewState::of(&document);
        view.set_typing_language(crate::view::LanguageTag::stated("de-AT").expect("a tag"));
        assert!(view.set_note_text(&document, ObjectId::new(10, 0), "Ein Hinweis"));
        let written = view.save(&document).expect("it can be written");
        let saved = Document::open(written.bytes).expect("what was written opens");
        element_language_and_appearance(&saved).0
    };
    assert_eq!(retyped("").as_deref(), Some(&b"de-AT"[..]));
    assert_eq!(retyped("/Alt (The producer's note) ").as_deref(), None);
}

/// ADR 4958: a producer's free text a person retypes states their language around the appearance
/// the save draws for it, as a field's value does.
#[test]
fn a_retyped_producers_free_text_states_its_language_around_its_appearance() {
    let document = with_a_producers_annotation(
        "<< /Type /Annot /Subtype /FreeText /Rect [20 20 120 60] /Contents (A note) \
         /DA (/Helv 12 Tf 0 g) /P 3 0 R /StructParent 1 >>",
        "Annot",
        "/Alt (A note) ",
        "/AcroForm << /Fields [] /DR << /Font << /Helv << /Type /Font /Subtype /Type1 /BaseFont \
         /Helvetica >> >> >> >> ",
    );
    let mut view = crate::view::ViewState::of(&document);
    view.set_typing_language(crate::view::LanguageTag::stated("de-AT").expect("a tag"));
    assert!(view.set_free_text(&document, ObjectId::new(10, 0), "Ein Hinweis"));
    let written = view.save(&document).expect("it can be written");
    let saved = Document::open(written.bytes).expect("what was written opens");
    let (lang, appearance) = element_language_and_appearance(&saved);
    assert!(
        holds(&appearance, &span_of("de-AT")),
        "the change is stated"
    );
    assert_eq!(
        lang, None,
        "an element with a description of its own keeps its language"
    );
}

/// A highlight a person adds is filed too, and states no `/Contents`: part 1 section 7.18.1's
/// description is the person's to write, so the claim goes and the loss names why.
#[test]
fn a_highlight_without_contents_is_filed_and_named() {
    let document = conforming_part_1();
    let mut view = crate::view::ViewState::of(&document);
    let highlight = view
        .add_markup(
            &document,
            PAGE,
            crate::view::Markup::Highlight,
            [1.0, 1.0, 0.0],
            &[[10.0, 110.0, 90.0, 110.0, 10.0, 100.0, 90.0, 100.0]],
        )
        .expect("one quadrilateral is something to mark up");
    let written = view.save(&document).expect("it can be written");
    let loss = written.accessibility.loss().expect("the claim went");
    assert!(loss.contains("no /Contents"), "{loss}");
    let saved = Document::open(written.bytes).expect("what was written opens");
    let annot = saved.get(highlight);
    assert!(
        annot
            .as_dict()
            .is_some_and(|annot| annot.get("StructParent").is_some()),
        "filed all the same"
    );
}

/// The heading census part 1 section 7.4.4 needs of documents being joined.
#[test]
fn the_heading_census_finds_a_mixture() {
    use super::Headings;
    let strong = Headings {
        generic: true,
        numbered: false,
    };
    let weak = Headings {
        generic: false,
        numbered: true,
    };
    let strong_with_numbers = Headings {
        generic: true,
        numbered: true,
    };
    assert!(Headings::mixed(&[strong, weak]));
    assert!(!Headings::mixed(&[strong, strong_with_numbers]));
    assert!(!Headings::mixed(&[weak, weak]));
    assert_eq!(Headings::of(&conforming_part_1()), Headings::default());
}

/// A page whose content is a table cell: Annex L's Table L.2 lists no `Annot` among a row's
/// children, so the note's element is filed beside the whole table, not in its row.
#[test]
fn a_note_on_a_table_is_filed_beside_the_table() {
    let content = "/TD <</MCID 0>> BDC EMC";
    let document = file_of(&[
        "<< /Type /Catalog /Pages 2 0 R /Metadata 4 0 R /StructTreeRoot 5 0 R /MarkInfo << \
         /Marked true >> /ViewerPreferences << /DisplayDocTitle true >> >>"
            .to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /StructParents 0 /Contents 8 0 R >>"
            .to_owned(),
        format!(
            "<< /Type /Metadata /Subtype /XML /Length {} >>\nstream\n{PART_1}\nendstream",
            PART_1.len()
        ),
        "<< /Type /StructTreeRoot /K 6 0 R /ParentTree 7 0 R /ParentTreeNextKey 1 >>".to_owned(),
        "<< /Type /StructElem /S /Document /P 5 0 R /K [10 0 R] >>".to_owned(),
        "<< /Nums [0 [9 0 R]] >>".to_owned(),
        format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        ),
        "<< /Type /StructElem /S /TD /P 11 0 R /Pg 3 0 R /K 0 >>".to_owned(),
        "<< /Type /StructElem /S /Table /P 6 0 R /K [11 0 R] >>".to_owned(),
        "<< /Type /StructElem /S /TR /P 10 0 R /K [9 0 R] >>".to_owned(),
    ]);
    let mut view = crate::view::ViewState::of(&document);
    let note = view
        .add_free_text(
            &document,
            PAGE,
            [20.0, 20.0, 120.0, 60.0],
            "A note",
            [0.0; 3],
        )
        .expect("a box is something to write in");
    let written = view.save(&document).expect("it can be written");
    // The filing is kept; the claim goes for the note's unembedded font (ADR 4689) and for its
    // text, whose language nothing determines where the catalog states no `/Lang` (ADR 4941).
    assert!(matches!(
        &written.accessibility,
        Settlement::Removed { because, .. } if because.len() == 2
            && because.contains(&Unshown::AppearanceFontNotEmbedded)
            && because.contains(&Unshown::LanguageUndetermined)
    ));
    let saved = Document::open(written.bytes).expect("what was written opens");
    let annot = saved.get(note);
    let key = saved
        .get_key(annot.as_dict().expect("a dictionary"), "StructParent")
        .as_integer()
        .expect("filed");
    let parent_tree = saved.get(ObjectId {
        number: 7,
        generation: 0,
    });
    let element = pdf_syntax::tree::lookup_unresolved(
        parent_tree.as_dict().expect("a number tree"),
        &pdf_syntax::tree::TreeKey::Number(key),
        &|object| saved.resolve(object),
    )
    .and_then(|element| element.as_reference())
    .expect("the parent tree names the element");
    let element = saved.get(element);
    assert_eq!(
        saved
            .get_key(element.as_dict().expect("an element"), "P")
            .as_dict()
            .and_then(|parent| parent.get("S").and_then(Object::as_name).cloned())
            .map(|name| name.as_bytes().to_vec()),
        Some(b"Document".to_vec())
    );
}

/// The part 1 claim of [`PART_1`].
fn part_1() -> Claim {
    Claim::in_packet(&Xmp::parse(PART_1.as_bytes()).expect("a packet")).expect("a claim")
}

/// What `check` finds of the language in a [`tagged`] file whose catalog holds `catalog_extra`
/// beside a displayed title.
fn language_unmet(packet: &str, claim: &Claim, catalog_extra: &str) -> Vec<Unmet> {
    let document = tagged(
        packet,
        &format!("/ViewerPreferences << /DisplayDocTitle true >> {catalog_extra}"),
    );
    check(&document, claim)
        .into_iter()
        .filter(|unmet| {
            matches!(
                unmet,
                Unmet::NoLanguage
                    | Unmet::LanguageIdentifier { .. }
                    | Unmet::LanguageUndetermined { .. }
            )
        })
        .collect()
}

/// ISO 14289-1 section 7.2 asks natural language to be declared as ISO 32000-1 section 14.9.2
/// describes, whose language identifier is the empty string or an RFC 3066 `Language-Tag`;
/// part 2 section 8.4.4 adds that a `/Lang` resolve to a specific language, which the empty one
/// does not, and asks the catalog for a non-empty one (ADR 4609; veraPDF's 7.2-29, 8.4.4-1 and
/// 8.4.4-2).
#[test]
fn a_lang_is_a_language_identifier_and_part_2_states_one_on_the_catalog() {
    let one = part_1();
    assert_eq!(language_unmet(PART_1, &one, "/Lang (en-GB) "), Vec::new());
    assert_eq!(
        language_unmet(PART_1, &one, "/Lang (Deutsch, Fran\\347ais) "),
        vec![
            Unmet::LanguageIdentifier {
                at: "the catalog",
                value: "Deutsch, Fran\u{e7}ais".to_owned(),
            },
            Unmet::LanguageUndetermined { of: "dc:title" },
        ]
    );
    let two = Claim {
        part: "2".to_owned(),
        revision: Some("2024".to_owned()),
        amendment: None,
        corrigenda: None,
    };
    assert_eq!(language_unmet(PART_1, &two, "/Lang (en-GB) "), Vec::new());
    assert_eq!(
        language_unmet(PART_1, &two, "/Lang () "),
        vec![
            Unmet::LanguageIdentifier {
                at: "the catalog",
                value: String::new(),
            },
            Unmet::NoLanguage,
            Unmet::LanguageUndetermined { of: "dc:title" },
        ]
    );
    assert_eq!(language_unmet(PART_1, &one, "/Lang () ").len(), 1);
    // RFC 3066, which part 1's base standard names, admits a primary subtag of one letter; BCP 47,
    // which part 2's names, does not.
    assert_eq!(language_unmet(PART_1, &one, "/Lang (p-pt) "), Vec::new());
    assert_eq!(
        language_unmet(PART_1, &two, "/Lang (p-pt) "),
        vec![
            Unmet::LanguageIdentifier {
                at: "the catalog",
                value: "p-pt".to_owned(),
            },
            Unmet::NoLanguage,
            Unmet::LanguageUndetermined { of: "dc:title" },
        ]
    );
}

/// Where the catalog states no default language, each text string declares its own (part 1
/// section 7.2, part 2 section 8.4.4): `dc:title` by an alternative in a named language beside
/// `x-default`, an outline item's title by §7.9.2.2.2's escape sequence (ADR 4609; veraPDF's 7.2-33
/// and 7.2-2).
#[test]
fn text_with_no_default_language_declares_its_own() {
    let one = part_1();
    assert_eq!(
        language_unmet(PART_1, &one, ""),
        vec![Unmet::LanguageUndetermined { of: "dc:title" }]
    );
    let named = PART_1.replace(
        "<rdf:li xml:lang=\"x-default\">A title</rdf:li>",
        "<rdf:li xml:lang=\"x-default\">A title</rdf:li><rdf:li xml:lang=\"en\">A title</rdf:li>",
    );
    assert_eq!(language_unmet(&named, &one, ""), Vec::new());
    assert_eq!(
        language_unmet(&named, &one, "/Outlines << /First << /Title (Plain) >> >> "),
        vec![Unmet::LanguageUndetermined {
            of: "an outline item's /Title",
        }]
    );
    // U+001B, `en`, U+001B, then the text, in UTF-16BE.
    let escaped = "/Outlines << /First << /Title <FEFF001B0065006E001B0050> >> >> ";
    assert_eq!(language_unmet(&named, &one, escaped), Vec::new());
    assert_eq!(
        language_unmet(
            &named,
            &one,
            "/Lang (en) /Outlines << /First << /Title (Plain) >> >> "
        ),
        Vec::new()
    );
}

/// ISO 14289-1 section 7.4.4: each node of the tag tree contains at most one child `H` (ADR 4609;
/// veraPDF's 7.4.4-1).
#[test]
fn a_node_holds_one_generic_heading_at_most() {
    let section = |kids: &str| {
        file_of(&[
            "<< /Type /Catalog /Pages 2 0 R /Metadata 4 0 R /StructTreeRoot 5 0 R /MarkInfo << \
             /Marked true >> /ViewerPreferences << /DisplayDocTitle true >> /Lang (en-GB) >>"
                .to_owned(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] >>".to_owned(),
            format!(
                "<< /Type /Metadata /Subtype /XML /Length {} >>\nstream\n{PART_1}\nendstream",
                PART_1.len()
            ),
            "<< /Type /StructTreeRoot /K 6 0 R >>".to_owned(),
            format!("<< /Type /StructElem /S /Sect /P 5 0 R /K [{kids}] >>"),
            "<< /Type /StructElem /S /H /P 6 0 R >>".to_owned(),
            "<< /Type /StructElem /S /H /P 6 0 R >>".to_owned(),
            "<< /Type /StructElem /S /Sect /P 6 0 R /K [10 0 R] >>".to_owned(),
            "<< /Type /StructElem /S /H /P 9 0 R >>".to_owned(),
        ])
    };
    let claim = part_1();
    assert_eq!(check(&section("7 0 R 9 0 R"), &claim), Vec::new());
    assert_eq!(
        check(&section("7 0 R 8 0 R 9 0 R"), &claim),
        vec![Unmet::GenericHeadings]
    );
}

/// ISO 14289-1 section 7.11 names a file attachment annotation's file beside `/EmbeddedFiles`, and
/// asks the specification of each for `/F` and `/UF` (ADR 4609; veraPDF's 7.11-1).
#[test]
fn a_file_attachment_s_specification_states_f_and_uf() {
    let attached = |specification: &str| {
        let content = "/P <</MCID 0>> BDC EMC";
        file_of(&[
            "<< /Type /Catalog /Pages 2 0 R /Metadata 4 0 R /StructTreeRoot 5 0 R /MarkInfo << \
             /Marked true >> /ViewerPreferences << /DisplayDocTitle true >> /Lang (en-GB) >>"
                .to_owned(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /StructParents 0 /Contents 8 0 R \
             /Tabs /S /Annots [10 0 R] >>"
                .to_owned(),
            format!(
                "<< /Type /Metadata /Subtype /XML /Length {} >>\nstream\n{PART_1}\nendstream",
                PART_1.len()
            ),
            "<< /Type /StructTreeRoot /K 6 0 R /ParentTree 7 0 R /ParentTreeNextKey 2 >>"
                .to_owned(),
            "<< /Type /StructElem /S /Document /P 5 0 R /K [9 0 R 11 0 R] >>".to_owned(),
            "<< /Nums [0 [9 0 R] 1 11 0 R] >>".to_owned(),
            format!(
                "<< /Length {} >>\nstream\n{content}\nendstream",
                content.len()
            ),
            "<< /Type /StructElem /S /P /P 6 0 R /Pg 3 0 R /K 0 >>".to_owned(),
            format!(
                "<< /Type /Annot /Subtype /FileAttachment /Rect [10 10 30 30] /Contents (Data) \
                 /StructParent 1 /FS {specification} >>"
            ),
            "<< /Type /StructElem /S /Annot /P 6 0 R /Pg 3 0 R /K << /Type /OBJR /Obj 10 0 R >> >>"
                .to_owned(),
            "<< /Length 4 >>\nstream\ndata\nendstream".to_owned(),
        ])
    };
    let claim = part_1();
    assert_eq!(
        check(
            &attached("<< /Type /Filespec /F (d.txt) /UF (d.txt) /EF << /F 12 0 R >> >>"),
            &claim
        ),
        Vec::new()
    );
    assert_eq!(
        check(
            &attached("<< /Type /Filespec /F (d.txt) /EF << /F 12 0 R >> >>"),
            &claim
        ),
        vec![Unmet::FileSpecification {
            name: "the file attachment annotation on page 1".to_owned(),
            entry: "UF",
        }]
    );
}

/// A part 1 file whose structure tree root holds element 0 of `elements`, each element a type and
/// the indices of its element children; `role_map` is the root's `/RoleMap` entries.
fn structured(elements: &[(&str, &[usize])], role_map: &str) -> Document {
    let elements: Vec<(&str, &str, &[usize])> = elements
        .iter()
        .map(|(kind, children)| (*kind, "", *children))
        .collect();
    structured_with(&elements, role_map)
}

/// [`structured`], each element with extra entries of its own, such as an attribute object.
fn structured_with(elements: &[(&str, &str, &[usize])], role_map: &str) -> Document {
    let mut parents = vec![None; elements.len()];
    for (index, (_, _, children)) in elements.iter().enumerate() {
        for child in *children {
            parents[*child] = Some(index);
        }
    }
    let object = |index: usize| index.saturating_add(6);
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R /Metadata 4 0 R /StructTreeRoot 5 0 R /MarkInfo << \
         /Marked true >> /ViewerPreferences << /DisplayDocTitle true >> /Lang (en-GB) >>"
            .to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] >>".to_owned(),
        format!(
            "<< /Type /Metadata /Subtype /XML /Length {} >>\nstream\n{PART_1}\nendstream",
            PART_1.len()
        ),
        format!("<< /Type /StructTreeRoot /K 6 0 R /RoleMap << {role_map} >> >>"),
    ];
    for (index, (kind, extra, children)) in elements.iter().enumerate() {
        let parent = parents[index].map_or(5, object);
        let kids: Vec<String> = children
            .iter()
            .map(|child| format!("{} 0 R", object(*child)))
            .collect();
        objects.push(format!(
            "<< /Type /StructElem /S /{kind} /P {parent} 0 R /K [{}] {extra} >>",
            kids.join(" ")
        ));
    }
    file_of(&objects)
}

/// The nesting check's breaches of `elements`.
fn nesting_of(elements: &[(&str, &[usize])]) -> Vec<Unmet> {
    check(&structured(elements, ""), &part_1())
}

/// One breach, as the check states it.
fn nested(element: &'static str, breach: &'static str) -> Vec<Unmet> {
    vec![Unmet::Nesting { element, breach }]
}

/// The nesting check's breaches of [`grouped_file`].
fn grouped_nesting(kind: &str, roots: usize, content: bool) -> Vec<Unmet> {
    check(&grouped_file(kind, roots, content), &part_1())
        .into_iter()
        .filter(|unmet| matches!(unmet, Unmet::Nesting { .. }))
        .collect()
}

/// A part 1 file whose root holds `roots` elements of type `kind`, each holding a `P` and, where
/// `content` is true, a marked-content sequence of its own.
fn grouped_file(kind: &str, roots: usize, content: bool) -> Document {
    let roots = roots.max(1);
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R /Metadata 4 0 R /StructTreeRoot 5 0 R /MarkInfo << \
         /Marked true >> /ViewerPreferences << /DisplayDocTitle true >> /Lang (en-GB) >>"
            .to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] >>".to_owned(),
        format!(
            "<< /Type /Metadata /Subtype /XML /Length {} >>\nstream\n{PART_1}\nendstream",
            PART_1.len()
        ),
    ];
    let first = 6_usize;
    let kids: Vec<String> = (0..roots)
        .map(|root| format!("{} 0 R", first.saturating_add(root.saturating_mul(2))))
        .collect();
    objects.push(format!(
        "<< /Type /StructTreeRoot /K [{}] >>",
        kids.join(" ")
    ));
    for root in 0..roots {
        let at = first.saturating_add(root.saturating_mul(2));
        let mcid = if content {
            format!(" {}", root.saturating_mul(2))
        } else {
            String::new()
        };
        objects.push(format!(
            "<< /Type /StructElem /S /{kind} /P 5 0 R /Pg 3 0 R /K [{} 0 R{mcid}] >>",
            at.saturating_add(1)
        ));
        objects.push(format!(
            "<< /Type /StructElem /S /P /P {at} 0 R /Pg 3 0 R /K {} >>",
            root.saturating_mul(2).saturating_add(1)
        ));
    }
    file_of(&objects)
}

/// ADR 7853: a claim cut carries every finding, and the sentence a person reads names them, with a
/// count where one repeats. No finding of this reading carries a tolerance since ADR 8781 took the
/// `Caption` and `BlockQuote` arms out of the breaches, so the shortfall states none; a file the
/// reading finds nothing in has no shortfall.
#[test]
fn a_claim_cut_names_its_findings_and_states_no_tolerance() {
    let two = grouped_file("Div", 2, true);
    let shortfall = super::Shortfall::of(&two, &part_1()).expect("two roots and a Div");
    assert_eq!(shortfall.unmet().len(), 2, "{shortfall:?}");
    assert_eq!(shortfall.tolerated(), None);

    let divided = grouped_file("Div", 1, true);
    let shortfall = super::Shortfall::of(&divided, &part_1()).expect("the Div holds content");
    assert_eq!(shortfall.tolerated(), None);
    assert!(!shortfall.to_string().contains("tolerated elsewhere"));
    assert_eq!(
        super::Shortfall::of(&grouped_file("Div", 1, false), &part_1()),
        None
    );

    let repeated = super::Shortfall {
        unmet: vec![Unmet::GenericHeadings, Unmet::GenericHeadings],
    };
    assert_eq!(
        repeated.to_string(),
        format!("{} (2 times)", Unmet::GenericHeadings)
    );
}

/// ADR 8781, from the Reuse working group's conclusion on `pdf-association/pdf-issues` #873: a
/// part 1 `Caption` holding a content item is not reported at all, and a `BlockQuote` holding one is
/// a warning that is no breach. Every other grouping type's same finding is still a breach, and no
/// finding of this reading carries a tolerance.
#[test]
fn a_caption_is_not_reported_and_a_blockquote_is_a_warning() {
    use super::nesting::HOLDS_CONTENT;
    let caption = grouped_file("Caption", 1, true);
    assert_eq!(grouped_nesting("Caption", 1, true), Vec::new());
    assert_eq!(warnings(&caption, &part_1()), Vec::new());
    assert_eq!(check(&caption, &part_1()), Vec::new());

    let quote = grouped_file("BlockQuote", 1, true);
    assert_eq!(grouped_nesting("BlockQuote", 1, true), Vec::new());
    assert_eq!(check(&quote, &part_1()), Vec::new());
    assert_eq!(
        warnings(&quote, &part_1()),
        nested("BlockQuote", HOLDS_CONTENT)
    );
    assert_eq!(
        warnings(&grouped_file("BlockQuote", 1, false), &part_1()),
        Vec::new(),
        "a BlockQuote holding elements alone"
    );
    assert_eq!(super::Shortfall::of(&quote, &part_1()), None);

    for kind in [
        "Document",
        "Part",
        "Art",
        "Sect",
        "Div",
        "TOC",
        "TOCI",
        "Index",
        "NonStruct",
        "Private",
    ] {
        let found = nested(kind, HOLDS_CONTENT).remove(0);
        assert!(grouped_nesting(kind, 1, true).contains(&found), "{kind}");
        assert_eq!(found.tolerated(), None, "{kind}");
        assert_eq!(
            warnings(&grouped_file(kind, 1, true), &part_1()),
            Vec::new()
        );
    }
}

/// ADR 4886: ISO 32000-1:2008, 14.8.4.2 — "Grouping elements shall be used solely to group other
/// structure elements; they are not directly associated with content items", and the structure
/// tree root "shall have only one child in its K (kids) array". A paragraph's own content, or
/// a grouping element holding only elements, meets both; an empty tree is not read.
#[test]
fn a_grouping_element_holds_elements_alone_and_the_root_holds_one() {
    use super::nesting::{HOLDS_CONTENT, NOT_ONE_TOP_LEVEL};
    for kind in [
        "Document",
        "Part",
        "Art",
        "Sect",
        "Div",
        "TOC",
        "TOCI",
        "Index",
        "NonStruct",
        "Private",
    ] {
        let expected: Vec<Unmet> = nested(kind, HOLDS_CONTENT);
        let found = grouped_nesting(kind, 1, true);
        assert!(found.iter().all(|unmet| !matches!(unmet, Unmet::Nesting { breach, .. } if *breach == NOT_ONE_TOP_LEVEL)), "{kind}");
        assert!(
            expected.iter().all(|unmet| found.contains(unmet)),
            "{kind}: {found:?}"
        );
        assert!(
            !grouped_nesting(kind, 1, false).contains(&expected[0]),
            "{kind} holding elements alone"
        );
    }
    assert_eq!(grouped_nesting("P", 1, true), Vec::new());
    assert_eq!(grouped_nesting("Document", 1, false), Vec::new());
    assert_eq!(
        grouped_nesting("Document", 2, false),
        nested("StructTreeRoot", NOT_ONE_TOP_LEVEL)
    );
}

/// ADR 4888: an annotation filed on a page whose content belongs to the root's own child is filed
/// as that child's last child, not beside it, so the root keeps "only one child in its K (kids)
/// array" (ISO 32000-1:2008, 14.8.4.2) — ISO 14289-2 section 8.9.3.2 admits "a child or sibling".
#[test]
fn an_annotation_beside_a_top_level_element_is_filed_inside_it() {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R /StructTreeRoot 5 0 R /MarkInfo << /Marked true >> >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /StructParents 0 /Annots [8 0 R] >>",
        "<< /Length 0 >>\nstream\n\nendstream",
        "<< /Type /StructTreeRoot /K [6 0 R] /ParentTree 7 0 R /ParentTreeNextKey 1 >>",
        "<< /Type /StructElem /S /P /P 5 0 R /Pg 3 0 R /K 0 >>",
        "<< /Nums [0 [6 0 R]] >>",
        "<< /Type /Annot /Subtype /Text /Rect [0 0 10 10] /Contents (note) >>",
    ]
    .map(str::to_owned);
    let document = file_of(&objects);
    let mut replacements = BTreeMap::new();
    let mut next = 9;
    super::filing::file_annotation(
        &document,
        &mut replacements,
        &mut next,
        ObjectId {
            number: 3,
            generation: 0,
        },
        ObjectId {
            number: 8,
            generation: 0,
        },
        None,
    )
    .expect("it files");
    let root = replacements
        .get(&ObjectId {
            number: 5,
            generation: 0,
        })
        .and_then(Object::as_dict)
        .expect("the root is rewritten");
    assert_eq!(
        root.get("K")
            .and_then(Object::as_array)
            .map(<[Object]>::len),
        Some(1)
    );
    let paragraph = replacements
        .get(&ObjectId {
            number: 6,
            generation: 0,
        })
        .and_then(Object::as_dict)
        .expect("the paragraph takes the element");
    assert_eq!(
        paragraph
            .get("K")
            .and_then(Object::as_array)
            .map(<[Object]>::to_vec),
        Some(vec![
            Object::Integer(0),
            Object::Reference(ObjectId {
                number: 9,
                generation: 0
            })
        ])
    );
}

/// ADR 4888: on a page with no tagged content, an annotation is filed under the root's only
/// element whether the root's `/K` names it alone or in an array of one.
#[test]
fn an_annotation_on_an_untagged_page_is_filed_under_the_root_s_only_element() {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R /StructTreeRoot 5 0 R /MarkInfo << /Marked true >> >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [8 0 R] >>",
        "<< /Length 0 >>\nstream\n\nendstream",
        "<< /Type /StructTreeRoot /K [6 0 R] /ParentTree 7 0 R /ParentTreeNextKey 1 >>",
        "<< /Type /StructElem /S /Document /P 5 0 R /K [] >>",
        "<< /Nums [] >>",
        "<< /Type /Annot /Subtype /Text /Rect [0 0 10 10] /Contents (note) >>",
    ]
    .map(str::to_owned);
    let document = file_of(&objects);
    let mut replacements = BTreeMap::new();
    let mut next = 9;
    super::filing::file_annotation(
        &document,
        &mut replacements,
        &mut next,
        ObjectId {
            number: 3,
            generation: 0,
        },
        ObjectId {
            number: 8,
            generation: 0,
        },
        None,
    )
    .expect("it files");
    let document_element = replacements
        .get(&ObjectId {
            number: 6,
            generation: 0,
        })
        .and_then(Object::as_dict)
        .expect("the Document takes the element");
    assert_eq!(
        document_element
            .get("K")
            .and_then(Object::as_array)
            .map(<[Object]>::to_vec),
        Some(vec![Object::Reference(ObjectId {
            number: 9,
            generation: 0
        })])
    );
}

/// ISO 32000-1:2008, 14.8.4: a table of each of Table 337's two forms with a caption, a list with
/// a caption and a nested list, and a table of contents with a nested one meet every description
/// of Tables 333, 336 and 337 the module reads (ADR 4642), a role-mapped type read as its role.
#[test]
fn tables_lists_and_contents_built_as_described_meet_the_part() {
    let elements: &[(&str, &[usize])] = &[
        ("Document", &[1, 11, 14, 22]),
        ("Table", &[2, 3, 6, 9]),
        ("Caption", &[]),
        ("THead", &[4]),
        ("TR", &[5]),
        ("TH", &[]),
        ("TBody", &[7]),
        ("Row", &[8]),
        ("TD", &[]),
        ("TFoot", &[10]),
        ("TR", &[]),
        ("Table", &[12]),
        ("TR", &[13]),
        ("TD", &[]),
        ("L", &[15, 16]),
        ("Caption", &[]),
        ("LI", &[17, 18]),
        ("Lbl", &[]),
        ("LBody", &[19]),
        ("L", &[20]),
        ("LI", &[21]),
        ("LBody", &[]),
        ("TOC", &[23, 26]),
        ("TOCI", &[24, 25]),
        ("Reference", &[]),
        ("NonStruct", &[]),
        ("TOC", &[27]),
        ("TOCI", &[28]),
        ("P", &[]),
    ];
    // Its `TH` states no `Scope` and its `TD` no `Headers`: that is section 7.5's sentence, which
    // `a_header_states_its_scope_where_headers_do_not_determine_the_table` reads.
    assert_eq!(
        check(&structured(elements, "/Row /TR"), &part_1()),
        vec![Unmet::HeaderScope]
    );
}

/// Table 336 says what an `L` holds with a "should", so an `L` holding a `P` beside its items is
/// not a breach the check reports (ADR 4642; veraPDF's 7.2-19 and 7.2-40 read it as one).
#[test]
fn what_a_list_holds_is_a_recommendation() {
    assert_eq!(
        nesting_of(&[("L", &[1, 2]), ("P", &[]), ("LI", &[3]), ("LBody", &[])]),
        Vec::new()
    );
}

/// Table 337's `Table`, each departure from its two forms and its one caption (ADR 4642;
/// veraPDF's 7.2-3, 7.2-11 to 7.2-14, 7.2-16 and 7.2-39).
#[test]
fn a_table_holds_rows_or_row_groups_and_one_caption_at_an_end() {
    let table = |children: &[&'static str]| {
        let mut elements: Vec<(&str, &[usize])> = Vec::new();
        let indices: Vec<usize> = (1..=children.len()).collect();
        elements.push(("Table", &indices));
        for child in children {
            elements.push((*child, &[]));
        }
        nesting_of(&elements)
    };
    assert_eq!(table(&["TR", "Caption"]), Vec::new());
    assert_eq!(
        table(&["TR", "P"]),
        nested(
            "Table",
            "holds a child that is not a TR, a THead, a TBody, a TFoot or a Caption"
        )
    );
    assert_eq!(
        table(&["Caption", "TR", "Caption"]),
        nested("Table", "holds more than one Caption")
    );
    assert_eq!(
        table(&["TR", "Caption", "TR"]),
        nested(
            "Table",
            "holds a Caption that is neither its first nor its last child"
        )
    );
    assert_eq!(
        table(&["TR", "TBody"]),
        nested("Table", "holds both rows and row groups")
    );
    assert_eq!(
        table(&["THead", "THead", "TBody"]),
        nested("Table", "holds more than one THead")
    );
    assert_eq!(
        table(&["TBody", "TFoot", "TFoot"]),
        nested("Table", "holds more than one TFoot")
    );
    assert_eq!(
        table(&["THead", "TFoot"]),
        nested("Table", "holds no TR and no TBody")
    );
    assert_eq!(table(&[]), nested("Table", "holds no TR and no TBody"));
    assert_eq!(
        table(&["TBody", "THead"]),
        nested("Table", "holds a THead after a TBody")
    );
    assert_eq!(table(&["TFoot", "THead", "TBody"]), Vec::new());
}

/// Table 337's rows, row groups and cells, each where it stands and what it holds (ADR 4642;
/// veraPDF's 7.2-4 to 7.2-10 and 7.2-36 to 7.2-38).
#[test]
fn rows_groups_and_cells_stand_in_a_table() {
    let in_div = |kind: &'static str| nesting_of(&[("Div", &[1]), (kind, &[])]);
    assert_eq!(
        in_div("TR"),
        nested("TR", "is not inside a Table, THead, TBody or TFoot")
    );
    assert_eq!(
        in_div("THead"),
        nested("THead", "is not a child of a Table")
    );
    assert_eq!(
        in_div("TBody"),
        nested("TBody", "is not a child of a Table")
    );
    assert_eq!(
        in_div("TFoot"),
        nested("TFoot", "is not a child of a Table")
    );
    assert_eq!(in_div("TH"), nested("TH", "is not a child of a TR"));
    assert_eq!(in_div("TD"), nested("TD", "is not a child of a TR"));
    assert_eq!(
        nesting_of(&[("Table", &[1]), ("TR", &[2]), ("P", &[])]),
        nested("TR", "holds a child that is not a TH or a TD")
    );
    for group in ["THead", "TBody", "TFoot"] {
        let found = nesting_of(&[("Table", &[1]), (group, &[2]), ("TD", &[])]);
        assert!(found.contains(&Unmet::Nesting {
            element: group,
            breach: "holds a child that is not a TR",
        }));
        assert!(found.contains(&Unmet::Nesting {
            element: "TD",
            breach: "is not a child of a TR",
        }));
    }
}

/// Table 336's items and bodies, and Table 333's contents and their items (ADR 4642; veraPDF's
/// 7.2-17, 7.2-18, 7.2-20, 7.2-26 to 7.2-28, and Table 333's `TOCI` children, which veraPDF does
/// not read).
#[test]
fn list_items_and_contents_items_stand_in_their_list() {
    assert_eq!(
        nesting_of(&[("Div", &[1]), ("LI", &[])]),
        nested("LI", "is not a child of an L")
    );
    assert_eq!(
        nesting_of(&[("Div", &[1]), ("LBody", &[])]),
        nested("LBody", "is not a child of an LI")
    );
    assert_eq!(
        nesting_of(&[("L", &[1]), ("LI", &[2]), ("P", &[])]),
        nested("LI", "holds a child that is not an Lbl or an LBody")
    );
    assert_eq!(
        nesting_of(&[("Div", &[1]), ("TOCI", &[])]),
        nested("TOCI", "is not a child of a TOC")
    );
    assert_eq!(
        nesting_of(&[("TOC", &[1, 2]), ("Caption", &[]), ("TOCI", &[])]),
        nested("TOC", "holds a child that is not a TOC or a TOCI")
    );
    assert_eq!(
        nesting_of(&[("TOC", &[1]), ("TOCI", &[2]), ("Link", &[])]),
        nested(
            "TOCI",
            "holds a child that is not an Lbl, a Reference, a NonStruct, a P or a TOC"
        )
    );
}

/// The part 2 claim, for checks that read part 2's own clauses of a file built as part 1's.
fn part_2() -> Claim {
    Claim::in_packet(&Xmp::parse(PART_2.as_bytes()).expect("a packet")).expect("a claim")
}

/// The table breaches `check` finds of `elements` under `claim`.
fn table_breaches(elements: &[(&str, &str, &[usize])], claim: &Claim) -> Vec<TableBreach> {
    check(&structured_with(elements, ""), claim)
        .into_iter()
        .filter_map(|unmet| match unmet {
            Unmet::Table { breach } => Some(breach),
            _ => None,
        })
        .collect()
}

const ROWS_2: &str = "/A << /O /Table /RowSpan 2 >>";
const COLUMNS_2: &str = "/A << /O /Table /ColSpan 2 >>";

/// The header breaches `check` finds of `elements` under `claim`.
fn header_breaches(elements: &[(&str, &str, &[usize])], claim: &Claim) -> Vec<HeaderBreach> {
    check(&structured_with(elements, ""), claim)
        .into_iter()
        .filter_map(|unmet| match unmet {
            Unmet::TableHeaders { breach } => Some(breach),
            _ => None,
        })
        .collect()
}

/// A table of two rows: a corner `TH` and two column `TH`s, then a row `TH` and two `TD`s, each
/// cell with the extra entries `cells` gives it in that order.
fn headed_table(cells: [&'static str; 6]) -> Vec<(&'static str, &'static str, &'static [usize])> {
    vec![
        ("Document", "", &[1]),
        ("Table", "", &[2, 6]),
        ("TR", "", &[3, 4, 5]),
        ("TH", cells[0], &[]),
        ("TH", cells[1], &[]),
        ("TH", cells[2], &[]),
        ("TR", "", &[7, 8, 9]),
        ("TH", cells[3], &[]),
        ("TD", cells[4], &[]),
        ("TD", cells[5], &[]),
    ]
}

/// ISO 14289-2 section 8.2.5.26 asks a table's header cells be determined "as specified in ISO
/// 32000-2:2020, 14.8.5.7", whose Table 384 makes `Scope` "one of the following: Row, Column, or
/// Both". A table whose cells state nothing is determined by §14.8.5.7's assumptions, and one
/// whose `TH` states a value outside the three is not (ADR 4822). Part 1 reads its own section 7.5.
#[test]
fn a_header_scope_outside_table_384_s_three_is_unmet_in_part_2() {
    assert_eq!(header_breaches(&headed_table([""; 6]), &part_2()), []);
    let scoped = headed_table([
        "",
        "/A << /O /Table /Scope /Column >>",
        "",
        "/A << /O /Table /Scope /Row >>",
        "",
        "",
    ]);
    assert_eq!(header_breaches(&scoped, &part_2()), []);
    let sideways = headed_table(["", "/A << /O /Table /Scope /Sideways >>", "", "", "", ""]);
    assert_eq!(
        header_breaches(&sideways, &part_2()),
        [HeaderBreach::ScopeUndefined]
    );
    assert_eq!(header_breaches(&sideways, &part_1()), []);
}

/// Table 384's `Headers`: each string "shall be the element identifier … for a TH structure
/// element". A data cell naming the column and row headers by their `ID`s meets section 8.2.5.26;
/// one naming an identifier no `TH` states names no header (ADR 4822).
#[test]
fn a_headers_entry_naming_no_header_cell_is_unmet_in_part_2() {
    let named = |last: &'static str| {
        headed_table([
            "/ID (corner)",
            "/ID (q1)",
            "/ID (q2)",
            "/ID (north)",
            "/A << /O /Table /Headers [(north) (q1)] >>",
            last,
        ])
    };
    assert_eq!(
        header_breaches(
            &named("/A << /O /Table /Headers [(north) (q2)] >>"),
            &part_2()
        ),
        []
    );
    assert_eq!(
        header_breaches(
            &named("/A << /O /Table /Headers [(north) (q3)] >>"),
            &part_2()
        ),
        [HeaderBreach::NamesNoHeader]
    );
}

/// Section 8.2.5.26: "the Headers attribute shall be present for all cells to which a header
/// applies", which its NOTE 4 reads as "if the Headers attribute is used anywhere in the table, it
/// is required for all cells in the table that have headers". A `TD` the search gives a header and
/// that states no `Headers` beside one that does is unmet; the table whose data cells all state it
/// meets it (ADR 4822).
#[test]
fn a_table_that_uses_headers_states_them_for_every_headed_data_cell() {
    let ids = ["/ID (corner)", "/ID (q1)", "/ID (q2)", "/ID (north)"];
    let first = "/A << /O /Table /Headers [(north) (q1)] >>";
    let incomplete = headed_table([ids[0], ids[1], ids[2], ids[3], first, ""]);
    assert_eq!(
        header_breaches(&incomplete, &part_2()),
        [HeaderBreach::HeadersIncomplete]
    );
    let complete = headed_table([
        ids[0],
        ids[1],
        ids[2],
        ids[3],
        first,
        "/A << /O /Table /Headers [(north) (q2)] >>",
    ]);
    assert_eq!(header_breaches(&complete, &part_2()), []);
}

/// The same table with every cell stating `Headers` but the last is not passed where the search stopped
/// before that cell: the claim is said to be unsettled (ADR 10045). With few rows the same omission is
/// found. A first row of a header and 4094 cells as long as the table makes each search a long one.
#[test]
fn a_table_too_large_for_the_search_is_not_passed_in_part_2() {
    let breaches = |rows: usize| {
        let headers = "/A << /O /Table /Headers [(name)] >>";
        let long = format!("/A << /O /Table /Headers [(name)] /RowSpan {rows} >>");
        let first = format!("/ID (name) /A << /O /Table /Scope /Row /RowSpan {rows} >>");
        let row = |at: usize| 2 + at;
        let cell = |at: usize| 2 + rows + at;
        let table: Vec<usize> = (0..rows).map(row).collect();
        let top: Vec<usize> = (0..4095).map(cell).collect();
        let below: Vec<[usize; 1]> = (1..rows).map(|at| [cell(4094 + at)]).collect();
        let mut elements: Vec<(&str, &str, &[usize])> = vec![
            ("Document", "", &[1]),
            ("Table", "", &table),
            ("TR", "", &top),
        ];
        elements.extend(below.iter().map(|cell| ("TR", "", cell.as_slice())));
        elements.push(("TH", &first, &[]));
        elements.extend((1..4095).map(|_| ("TD", long.as_str(), [].as_slice())));
        elements.extend((1..rows).map(|at| {
            let stated = if at + 1 == rows { "" } else { headers };
            ("TD", stated, [].as_slice())
        }));
        header_breaches(&elements, &part_2())
    };
    assert_eq!(breaches(20), [HeaderBreach::HeadersIncomplete]);
    assert_eq!(breaches(1101), [HeaderBreach::Unsettled]);
}

/// ISO 32000-1 Table 349: a cell spanning two rows holds the first column of both, and the second
/// row's one cell takes the second column — a grid of two by two, regular in part 2's sense.
#[test]
fn a_row_span_is_laid_out_and_a_regular_table_meets_both_parts() {
    let elements: &[(&str, &str, &[usize])] = &[
        ("Document", "", &[1]),
        ("Table", "", &[2, 5]),
        ("TR", "", &[3, 4]),
        ("TD", ROWS_2, &[]),
        ("TD", "", &[]),
        ("TR", "", &[6]),
        ("TD", "", &[]),
    ];
    assert_eq!(table_breaches(elements, &part_1()), []);
    assert_eq!(table_breaches(elements, &part_2()), []);
}

/// ISO 32000-1 Tables 337 and 349: the second row's first cell spans two columns from the first,
/// and the first row's second cell still holds the second — two cells in one place, in both parts.
#[test]
fn two_cells_spanning_into_one_place_intersect() {
    let elements: &[(&str, &str, &[usize])] = &[
        ("Document", "", &[1]),
        ("Table", "", &[2, 5]),
        ("TR", "", &[3, 4]),
        ("TD", "", &[]),
        ("TD", ROWS_2, &[]),
        ("TR", "", &[6]),
        ("TD", COLUMNS_2, &[]),
    ];
    assert_eq!(
        table_breaches(elements, &part_1()),
        [TableBreach::CellsIntersect]
    );
    assert!(table_breaches(elements, &part_2()).contains(&TableBreach::CellsIntersect));
}

/// ISO 32000-1 Table 349: "The number of rows in the enclosing table that shall be spanned by the
/// cell" — a table of one row has no second row for a cell to span.
#[test]
fn a_row_span_past_the_last_row_is_unmet() {
    let elements: &[(&str, &str, &[usize])] = &[
        ("Document", "", &[1]),
        ("Table", "", &[2]),
        ("TR", "", &[3]),
        ("TD", ROWS_2, &[]),
    ];
    assert_eq!(
        table_breaches(elements, &part_1()),
        [TableBreach::SpanPastTable]
    );
}

/// ISO 14289-2 section 8.2.5.26: "Tables shall be regular." Part 1 prints no such sentence, so a
/// row shorter than its neighbour is part 2's breach alone.
#[test]
fn rows_of_different_widths_are_irregular_in_part_2_only() {
    let elements: &[(&str, &str, &[usize])] = &[
        ("Document", "", &[1]),
        ("Table", "", &[2, 5]),
        ("TR", "", &[3, 4]),
        ("TD", "", &[]),
        ("TD", "", &[]),
        ("TR", "", &[6]),
        ("TD", "", &[]),
    ];
    assert_eq!(table_breaches(elements, &part_1()), []);
    assert_eq!(
        table_breaches(elements, &part_2()),
        [TableBreach::Irregular]
    );
}

/// ISO 14289-2 section 8.2.5.26's note 2: row groups are regular where "cells do not span row
/// groups"; a header cell spanning into the body is part 2's breach, and part 1's grid is whole.
#[test]
fn a_cell_spanning_from_the_head_into_the_body_crosses_row_groups() {
    let elements: &[(&str, &str, &[usize])] = &[
        ("Document", "", &[1]),
        ("Table", "", &[2, 6]),
        ("THead", "", &[3]),
        ("TR", "", &[4, 5]),
        ("TH", ROWS_2, &[]),
        ("TH", "", &[]),
        ("TBody", "", &[7]),
        ("TR", "", &[8]),
        ("TD", "", &[]),
    ];
    assert_eq!(table_breaches(elements, &part_1()), []);
    assert_eq!(
        table_breaches(elements, &part_2()),
        [TableBreach::SpanCrossesRowGroup]
    );
}

/// A part 1 file whose one page names each of `fonts` (objects from 6 on, in order) as `/F0`,
/// `/F1` and so on, followed by `more` objects the fonts refer to.
fn with_fonts(fonts: &[&str], more: &[&str]) -> Document {
    let names: Vec<String> = (0..fonts.len())
        .map(|index| format!("/F{index} {} 0 R", index.saturating_add(6)))
        .collect();
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R /Metadata 4 0 R /MarkInfo << /Marked true >> \
         /ViewerPreferences << /DisplayDocTitle true >> /Lang (en-GB) >>"
            .to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << /Font << {} >> \
             >> >>",
            names.join(" ")
        ),
        format!(
            "<< /Type /Metadata /Subtype /XML /Length {} >>\nstream\n{PART_1}\nendstream",
            PART_1.len()
        ),
        "<< >>".to_owned(),
    ];
    objects.extend(fonts.iter().chain(more).map(|object| (*object).to_owned()));
    file_of(&objects)
}

/// The font rules `check` finds broken under `claim`.
fn font_rules(document: &Document, claim: &Claim) -> Vec<FontRule> {
    check(document, claim)
        .into_iter()
        .filter_map(|unmet| match unmet {
            Unmet::Font { rule, .. } => Some(rule),
            _ => None,
        })
        .collect()
}

/// ISO 14289-1 section 7.21.3.1: unless the `CMap` is an identity one, "the corresponding
/// Registry and Ordering strings in both CIDSystemInfo dictionaries shall be identical"; section
/// 7.21.3.3: a `CMap` not in Table 118 "shall be embedded".
#[test]
fn a_composite_font_s_collection_and_cmap_are_read() {
    let japan = "<< /Type /Font /Subtype /CIDFontType0 /BaseFont /F /CIDSystemInfo << /Registry \
                 (Adobe) /Ordering (Japan1) /Supplement 2 >> >>";
    let china = "<< /Type /Font /Subtype /CIDFontType0 /BaseFont /F /CIDSystemInfo << /Registry \
                 (Adobe) /Ordering (GB1) /Supplement 2 >> >>";
    let document = with_fonts(
        &[
            "<< /Type /Font /Subtype /Type0 /BaseFont /F /Encoding /UniJIS-UCS2-H \
             /DescendantFonts [9 0 R] >>",
            "<< /Type /Font /Subtype /Type0 /BaseFont /F /Encoding /Private-H \
             /DescendantFonts [10 0 R] >>",
            "<< /Type /Font /Subtype /Type0 /BaseFont /F /Encoding /Identity-H \
             /DescendantFonts [9 0 R] >>",
        ],
        &[china, japan],
    );
    assert_eq!(
        font_rules(&document, &part_1()),
        [
            FontRule::CollectionDisagrees("Ordering"),
            FontRule::CMapNotEmbedded("Private-H".to_owned()),
        ]
    );
}

/// ISO 14289-1 section 7.21.3.2: an embedded Type 2 `CIDFont` "shall contain a CIDToGIDMap entry".
#[test]
fn an_embedded_type2_cid_font_states_its_cid_to_gid_map() {
    let document = with_fonts(
        &[
            "<< /Type /Font /Subtype /Type0 /BaseFont /F /Encoding /Identity-H \
           /DescendantFonts [7 0 R] >>",
        ],
        &[
            "<< /Type /Font /Subtype /CIDFontType2 /BaseFont /F /FontDescriptor 8 0 R \
             /CIDSystemInfo << /Registry (Adobe) /Ordering (Japan1) /Supplement 2 >> >>",
            "<< /Type /FontDescriptor /FontName /F /Flags 4 /FontFile2 9 0 R >>",
            "<< /Length 4 >>\nstream\nabcd\nendstream",
        ],
    );
    assert_eq!(font_rules(&document, &part_1()), [FontRule::CidToGidMap]);
}

/// ISO 14289-1 section 7.21.6: a non-symbolic `TrueType` font names `MacRomanEncoding` or
/// `WinAnsiEncoding` and its `Differences` only Adobe Glyph List names; a symbolic one states no
/// `Encoding`. Section 7.21.7: the symbolic one, under no exemption, owes a `ToUnicode` `CMap`.
#[test]
fn truetype_encodings_and_the_to_unicode_they_owe_are_read() {
    let document = with_fonts(
        &[
            "<< /Type /Font /Subtype /TrueType /BaseFont /A /FontDescriptor 9 0 R \
             /Encoding /WinAnsiEncoding >>",
            "<< /Type /Font /Subtype /TrueType /BaseFont /B /FontDescriptor 9 0 R \
             /Encoding << /BaseEncoding /StandardEncoding /Differences [65 /A /myglyph] >> >>",
            "<< /Type /Font /Subtype /TrueType /BaseFont /C /FontDescriptor 10 0 R \
             /Encoding /StandardEncoding >>",
        ],
        &[
            "<< /Type /FontDescriptor /FontName /A /Flags 32 >>",
            "<< /Type /FontDescriptor /FontName /C /Flags 4 >>",
        ],
    );
    assert_eq!(
        font_rules(&document, &part_1()),
        [
            FontRule::TrueTypeEncoding,
            FontRule::Differences("myglyph".to_owned()),
            FontRule::SymbolicEncoding,
            FontRule::ToUnicodeAbsent,
        ]
    );
}

/// ISO 14289-1 section 7.21.7: "The Unicode values specified in the ToUnicode CMap shall all be
/// greater than zero (0), but not equal to either U+FEFF or U+FFFE."
#[test]
fn a_to_unicode_value_of_the_byte_order_mark_is_unmet() {
    let map = "1 beginbfchar\n<01> <FEFF>\nendbfchar";
    let stream = format!("<< /Length {} >>\nstream\n{map}\nendstream", map.len());
    let document = with_fonts(
        &["<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /ToUnicode 7 0 R >>"],
        &[&stream],
    );
    assert_eq!(
        font_rules(&document, &part_1()),
        [FontRule::ToUnicodeValue('\u{FEFF}')]
    );
}

/// The exempt collections differ by part: part 1 section 7.21.7 names Adobe-Korea1, part 2
/// section 8.4.5.8 Adobe-KR, so an `Identity-H` font over `KR` without a `ToUnicode` owes one in
/// part 1 alone.
#[test]
fn the_exempt_collections_are_each_part_s_own() {
    let document = with_fonts(
        &[
            "<< /Type /Font /Subtype /Type0 /BaseFont /F /Encoding /Identity-H \
           /DescendantFonts [7 0 R] >>",
        ],
        &[
            "<< /Type /Font /Subtype /CIDFontType0 /BaseFont /F /CIDSystemInfo << /Registry \
           (Adobe) /Ordering (KR) /Supplement 9 >> >>",
        ],
    );
    assert_eq!(
        font_rules(&document, &part_1()),
        [FontRule::ToUnicodeAbsent]
    );
    assert_eq!(font_rules(&document, &part_2()), []);
}

/// A part 1 file whose one page holds the annotation `annot` (object 10, `/StructParent 1`
/// where it states one), filed under an element of type `element` (object 11) with `extra` in
/// it, and `more` numbered from object 12.
fn annotated(annot: &str, element: &str, extra: &str, more: &[&str]) -> Document {
    annotated_at("[10 10 30 30]", annot, element, "", extra, more)
}

/// [`annotated`]'s file, the annotation's `/Rect` being `rect` and its element's `/K` holding
/// `kids` after the object reference.
fn annotated_at(
    rect: &str,
    annot: &str,
    element: &str,
    kids: &str,
    extra: &str,
    more: &[&str],
) -> Document {
    let content = "/P <</MCID 0>> BDC EMC";
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R /Metadata 4 0 R /StructTreeRoot 5 0 R /MarkInfo << \
         /Marked true >> /ViewerPreferences << /DisplayDocTitle true >> /Lang (en-GB) >>"
            .to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /StructParents 0 /Contents 8 0 R \
         /Tabs /S /Annots [10 0 R] >>"
            .to_owned(),
        format!(
            "<< /Type /Metadata /Subtype /XML /Length {} >>\nstream\n{PART_1}\nendstream",
            PART_1.len()
        ),
        "<< /Type /StructTreeRoot /K 6 0 R /ParentTree 7 0 R /ParentTreeNextKey 2 >>".to_owned(),
        "<< /Type /StructElem /S /Document /P 5 0 R /K [9 0 R 11 0 R] >>".to_owned(),
        "<< /Nums [0 [9 0 R] 1 11 0 R] >>".to_owned(),
        format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        ),
        "<< /Type /StructElem /S /P /P 6 0 R /Pg 3 0 R /K 0 >>".to_owned(),
        format!("<< /Type /Annot /Rect {rect} {annot} >>"),
        format!(
            "<< /Type /StructElem /S /{element} /P 6 0 R /Pg 3 0 R /K [<< /Type /OBJR /Obj 10 \
             0 R >> {kids}] {extra} >>"
        ),
    ];
    objects.extend(more.iter().map(|object| (*object).to_owned()));
    file_of(&objects)
}

/// ADR 4733: part 1 section 7.18.1 with ISO 32000-1:2008, 14.8.4.4.3 — "Annotation elements
/// shall be used for all types of annotations other than links ... and forms" —, section 7.18.4's
/// `Form` for a widget and section 7.18.5's `Link` for a link.
#[test]
fn an_annotation_is_filed_under_the_element_its_subtype_names() {
    let highlight = "/Subtype /Highlight /Contents (Marked) /StructParent 1";
    let link = "/Subtype /Link /Contents (Home) /StructParent 1";
    let widget = "/Subtype /Widget /FT /Tx /T (name) /TU (Your name) /StructParent 1";
    for (annot, element) in [(highlight, "Annot"), (link, "Link"), (widget, "Form")] {
        assert_eq!(
            unmet_in(&annotated(annot, element, "", &[])),
            Vec::new(),
            "{annot}"
        );
    }
    for (annot, subtype, wanted) in [
        (highlight, "Highlight", "Annot"),
        (link, "Link", "Link"),
        (widget, "Widget", "Form"),
    ] {
        assert_eq!(
            unmet_in(&annotated(annot, "Span", "", &[])),
            vec![Unmet::AnnotationElement {
                page: 1,
                subtype: subtype.to_owned(),
                wanted,
            }],
            "{annot}"
        );
    }
}

/// ADR 4733: part 1 section 7.18.1's "alternative description" and section 7.18.5's "alternate
/// description via their Contents key" are read as text, so an empty string describes nothing;
/// section 7.18.1 still asks only for the `/Contents` key.
#[test]
fn an_empty_description_describes_nothing() {
    let undescribed = "/Subtype /Highlight /StructParent 1";
    assert_eq!(
        unmet_in(&annotated(
            undescribed,
            "Annot",
            "/Alt (A marked passage)",
            &[]
        )),
        Vec::new()
    );
    assert_eq!(
        unmet_in(&annotated(undescribed, "Annot", "/Alt ()", &[])),
        vec![Unmet::AnnotationUndescribed { page: 1 }]
    );
    let link = |contents: &str| format!("/Subtype /Link /StructParent 1 {contents}");
    assert_eq!(
        unmet_in(&annotated(&link("/Contents (Home)"), "Link", "", &[])),
        Vec::new()
    );
    for contents in ["/Contents ()", ""] {
        assert_eq!(
            unmet_in(&annotated(&link(contents), "Link", "/Alt (Home)", &[])),
            vec![Unmet::LinkUndescribed { page: 1 }],
            "{contents:?}"
        );
    }
}

/// ADR 4733: part 1 section 7.18.2, "Annotations of subtype TrapNet shall not be permitted", and
/// section 7.18.8's `PrinterMark`, an incidental artifact outside the tree; section 7.18.1's
/// first sentence exempts a hidden annotation from both.
#[test]
fn a_trap_network_is_refused_and_a_printers_mark_stays_out_of_the_tree() {
    assert_eq!(
        unmet_in(&annotated(
            "/Subtype /TrapNet /Contents (Traps) /StructParent 1",
            "Annot",
            "",
            &[]
        )),
        vec![Unmet::TrapNet { page: 1 }]
    );
    assert_eq!(
        unmet_in(&annotated(
            "/Subtype /TrapNet /Contents (Traps) /F 2 /StructParent 1",
            "Annot",
            "",
            &[]
        )),
        Vec::new()
    );
    assert_eq!(
        unmet_in(&annotated(
            "/Subtype /PrinterMark /StructParent 1",
            "Annot",
            "",
            &[]
        )),
        vec![Unmet::PrinterMarkTagged { page: 1 }]
    );
    assert_eq!(
        unmet_in(&annotated("/Subtype /PrinterMark", "Annot", "", &[])),
        Vec::new()
    );
}

/// ADR 4733: part 1 section 7.18.6.2 — "In the media clip data dictionary, the optional CT and
/// Alt keys (ISO 32000-1:2008, 13.2.4.2, Table 274) are required" —, reached through a screen
/// annotation's rendition action and its media rendition.
#[test]
fn a_media_clip_states_its_type_and_its_alternative() {
    let screen = |clip: &str| {
        annotated(
            "/Subtype /Screen /Contents (A film) /StructParent 1 /A << /S /Rendition /R << /S /MR \
             /C 12 0 R >> >>",
            "Annot",
            "",
            &[&format!("<< /Type /MediaClip /S /MCD {clip} >>")],
        )
    };
    assert_eq!(
        unmet_in(&screen("/CT (video/mp4) /Alt [(en) (A film)]")),
        Vec::new()
    );
    assert_eq!(
        unmet_in(&screen("/Alt [(en) (A film)]")),
        vec![Unmet::MediaClip {
            page: 1,
            entry: "CT"
        }]
    );
    assert_eq!(
        unmet_in(&screen("/CT (video/mp4)")),
        vec![Unmet::MediaClip {
            page: 1,
            entry: "Alt"
        }]
    );
}

/// [`structured_with`]'s file under a part 2 claim: what section 8.2.4 finds of it.
fn structure_types(elements: &[(&str, &str, &[usize])], role_map: &str) -> Vec<Unmet> {
    check(&structured_with(elements, role_map), &part_2())
        .into_iter()
        .filter(|unmet| matches!(unmet, Unmet::StructureType { .. }))
        .collect()
}

/// ADR 4734: part 2 section 8.2.4 — every element ends in the PDF 1.7, PDF 2.0 or `MathML`
/// namespace, one stating none at a PDF 1.7 type, and no type of an explicit namespace is mapped
/// to another of the same.
#[test]
fn every_element_ends_in_a_namespace_the_part_admits() {
    const PDF_2: &str = "<< /NS (http://iso.org/pdf2/ssn) >>";
    const XHTML: &str = "(http://www.w3.org/1999/xhtml)";
    let met = structure_types(
        &[("Document", "", &[1]), ("Standard", "", &[])],
        "/Standard /P",
    );
    assert_eq!(met, Vec::new());
    let mathml = "/NS << /NS (http://www.w3.org/1998/Math/MathML) >>";
    assert_eq!(
        structure_types(&[("Document", "", &[1]), ("math", mathml, &[])], ""),
        Vec::new()
    );
    let breach = |element: &str, breach: &'static str| {
        vec![Unmet::StructureType {
            element: element.to_owned(),
            breach,
        }]
    };
    assert_eq!(
        structure_types(
            &[("Document", "", &[1]), ("Standard", "", &[])],
            "/Standard /p"
        ),
        breach("Standard", super::namespaces::NO_NAMESPACE)
    );
    assert_eq!(
        structure_types(
            &[("Document", "", &[1]), ("Standard", "", &[])],
            "/Standard /Body /Body /Standard"
        ),
        breach("Standard", super::namespaces::NO_NAMESPACE)
    );
    assert_eq!(
        structure_types(&[("Document", "", &[1]), ("Title", "", &[])], ""),
        breach("Title", super::namespaces::NOT_PDF_1_7)
    );
    let to_pdf_2 = format!("/NS {XHTML} /RoleMapNS << /Q [/P {PDF_2}] >>");
    assert_eq!(
        structure_types(
            &[
                ("Document", "", &[1]),
                ("Q", &format!("/NS << {to_pdf_2} >>"), &[])
            ],
            ""
        ),
        Vec::new()
    );
    let same = format!(
        "/NS << /NS {XHTML} /RoleMapNS << /Q [/R << /NS {XHTML} /RoleMapNS << /R [/P {PDF_2}] >> \
         >>] >> >>"
    );
    assert_eq!(
        structure_types(&[("Document", "", &[1]), ("Q", &same, &[])], ""),
        breach("Q", super::namespaces::SAME_NAMESPACE)
    );
}

/// What part 2 section 8.9 finds of `document` (ADR 4753).
fn annotation_rules(document: &Document) -> Vec<(&'static str, String)> {
    check(document, &part_2())
        .into_iter()
        .filter_map(|unmet| match unmet {
            Unmet::AnnotationRule {
                section, subtype, ..
            } => Some((section, subtype)),
            _ => None,
        })
        .collect()
}

/// One section 8.9 breach of the annotation `subtype`.
fn rule(section: &'static str, subtype: &str) -> Vec<(&'static str, String)> {
    vec![(section, subtype.to_owned())]
}

/// ADR 4753: part 2 section 8.9.2.2 — an annotation whose `Invisible` flag is set, or whose
/// `NoView` flag is set without `ToggleNoView`, is an artifact: outside the tree or inside an
/// `Artifact` element — and sections 8.9.2.4.13 and 8.9.2.4.14's zero-sized widget and printer's
/// mark, which are artifacts too.
#[test]
fn an_annotation_its_flags_hide_for_good_is_an_artifact() {
    let highlight =
        |flags: u32| format!("/Subtype /Highlight /Contents (Seen) /F {flags} /StructParent 1");
    assert_eq!(
        annotation_rules(&annotated(&highlight(1), "Annot", "", &[])),
        rule("8.9.2.2", "Highlight")
    );
    assert_eq!(
        annotation_rules(&annotated(&highlight(32), "Annot", "", &[])),
        rule("8.9.2.2", "Highlight")
    );
    for (flags, element) in [(1, "Artifact"), (288, "Annot"), (4, "Annot")] {
        assert_eq!(
            annotation_rules(&annotated(&highlight(flags), element, "", &[])),
            Vec::new(),
            "{flags} {element}"
        );
    }
    assert_eq!(
        annotation_rules(&annotated(
            "/Subtype /Highlight /Contents (Seen) /F 1",
            "Annot",
            "",
            &[]
        )),
        Vec::new()
    );
    assert_eq!(
        annotation_rules(&annotated(
            "/Subtype /PrinterMark /StructParent 1",
            "Annot",
            "",
            &[]
        )),
        rule("8.9.2.4.14", "PrinterMark")
    );
    let widget = "/Subtype /Widget /FT /Tx /T (sig) /TU (Signature) /StructParent 1";
    assert_eq!(
        annotation_rules(&annotated_at("[10 10 10 10]", widget, "Form", "", "", &[])),
        rule("8.9.2.4.13", "Widget")
    );
    assert_eq!(
        annotation_rules(&annotated_at(
            "[10 10 10 10]",
            widget,
            "Artifact",
            "",
            "",
            &[]
        )),
        Vec::new()
    );
    assert_eq!(
        annotation_rules(&annotated(widget, "Form", "", &[])),
        Vec::new()
    );
}

/// ADR 4753: part 2 sections 8.9.1, 8.9.2.3 and 8.9.2.4.9 — no deprecated type, a markup
/// annotation that is real content enclosed in `Annot`, and no popup in the tree.
#[test]
fn each_annotation_type_stands_where_part_2_puts_it() {
    let highlight = "/Subtype /Highlight /Contents (Marked) /StructParent 1";
    assert_eq!(
        annotation_rules(&annotated(highlight, "Annot", "", &[])),
        Vec::new()
    );
    assert_eq!(
        annotation_rules(&annotated(highlight, "Span", "", &[])),
        rule("8.9.2.3", "Highlight")
    );
    assert_eq!(
        annotation_rules(&annotated(highlight, "Artifact", "", &[])),
        Vec::new()
    );
    assert_eq!(
        annotation_rules(&annotated(
            "/Subtype /Sound /Contents (A bell) /StructParent 1",
            "Annot",
            "",
            &[]
        )),
        rule("8.9.1", "Sound")
    );
    assert_eq!(
        annotation_rules(&annotated(
            "/Subtype /Popup /StructParent 1",
            "Annot",
            "",
            &[]
        )),
        rule("8.9.2.4.9", "Popup")
    );
    assert_eq!(
        annotation_rules(&annotated("/Subtype /Popup", "Annot", "", &[])),
        Vec::new()
    );
}

/// ADR 4753: part 2 sections 8.9.2.4.8, 8.9.2.4.12 and 8.9.2.4.19 — an ink annotation's
/// `/Contents` describes it, a screen annotation states one, and a 3D or rich media annotation's
/// describes it; and section 8.9.4.2, an element's `/Alt` repeats the `/Contents` it encloses.
#[test]
fn an_annotation_states_the_contents_its_type_asks() {
    let ink = |contents: &str| format!("/Subtype /Ink {contents} /StructParent 1");
    assert_eq!(
        annotation_rules(&annotated(&ink("/Contents (A tick)"), "Annot", "", &[])),
        Vec::new()
    );
    for contents in ["", "/Contents ()"] {
        assert_eq!(
            annotation_rules(&annotated(&ink(contents), "Annot", "", &[])),
            rule("8.9.2.4.8", "Ink"),
            "{contents:?}"
        );
    }
    assert_eq!(
        annotation_rules(&annotated(
            "/Subtype /Screen /StructParent 1",
            "Annot",
            "",
            &[]
        )),
        rule("8.9.2.4.12", "Screen")
    );
    assert_eq!(
        annotation_rules(&annotated(
            "/Subtype /Screen /Contents () /StructParent 1",
            "Annot",
            "",
            &[]
        )),
        Vec::new()
    );
    assert_eq!(
        annotation_rules(&annotated(
            "/Subtype /RichMedia /Contents () /StructParent 1",
            "Annot",
            "",
            &[]
        )),
        rule("8.9.2.4.19", "RichMedia")
    );
    let marked = "/Subtype /Highlight /Contents (Marked) /StructParent 1";
    assert_eq!(
        annotation_rules(&annotated(marked, "Annot", "/Alt (Marked)", &[])),
        Vec::new()
    );
    assert_eq!(
        annotation_rules(&annotated(marked, "Annot", "/Alt (Underlined)", &[])),
        rule("8.9.4.2", "Highlight")
    );
    // The same six characters in UTF-16BE and in UTF-8, ISO 32000-2 §7.9.2.2's other two encodings
    // of a text string, are the same value (ADR 10038).
    for alt in [
        "/Alt <FEFF004D00610072006B00650064>",
        "/Alt <EFBBBF4D61726B6564>",
    ] {
        assert_eq!(
            annotation_rules(&annotated(marked, "Annot", alt, &[])),
            Vec::new(),
            "{alt}"
        );
    }
    let other = "/Alt <FEFF004D00610072006B00650072>";
    assert_eq!(
        annotation_rules(&annotated(marked, "Annot", other, &[])),
        rule("8.9.4.2", "Highlight")
    );
}

/// Part 2 section 8.9.2.3: "When both RC and Contents entries are present, they shall be textually
/// equivalent." A note whose rich text states its `/Contents` across two paragraphs, its white space
/// laid out as chapter 27 of XFA 3.3 compresses it, meets it; one whose rich text says something
/// else does not; and one with only an `/RC`, or a rich text string that is not well formed, is not
/// compared (ADR 4824).
#[test]
fn a_markup_annotation_s_rich_text_is_its_contents() {
    let note = |rich: &str, contents: &str| {
        format!(
            "/Subtype /Text /StructParent 1 {contents} /RC (<?xml version=\"1.0\"?><body \
             xmlns=\"http://www.w3.org/1999/xhtml\"><p>{rich}</p></body>)"
        )
    };
    let rules = |rich: &str, contents: &str| {
        annotation_rules(&annotated(&note(rich, contents), "Annot", "", &[]))
    };
    assert_eq!(
        rules(
            "Check the  totals</p><p>before filing",
            "/Contents (Check the totals\rbefore filing)"
        ),
        Vec::new()
    );
    assert_eq!(
        rules("Check the totals", "/Contents (Ignore the totals)"),
        rule("8.9.2.3", "Text")
    );
    assert_eq!(rules("Check the totals", ""), Vec::new());
    assert_eq!(
        rules("Check the <&totals", "/Contents (Ignore the totals)"),
        Vec::new(),
        "a rich text string that is not well formed says nothing this reading can name"
    );
}

/// ADR 4753: part 2 section 8.9.2.1 — no marked-content reference into an annotation's
/// appearance stream.
#[test]
fn an_appearance_stream_is_not_substructured() {
    let appearance =
        "<< /Type /XObject /Subtype /Form /BBox [0 0 20 20] /Length 0 >>\nstream\n\nendstream";
    let annot = "/Subtype /Highlight /Contents (Marked) /StructParent 1 /AP << /N 12 0 R >>";
    let reference = "<< /Type /MCR /Stm 12 0 R /Pg 3 0 R /MCID 0 >>";
    assert_eq!(
        annotation_rules(&annotated_at(
            "[10 10 30 30]",
            annot,
            "Annot",
            reference,
            "",
            &[appearance]
        )),
        rule("8.9.2.1", "Highlight")
    );
    assert_eq!(
        annotation_rules(&annotated_at(
            "[10 10 30 30]",
            annot,
            "Annot",
            "",
            "",
            &[appearance]
        )),
        Vec::new()
    );
}

/// [`structured_with`]'s file under a part 2 claim: what ISO/TS 32005 Table 5 finds of it.
fn contained(elements: &[(&str, &str, &[usize])], role_map: &str) -> Vec<Unmet> {
    check(&structured_with(elements, role_map), &part_2())
        .into_iter()
        .filter(|unmet| matches!(unmet, Unmet::Containment { .. }))
        .collect()
}

/// ADR 4754: part 2 section 8.2.4's last paragraph with ISO/TS 32005 clause 7.2 — a child Table 5
/// does not list under its parent, or one listed `0..1` standing twice, read after role mapping;
/// and clause 5.2's exemption for a tree of PDF 1.7 elements alone.
#[test]
fn an_element_holds_what_table_5_lists() {
    const PDF_2: &str = "/NS << /NS (http://iso.org/pdf2/ssn) >>";
    let breach = |parent: &str, child: &str, breach: &'static str| {
        vec![Unmet::Containment {
            parent: parent.to_owned(),
            child: child.to_owned(),
            breach,
        }]
    };
    assert_eq!(
        contained(
            &[("Document", PDF_2, &[1, 2]), ("P", "", &[]), ("H", "", &[])],
            ""
        ),
        Vec::new()
    );
    assert_eq!(
        contained(&[("Document", PDF_2, &[1]), ("TR", "", &[])], ""),
        breach("Document", "TR", super::containment::NOT_LISTED)
    );
    assert_eq!(
        contained(&[("Document", PDF_2, &[1]), ("Row", "", &[])], "/Row /TR"),
        breach("Document", "TR", super::containment::NOT_LISTED)
    );
    assert_eq!(
        contained(
            &[("Document", PDF_2, &[1, 2]), ("H", "", &[]), ("H", "", &[])],
            ""
        ),
        breach("Document", "H", super::containment::MORE_THAN_ONCE)
    );
    assert_eq!(
        contained(&[("Document", PDF_2, &[1]), ("H3", "", &[])], ""),
        Vec::new()
    );
    assert_eq!(
        contained(&[("Document", "", &[1]), ("TR", "", &[])], ""),
        Vec::new()
    );
}

/// A type Table 5 names as a fixture spells it: a heading `Hn` as `H1`, with the namespace entry
/// of the standard structure namespace that defines it, PDF 2.0's where both do; `None` for the
/// table's `content item` and for `MathML`, which no structure element of this vocabulary is.
fn spelled_for_table_5(kind: &str) -> Option<(&str, &'static str)> {
    use crate::structure::{StandardNamespace, StandardType};
    const PDF_2: &str = "/NS << /NS (http://iso.org/pdf2/ssn) >>";
    let name = if kind == "Hn" { "H1" } else { kind };
    if StandardType::read_in(name, StandardNamespace::Pdf2_0).is_some() {
        Some((name, PDF_2))
    } else if StandardType::read_in(name, StandardNamespace::Pdf1_7).is_some() {
        Some((name, ""))
    } else {
        None
    }
}

/// The `Containment` breaches of one generated tree — a PDF 2.0 `Document` holding `parent`,
/// which holds `child` `times` times — that name the pair, read by the containment module alone.
fn pair_breaches(parent: &str, child: &str, times: usize) -> Vec<&'static str> {
    let (Some((parent_name, parent_space)), Some((child_name, child_space))) =
        (spelled_for_table_5(parent), spelled_for_table_5(child))
    else {
        return Vec::new();
    };
    let kids: Vec<usize> = (2..times.saturating_add(2)).collect();
    let mut elements: Vec<(&str, &str, &[usize])> = vec![
        ("Document", "/NS << /NS (http://iso.org/pdf2/ssn) >>", &[1]),
        (parent_name, parent_space, &kids),
    ];
    elements.extend((0..times).map(|_| (child_name, child_space, &[] as &[usize])));
    let mut unmet = Vec::new();
    super::containment::containment(&structured_with(&elements, ""), &mut unmet);
    unmet
        .into_iter()
        .filter_map(|unmet| match unmet {
            Unmet::Containment {
                parent: of,
                child: held,
                breach,
            } if of == parent && held == child => Some(breach),
            _ => None,
        })
        .collect()
}

/// ADR 4885: every row of ISO/TS 32005 Table 5, which carries ISO 32000-2 Annex L's Table L.2, is
/// read from the table as data — for each parent row, every child it lists stands under it once
/// unrefused, a child listed `0..1` or `1` standing twice is refused as more than once, and every
/// type of the table the row does not list is refused as not listed. The fixtures are generated
/// from the program's copy, so this holds that the reader applies it; that the copy is the printed
/// table is [`table_5`]'s.
#[test]
fn every_row_of_table_5_admits_what_it_lists_and_refuses_what_it_does_not() {
    use super::containment::{MORE_THAN_ONCE, NOT_LISTED, Occ, table::CHILDREN};
    let mut types: Vec<&str> = CHILDREN
        .iter()
        .flat_map(|(parent, children)| {
            std::iter::once(*parent).chain(children.iter().map(|(child, _)| *child))
        })
        .filter(|kind| *kind != "StructTreeRoot" && spelled_for_table_5(kind).is_some())
        .collect();
    types.sort_unstable();
    types.dedup();
    let mut rows = 0_usize;
    for (parent, children) in CHILDREN {
        if *parent == "StructTreeRoot" || spelled_for_table_5(parent).is_none() {
            continue;
        }
        rows = rows.saturating_add(1);
        for (child, occ) in *children {
            if spelled_for_table_5(child).is_none() {
                continue;
            }
            assert_eq!(
                pair_breaches(parent, child, 1),
                Vec::<&str>::new(),
                "{parent} > {child}"
            );
            let twice = pair_breaches(parent, child, 2);
            match occ {
                Occ::AtMostOne | Occ::One => {
                    assert_eq!(twice, vec![MORE_THAN_ONCE], "{parent} > {child} twice");
                }
                _ => assert_eq!(twice, Vec::<&str>::new(), "{parent} > {child} twice"),
            }
        }
        for unlisted in types
            .iter()
            .filter(|kind| !children.iter().any(|(child, _)| child == *kind))
        {
            assert_eq!(
                pair_breaches(parent, unlisted, 1),
                vec![NOT_LISTED],
                "{parent} > {unlisted}"
            );
        }
    }
    assert!(rows > 40, "Table 5's rows were read: {rows}");
}

/// ADR 4755: part 1 section 7.1 — a non-standard type maps, directly or through others, to a
/// standard one, a standard type is not remapped, and a circle of non-standard types terminates
/// nowhere; a type mapped to itself remaps nothing.
#[test]
fn every_type_ends_at_a_standard_type_and_none_is_remapped() {
    let role_map = |elements: &[(&str, &str, &[usize])], map: &str| {
        check(&structured_with(elements, map), &part_1())
            .into_iter()
            .filter(|unmet| matches!(unmet, Unmet::RoleMap { .. }))
            .collect::<Vec<_>>()
    };
    let breach = |element: &str, breach: &'static str| Unmet::RoleMap {
        element: element.to_owned(),
        breach,
    };
    let custom: &[(&str, &str, &[usize])] = &[("Document", "", &[1]), ("Standard", "", &[])];
    assert_eq!(role_map(custom, "/Standard /P"), Vec::new());
    assert_eq!(
        role_map(custom, "/Standard /Sect2 /Sect2 /Sect"),
        Vec::new()
    );
    assert_eq!(
        role_map(custom, "/Standard /Body"),
        vec![breach("Standard", super::role_map::UNMAPPED)]
    );
    assert_eq!(
        role_map(custom, "/Standard /Body /Body /Standard"),
        vec![breach("Standard", super::role_map::UNMAPPED)]
    );
    let paragraph: &[(&str, &str, &[usize])] = &[("Document", "", &[1]), ("P", "", &[])];
    assert_eq!(
        role_map(paragraph, "/P /Span"),
        vec![breach("P", super::role_map::REMAPPED)]
    );
    assert_eq!(role_map(paragraph, "/P /P"), Vec::new());
}

/// ADR 4755: part 1 section 7.1, "Files claiming conformance with this International Standard
/// shall have a Suspects value of false".
#[test]
fn a_part_1_file_states_no_tag_suspects() {
    let suspected = |mark_info: &str| {
        let objects = vec![
            format!(
                "<< /Type /Catalog /Pages 2 0 R /Metadata 4 0 R /StructTreeRoot 5 0 R /MarkInfo \
                 << {mark_info} >> >>"
            ),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] >>".to_owned(),
            format!(
                "<< /Type /Metadata /Subtype /XML /Length {} >>\nstream\n{PART_1}\nendstream",
                PART_1.len()
            ),
            "<< /Type /StructTreeRoot /K 6 0 R >>".to_owned(),
            "<< /Type /StructElem /S /Document /P 5 0 R >>".to_owned(),
        ];
        check(&file_of(&objects), &part_1()).contains(&Unmet::Suspects)
    };
    assert!(suspected("/Marked true /Suspects true"));
    assert!(!suspected("/Marked true /Suspects false"));
    assert!(!suspected("/Marked true"));
}

/// ADR 4756: part 1 section 7.5 — where `Headers` and `ID` do not determine a table, each `TH`
/// states `Scope`.
#[test]
fn a_header_states_its_scope_where_headers_do_not_determine_the_table() {
    let scoped = |header: &str, data: &str| {
        check(
            &structured_with(
                &[
                    ("Document", "", &[1]),
                    ("Table", "", &[2, 5]),
                    ("TR", "", &[3]),
                    ("TH", header, &[]),
                    ("TD", data, &[]),
                    ("TR", "", &[4]),
                ],
                "",
            ),
            &part_1(),
        )
        .contains(&Unmet::HeaderScope)
    };
    assert!(scoped("", ""));
    assert!(!scoped("/A << /O /Table /Scope /Column >>", ""));
    assert!(!scoped("/ID (h1)", "/A << /O /Table /Headers [(h1)] >>"));
    assert!(scoped("/ID (h1)", "/A << /O /Table /Headers [(h2)] >>"));
}

/// [`part_1_drawing`]'s file under `packet`'s claim instead of part 1's, with `Document` in the
/// PDF 2.0 namespace part 2 asks of every element (ISO 14289-2 section 8.2.4).
fn drawing_under(packet: &str) -> Document {
    let content = "/P <</MCID 0>> BDC EMC";
    file_of(&[
        "<< /Type /Catalog /Pages 2 0 R /Metadata 4 0 R /StructTreeRoot 5 0 R /MarkInfo << \
         /Marked true >> /ViewerPreferences << /DisplayDocTitle true >> /Lang (en-GB) >>"
            .to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /StructParents 0 /Contents 8 0 R \
         >>"
        .to_owned(),
        format!(
            "<< /Type /Metadata /Subtype /XML /Length {} >>\nstream\n{packet}\nendstream",
            packet.len()
        ),
        "<< /Type /StructTreeRoot /K 6 0 R /ParentTree 7 0 R /ParentTreeNextKey 1 >>".to_owned(),
        "<< /Type /StructElem /S /Document /P 5 0 R /K [9 0 R] >>".to_owned(),
        "<< /Nums [0 [9 0 R]] >>".to_owned(),
        format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        ),
        "<< /Type /StructElem /S /P /P 6 0 R /Pg 3 0 R /K 0 >>".to_owned(),
    ])
}

/// `document` with the FDF `annotations` (Table 245's `/Annots`, objects numbered from 2)
/// imported as a person would, saved, and the save's settlement with the saved file.
fn imported_and_saved(document: &Document, annotations: &[&str]) -> (Settlement, Document) {
    use std::fmt::Write as _;
    let mut fdf = String::from("%FDF-1.2\n1 0 obj\n<< /FDF << /Annots [");
    for index in 0..annotations.len() {
        let _ = write!(fdf, " {} 0 R", index.saturating_add(2));
    }
    fdf.push_str(" ] >> >>\nendobj\n");
    for (index, annotation) in annotations.iter().enumerate() {
        let _ = write!(
            fdf,
            "{} 0 obj\n{annotation}\nendobj\n",
            index.saturating_add(2)
        );
    }
    fdf.push_str("trailer\n<< /Root 1 0 R >>\n%%EOF\n");
    let fdf = Document::open(fdf.into_bytes()).expect("an FDF file opens");
    let data = crate::forms_data::FormsData::read(&fdf).expect("an FDF catalog");
    let mut view = crate::view::ViewState::of(document);
    let imported = view.import(document, &data);
    assert_eq!(
        imported.annotations,
        annotations.len(),
        "every annotation placed"
    );
    let written = view.save(document).expect("it can be written");
    let saved = Document::open(written.bytes).expect("what was written opens");
    (written.accessibility, saved)
}

/// The reasons a settlement removed its claim for, empty where it kept it.
fn removed_for(settlement: &Settlement) -> Vec<Unshown> {
    match settlement {
        Settlement::Removed { because, .. } => because.clone(),
        _ => Vec::new(),
    }
}

/// ISO 14289-2 section 8.9.2.4.8: "A Contents entry describing the author’s intent shall be
/// provided." An ink annotation brought in with `/Contents ()` takes part 2's claim, as the check
/// refuses it; one that describes itself keeps it, and its popup is left outside the tree, as
/// section 8.9.2.4.9 says ("Popup annotations shall not be present in the structure tree") —
/// where filing it would have kept a claim the saved file breaks (ADR 4765).
#[test]
fn an_added_ink_annotation_states_what_part_2_asks() {
    let document = drawing_under(PART_2);
    let ink = |contents: &str| {
        format!(
            "<< /Type /Annot /Subtype /Ink /Page 0 /Rect [10 10 90 90] /InkList [[10 10 50 80]] \
             /Contents {contents} /Popup 3 0 R >>"
        )
    };
    let popup = "<< /Type /Annot /Subtype /Popup /Page 0 /Rect [100 100 190 190] /Parent 2 0 R >>";
    let (settled, saved) = imported_and_saved(&document, &[&ink("()"), popup]);
    assert_eq!(removed_for(&settled), [Unshown::AnnotationUndescribed]);
    assert!(
        unmet_in_claim(&saved, &part_2())
            .iter()
            .any(|unmet| matches!(
                unmet,
                Unmet::AnnotationRule {
                    section: "8.9.2.4.8",
                    ..
                }
            )),
        "the check refuses what the save named"
    );
    let (settled, saved) =
        imported_and_saved(&document, &[&ink("(the signature of Ada Lovelace)"), popup]);
    assert!(matches!(settled, Settlement::Kept(_)), "{settled:?}");
    let rules: Vec<Unmet> = unmet_in_claim(&saved, &part_2())
        .into_iter()
        .filter(|unmet| matches!(unmet, Unmet::AnnotationRule { .. }))
        .collect();
    assert_eq!(rules, Vec::new(), "the popup is not in the tree");
}

/// The claim the check reads under `claim`, which a saved file still states where it was kept.
fn unmet_in_claim(document: &Document, claim: &Claim) -> Vec<Unmet> {
    check(document, claim)
}

/// Part 1 asks nothing of an ink annotation's `/Contents` beyond section 7.18.1's key ("Any
/// annotation that does not have a Contents key in its dictionary shall have an alternative
/// description"), so the `/Contents ()` that takes part 2's claim keeps part 1's.
#[test]
fn part_1_asks_an_ink_annotation_for_the_key_only() {
    let ink = "<< /Type /Annot /Subtype /Ink /Page 0 /Rect [10 10 90 90] /InkList [[10 10 50 80]] \
               /Contents () >>";
    let (settled, saved) = imported_and_saved(&conforming_part_1(), &[ink]);
    assert!(matches!(settled, Settlement::Kept(_)), "{settled:?}");
    assert_eq!(unmet_in(&saved), Vec::new());
}

/// Part 2 section 8.9.1: "Annotation types deprecated in ISO 32000-2 shall not be present", among
/// them `Sound`, which Table 246 still lets an FDF file carry. A sound annotation is no refusal of
/// part 1, which is ISO 32000-1's. (Part 1 section 7.18.2's `TrapNet` is one of the six types Table
/// 246 keeps out of an FDF file, so no addition of this viewer's reaches it.)
#[test]
fn a_type_the_part_refuses_takes_the_claim() {
    let sound = "<< /Type /Annot /Subtype /Sound /Page 0 /Rect [10 10 30 30] /Contents (a chime) \
                 >>";
    let (settled, _) = imported_and_saved(&drawing_under(PART_2), &[sound]);
    assert_eq!(removed_for(&settled), [Unshown::AnnotationTypeRefused]);
    let (settled, _) = imported_and_saved(&conforming_part_1(), &[sound]);
    assert!(matches!(settled, Settlement::Kept(_)), "{settled:?}");
}

/// Part 2 section 8.9.2.2: an annotation whose `Invisible` flag is set "shall be" an artifact, and
/// one may "not be present in the structure tree": the save leaves it out and keeps the claim.
/// Part 1 has no such sentence, so there it is filed.
#[test]
fn an_invisible_annotation_is_an_artifact_in_part_2_only() {
    let square = "<< /Type /Annot /Subtype /Square /Page 0 /F 1 /Rect [10 10 90 90] /Contents \
                  (a box) >>";
    let (settled, saved) = imported_and_saved(&drawing_under(PART_2), &[square]);
    assert!(matches!(settled, Settlement::Kept(_)), "{settled:?}");
    let filed = |saved: &Document| {
        let page = saved.get(PAGE);
        let annots = saved.get_key(page.as_dict().expect("a page"), "Annots");
        let annot = annots.as_array().and_then(|annots| annots.first()).cloned();
        let annot = saved.resolve(&annot.expect("the square"));
        annot
            .as_dict()
            .is_some_and(|annot| annot.get("StructParent").is_some())
    };
    assert!(!filed(&saved), "outside the tree");
    assert_eq!(
        unmet_in_claim(&saved, &part_2())
            .into_iter()
            .filter(|unmet| matches!(unmet, Unmet::AnnotationRule { .. }))
            .collect::<Vec<_>>(),
        Vec::new()
    );
    let (_, saved) = imported_and_saved(&conforming_part_1(), &[square]);
    assert!(filed(&saved), "part 1 files it");
}

/// Part 2 section 8.9.2.4.10: a file attachment annotation's file specification dictionary
/// "shall include an AFRelationship entry".
#[test]
fn a_file_attachment_s_specification_states_its_relationship_in_part_2() {
    let attachment = |relationship: &str| {
        format!(
            "<< /Type /Annot /Subtype /FileAttachment /Page 0 /Rect [10 10 30 30] /Contents (the \
             data) /FS << /Type /Filespec /F (data.csv) /UF (data.csv) {relationship}>> >>"
        )
    };
    let (settled, _) = imported_and_saved(&drawing_under(PART_2), &[&attachment("")]);
    assert_eq!(removed_for(&settled), [Unshown::AnnotationTypeRefused]);
    let (settled, _) = imported_and_saved(
        &drawing_under(PART_2),
        &[&attachment("/AFRelationship /Data ")],
    );
    assert!(matches!(settled, Settlement::Kept(_)), "{settled:?}");
}

/// A file whose structure tree root holds element 0 of `elements` — each a type, extra entries of
/// its own (its `/K` too, where they state one) and the indices of its element children, element
/// `i` numbered `i + 6` — with
/// `catalog_extra` in the catalog and `more` numbered after the elements.
fn fixture(elements: &[(&str, &str, &[usize])], catalog_extra: &str, more: &[&str]) -> Document {
    let mut parents = vec![None; elements.len()];
    for (index, (_, _, children)) in elements.iter().enumerate() {
        for child in *children {
            parents[*child] = Some(index);
        }
    }
    let object = |index: usize| index.saturating_add(6);
    let mut objects = vec![
        format!(
            "<< /Type /Catalog /Pages 2 0 R /Metadata 4 0 R /StructTreeRoot 5 0 R /MarkInfo << \
             /Marked true >> /ViewerPreferences << /DisplayDocTitle true >> /Lang (en-GB) \
             {catalog_extra} >>"
        ),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] >>".to_owned(),
        format!(
            "<< /Type /Metadata /Subtype /XML /Length {} >>\nstream\n{PART_2}\nendstream",
            PART_2.len()
        ),
        "<< /Type /StructTreeRoot /K 6 0 R >>".to_owned(),
    ];
    for (index, (kind, extra, children)) in elements.iter().enumerate() {
        let parent = parents[index].map_or(5, object);
        let kids: Vec<String> = children
            .iter()
            .map(|child| format!("{} 0 R", object(*child)))
            .collect();
        // An element whose extra entries state its own `/K` holds those kids instead.
        let kids = if extra.contains("/K ") {
            String::new()
        } else {
            format!("/K [{}]", kids.join(" "))
        };
        objects.push(format!(
            "<< /Type /StructElem /S /{kind} /P {parent} 0 R {kids} {extra} >>"
        ));
    }
    objects.extend(more.iter().map(|object| (*object).to_owned()));
    file_of(&objects)
}

/// The PDF 2.0 namespace, as an element's `/NS`.
const NS_2: &str = "/NS << /NS (http://iso.org/pdf2/ssn) >>";

/// What [`check`] finds of `elements` under part 2's sentences of section 8.2.5, by section.
fn type_breaches(elements: &[(&str, &str, &[usize])], more: &[&str]) -> Vec<&'static str> {
    check(&fixture(elements, "", more), &part_2())
        .into_iter()
        .filter_map(|unmet| match unmet {
            Unmet::TypeRule { section, .. } => Some(section),
            _ => None,
        })
        .collect()
}

/// Section 8.2.5.12: "Conforming files shall use the explicitly numbered heading structure types
/// (H1-Hn) and shall not use the H structure type", read after role mapping; and section
/// 8.2.5.14.1: "The Note standard structure type shall not be present in conforming files".
#[test]
fn part_2_uses_neither_h_nor_note() {
    assert_eq!(
        type_breaches(&[("Document", NS_2, &[1]), ("H1", "", &[])], &[]),
        Vec::<&str>::new()
    );
    assert_eq!(
        type_breaches(&[("Document", NS_2, &[1]), ("H", "", &[])], &[]),
        ["8.2.5.12"]
    );
    assert_eq!(
        type_breaches(&[("Document", NS_2, &[1]), ("Note", "", &[])], &[]),
        ["8.2.5.14.1"]
    );
}

/// Section 8.2.5.14.1: a citation names its `FENote` by `/Ref`, and "The corresponding FENote shall
/// also use the Ref entry to identify all citations that reference it"; Table 3's `NoteType` "shall
/// be one of" `Footnote`, `Endnote` and `None`.
#[test]
fn a_footnote_and_its_citation_name_each_other() {
    let fenote = |extra: &str| format!("{NS_2} {extra}");
    assert_eq!(
        type_breaches(
            &[
                ("Document", NS_2, &[1, 2]),
                ("P", "/Ref [8 0 R]", &[]),
                (
                    "FENote",
                    &fenote("/Ref [7 0 R] /A << /O /FENote /NoteType /Footnote >>"),
                    &[]
                ),
            ],
            &[]
        ),
        Vec::<&str>::new()
    );
    assert_eq!(
        type_breaches(
            &[
                ("Document", NS_2, &[1, 2]),
                ("P", "/Ref [8 0 R]", &[]),
                ("FENote", &fenote(""), &[]),
            ],
            &[]
        ),
        ["8.2.5.14.1"]
    );
    assert_eq!(
        type_breaches(
            &[
                ("Document", NS_2, &[1, 2]),
                ("P", "", &[]),
                ("FENote", &fenote("/Ref [7 0 R]"), &[]),
            ],
            &[]
        ),
        ["8.2.5.14.1"]
    );
    assert_eq!(
        type_breaches(
            &[
                ("Document", NS_2, &[1]),
                (
                    "FENote",
                    &fenote("/A << /O /FENote /NoteType /Sidenote >>"),
                    &[]
                ),
            ],
            &[]
        ),
        ["8.2.5.14.2"]
    );
}

/// Section 8.2.5.8: "Each TOCI in the table of contents shall identify the target of the reference
/// using the Ref entry, either directly on the TOCI structure element itself or on a child
/// structure element contained within".
#[test]
fn a_contents_item_names_its_target() {
    assert_eq!(
        type_breaches(
            &[
                ("Document", NS_2, &[1]),
                ("TOC", "", &[2]),
                ("TOCI", "", &[3]),
                ("Reference", "/Ref [6 0 R]", &[]),
            ],
            &[]
        ),
        Vec::<&str>::new()
    );
    assert_eq!(
        type_breaches(
            &[
                ("Document", NS_2, &[1]),
                ("TOC", "", &[2]),
                ("TOCI", "", &[3]),
                ("P", "", &[]),
            ],
            &[]
        ),
        ["8.2.5.8"]
    );
}

/// Sections 8.2.5.23 and 8.2.5.24: a `Ruby` holds a single `RB` and a single `RT`, or the
/// subsequence `RB`, `RP`, `RT`, `RP`; a `Warichu` the three-element sequence `WP`, `WT`, `WP`.
#[test]
fn ruby_and_warichu_hold_their_sequences() {
    let ruby = |kids: &[&'static str]| {
        let mut elements: Vec<(&str, &str, Vec<usize>)> = vec![
            ("Document", NS_2, vec![1]),
            ("P", "", vec![2]),
            ("Ruby", "", (3..kids.len().saturating_add(3)).collect()),
        ];
        elements.extend(kids.iter().map(|kid| (*kid, "", Vec::new())));
        let elements: Vec<(&str, &str, &[usize])> = elements
            .iter()
            .map(|(kind, extra, children)| (*kind, *extra, children.as_slice()))
            .collect();
        type_breaches(&elements, &[])
    };
    assert_eq!(ruby(&["RB", "RT"]), Vec::<&str>::new());
    assert_eq!(ruby(&["RB", "RP", "RT", "RP"]), Vec::<&str>::new());
    assert_eq!(ruby(&["RB", "RT", "RT"]), ["8.2.5.23"]);
    assert_eq!(ruby(&["RP", "RB", "RT", "RP"]), ["8.2.5.23"]);
    let warichu = |kids: &[&'static str]| {
        let mut elements: Vec<(&str, &str, Vec<usize>)> = vec![
            ("Document", NS_2, vec![1]),
            ("P", "", vec![2]),
            ("Warichu", "", (3..kids.len().saturating_add(3)).collect()),
        ];
        elements.extend(kids.iter().map(|kid| (*kid, "", Vec::new())));
        let elements: Vec<(&str, &str, &[usize])> = elements
            .iter()
            .map(|(kind, extra, children)| (*kind, *extra, children.as_slice()))
            .collect();
        type_breaches(&elements, &[])
    };
    assert_eq!(warichu(&["WP", "WT", "WP"]), Vec::<&str>::new());
    assert_eq!(warichu(&["WT", "WP"]), ["8.2.5.24"]);
}

/// Section 8.2.5.25: a list whose items hold `Lbl` states a `ListNumbering` other than `None`
/// (ISO 32000-2 Table 382's default), and an `LI`'s real content stands in `Lbl` or `LBody`.
#[test]
fn a_labelled_list_states_its_numbering() {
    let list = |attributes: &str, item_extra: &str| {
        type_breaches(
            &[
                ("Document", NS_2, &[1]),
                ("L", attributes, &[2]),
                ("LI", item_extra, &[3, 4]),
                ("Lbl", "", &[]),
                ("LBody", "", &[]),
            ],
            &[],
        )
    };
    assert_eq!(
        list("/A << /O /List /ListNumbering /Decimal >>", ""),
        Vec::<&str>::new()
    );
    assert_eq!(list("", ""), ["8.2.5.25"]);
    assert_eq!(
        list("/A << /O /List /ListNumbering /None >>", ""),
        ["8.2.5.25"]
    );
    // An `LI` whose kid is a marked-content sequence.
    assert_eq!(
        list(
            "/A << /O /List /ListNumbering /Decimal >>",
            "/K [0] /Pg 3 0 R"
        ),
        ["8.2.5.25"]
    );
}

/// Section 8.2.5.27: a caption is the first or the last child of the element it captions.
#[test]
fn a_caption_stands_first_or_last() {
    let table = |kids: &[usize]| {
        type_breaches(
            &[
                ("Document", NS_2, &[1]),
                ("Table", "", kids),
                ("TR", "", &[]),
                ("Caption", "", &[]),
                ("TR", "", &[]),
            ],
            &[],
        )
    };
    assert_eq!(table(&[3, 2, 4]), Vec::<&str>::new());
    assert_eq!(table(&[2, 4, 3]), Vec::<&str>::new());
    assert_eq!(table(&[2, 3, 4]), ["8.2.5.27"]);
}

/// Section 8.2.5.29.1: "The math structure type … shall occur only as a child of a Formula
/// structure element", and a `MathML` associated file "shall include an AFRelationship entry with
/// the value of Supplement".
#[test]
fn math_stands_in_a_formula() {
    const MATHML: &str = "/NS << /NS (http://www.w3.org/1998/Math/MathML) >>";
    let math = |parent: &'static str| {
        type_breaches(
            &[
                ("Document", NS_2, &[1]),
                ("P", "", &[2]),
                (parent, "/Alt (x)", &[3]),
                ("math", MATHML, &[]),
            ],
            &[],
        )
    };
    assert_eq!(math("Formula"), Vec::<&str>::new());
    assert_eq!(math("Span"), ["8.2.5.29.1"]);
    // A type of another namespace that its role map takes to `math` is `math`.
    let mapped = "/NS << /NS (http://example.com/ns) /RoleMapNS << /Math [/math << /NS \
                  (http://www.w3.org/1998/Math/MathML) >>] >> >>";
    assert_eq!(
        type_breaches(
            &[
                ("Document", NS_2, &[1]),
                ("P", "", &[2]),
                ("Math", mapped, &[])
            ],
            &[],
        ),
        ["8.2.5.29.1"]
    );
    let associated = |relationship: &str| {
        type_breaches(
            &[
                ("Document", NS_2, &[1]),
                ("P", "", &[2]),
                (
                    "Formula",
                    &format!(
                        "/Alt (x) /AF [<< /Type /Filespec /F (x.mml) /UF (x.mml) /EF << /F 9 0 \
                         R >> {relationship} >>]"
                    ),
                    &[],
                ),
            ],
            &[
                "<< /Type /EmbeddedFile /Subtype /application#2Fmathml+xml /Length 0 >>\nstream\n\nendstream",
            ],
        )
    };
    assert_eq!(
        associated("/AFRelationship /Supplement"),
        Vec::<&str>::new()
    );
    assert_eq!(associated("/AFRelationship /Data"), ["8.2.5.29.1"]);
}

/// Section 8.2.5.20: "Link annotations that target different locations shall be in separate Link
/// or Reference structure elements".
#[test]
fn one_link_element_holds_one_target() {
    let link = |second: &str| {
        type_breaches(
            &[
                ("Document", NS_2, &[1]),
                ("P", "", &[2]),
                (
                    "Link",
                    "/K [<< /Type /OBJR /Obj 9 0 R /Pg 3 0 R >> << /Type /OBJR /Obj 10 0 R /Pg 3 \
                     0 R >>]",
                    &[],
                ),
            ],
            &[
                "<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /A << /S /URI /URI \
                 (https://example.org/) >> >>",
                second,
            ],
        )
    };
    assert_eq!(
        link(
            "<< /Type /Annot /Subtype /Link /Rect [0 20 10 30] /A << /S /URI /URI \
             (https://example.org/) >> >>"
        ),
        Vec::<&str>::new()
    );
    assert_eq!(
        link(
            "<< /Type /Annot /Subtype /Link /Rect [0 20 10 30] /A << /S /URI /URI \
             (https://example.com/) >> >>"
        ),
        ["8.2.5.20"]
    );
}

/// Part 1 section 7.9: "Each note tag shall have a unique entry in the ID key".
#[test]
fn part_1_s_notes_state_unique_ids() {
    let notes = |first: &str, second: &str| {
        check(
            &structured_with(
                &[
                    ("Document", "", &[1, 2]),
                    ("Note", first, &[]),
                    ("Note", second, &[]),
                ],
                "",
            ),
            &part_1(),
        )
        .into_iter()
        .filter_map(|unmet| match unmet {
            Unmet::TypeRule { breach, .. } => Some(breach),
            _ => None,
        })
        .collect::<Vec<_>>()
    };
    assert_eq!(notes("/ID (n1)", "/ID (n2)"), Vec::<&str>::new());
    assert_eq!(
        notes("/ID (n1)", "/ID (n1)"),
        ["states an ID another Note states"]
    );
    assert_eq!(notes("/ID (n1)", ""), ["states no ID"]);
}

/// Part 1 section 7.10 and part 2 section 8.7: with a `/Configs` entry holding a configuration,
/// every configuration states a non-empty `/Name`; and none states `/AS`.
#[test]
fn optional_content_configurations_are_named_and_state_no_as() {
    let breaches = |properties: &str, claim: &Claim| {
        check(
            &tagged(
                PART_2,
                &format!("/OCProperties << /OCGs [] {properties} >> "),
            ),
            claim,
        )
        .into_iter()
        .filter_map(|unmet| match unmet {
            Unmet::OptionalContent { breach, .. } => Some(breach),
            _ => None,
        })
        .collect::<Vec<_>>()
    };
    for claim in [part_1(), part_2()] {
        assert_eq!(breaches("/D << >>", &claim), Vec::<&str>::new());
        assert_eq!(
            breaches("/D << /Name (A) >> /Configs [<< /Name (B) >>]", &claim),
            Vec::<&str>::new()
        );
        assert_eq!(
            breaches("/D << >> /Configs [<< /Name (B) >>]", &claim),
            ["states no non-empty /Name beside a /Configs entry"]
        );
        assert_eq!(breaches("/D << /AS [] >>", &claim), ["states /AS"]);
    }
}

/// Part 2 section 8.8: "All destinations … whose target lies within the same document shall be
/// structure destinations", which §12.3.2.3 gives as a destination array whose first entry is a
/// structure element, and Table 202 carries in a go-to action's `/SD`.
#[test]
fn a_destination_in_the_document_is_a_structure_destination() {
    let places = |catalog_extra: &str| {
        check(
            &fixture(&[("Document", NS_2, &[])], catalog_extra, &[]),
            &part_2(),
        )
        .into_iter()
        .filter_map(|unmet| match unmet {
            Unmet::Destination { place } => Some(place),
            _ => None,
        })
        .collect::<Vec<_>>()
    };
    assert_eq!(places("/OpenAction [3 0 R /Fit]"), ["the open action"]);
    assert_eq!(
        places("/OpenAction << /S /GoTo /D [3 0 R /Fit] >>"),
        ["the open action"]
    );
    assert_eq!(
        places("/OpenAction << /S /GoTo /D [3 0 R /Fit] /SD [6 0 R /Fit] >>"),
        Vec::<&str>::new()
    );
    assert_eq!(
        places("/OpenAction << /S /URI /URI (https://example.org/) >>"),
        Vec::<&str>::new()
    );
}

/// ADR 4865: part 1 section 7.3 — "Figure tags shall include an alternative representation or
/// replacement text that represents the contents marked with the Figure tag" — is not met by an
/// empty `/Alt`, which represents nothing; an empty `/ActualText` stays §14.9.4's replacement by
/// nothing (ADR 4688). Part 2 section 8.2.5.28.2 asks for "an alternate description (Alt
/// property)", which an empty one is.
#[test]
fn a_part_1_figure_s_empty_alt_represents_nothing() {
    let figure =
        |entries: &str| {
            let content = "/P <</MCID 0>> BDC EMC";
            file_of(&[
            "<< /Type /Catalog /Pages 2 0 R /Metadata 4 0 R /StructTreeRoot 5 0 R /MarkInfo << \
             /Marked true >> /ViewerPreferences << /DisplayDocTitle true >> /Lang (en-GB) >>"
                .to_owned(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /StructParents 0 /Contents 8 0 \
             R >>"
                .to_owned(),
            format!(
                "<< /Type /Metadata /Subtype /XML /Length {} >>\nstream\n{PART_1}\nendstream",
                PART_1.len()
            ),
            "<< /Type /StructTreeRoot /K 6 0 R /ParentTree 7 0 R /ParentTreeNextKey 1 >>"
                .to_owned(),
            "<< /Type /StructElem /S /Document /P 5 0 R /K [9 0 R] >>".to_owned(),
            "<< /Nums [0 [9 0 R]] >>".to_owned(),
            format!("<< /Length {} >>\nstream\n{content}\nendstream", content.len()),
            format!("<< /Type /StructElem /S /Figure /P 6 0 R /Pg 3 0 R /K 0 {entries} >>"),
        ])
        };
    let undescribed = Unmet::Undescribed {
        part: 1,
        element: "Figure",
    };
    assert_eq!(unmet_in(&figure("/Alt ()")), vec![undescribed.clone()]);
    assert_eq!(unmet_in(&figure("/Alt <FEFF>")), vec![undescribed.clone()]);
    assert_eq!(unmet_in(&figure("/Alt (A chart)")), Vec::new());
    assert_eq!(unmet_in(&figure("/Alt () /ActualText ()")), Vec::new());
    let under_part_2 = check(&figure("/Alt ()"), &part_2());
    assert!(
        !under_part_2
            .iter()
            .any(|unmet| matches!(unmet, Unmet::Undescribed { .. })),
        "{under_part_2:?}"
    );
}

/// A part 1 page painting `painted` from its content, the form object 10 holding one
/// marked-content sequence of its own, `P` element 11's, through parent tree key 1 where it
/// states `/StructParents 1` (§14.7.5.2's second way, ISO 32000-2 Example 5).
fn painting_a_form(content: &str, form_entries: &str) -> Document {
    let form_content = "/P <</MCID 0>> BDC 0 0 10 10 re f EMC";
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R /Metadata 4 0 R /StructTreeRoot 5 0 R /MarkInfo << \
         /Marked true >> /ViewerPreferences << /DisplayDocTitle true >> /Lang (en-GB) >>"
            .to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /StructParents 0 /Contents 8 0 R \
         /Resources << /XObject << /Fm0 10 0 R >> >> >>"
            .to_owned(),
        format!(
            "<< /Type /Metadata /Subtype /XML /Length {} >>\nstream\n{PART_1}\nendstream",
            PART_1.len()
        ),
        "<< /Type /StructTreeRoot /K 6 0 R /ParentTree 7 0 R /ParentTreeNextKey 2 >>".to_owned(),
        "<< /Type /StructElem /S /Document /P 5 0 R /K [9 0 R 11 0 R] >>".to_owned(),
        "<< /Nums [0 [9 0 R] 1 [11 0 R]] >>".to_owned(),
        format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len()
        ),
        "<< /Type /StructElem /S /P /P 6 0 R /Pg 3 0 R /K 0 >>".to_owned(),
        format!(
            "<< /Type /XObject /Subtype /Form /BBox [0 0 10 10] {form_entries} /Length {} \
             >>\nstream\n{form_content}\nendstream",
            form_content.len()
        ),
        "<< /Type /StructElem /S /P /P 6 0 R /Pg 3 0 R /K << /Type /MCR /Stm 10 0 R /MCID 0 >> >>"
            .to_owned(),
    ];
    file_of(&objects)
}

/// ADR 4863: part 1 section 7.20 — "Reference XObjects … shall not be used", and a form's content
/// incorporated as ISO 32000-2 §14.7.5.2 says: a form holding content items of its own is painted
/// by one `Do`, and that `Do` is part of no content item.
#[test]
fn a_form_holding_content_items_is_painted_once_and_outside_one() {
    let once = painting_a_form("/P <</MCID 0>> BDC EMC /Fm0 Do", "/StructParents 1");
    assert_eq!(unmet_in(&once), Vec::new());
    let twice = painting_a_form(
        "/P <</MCID 0>> BDC EMC /Fm0 Do q 1 0 0 1 20 20 cm /Fm0 Do Q",
        "/StructParents 1",
    );
    assert_eq!(
        unmet_in(&twice),
        vec![Unmet::FormIncorporation {
            part: 1,
            form: "10 0 R".to_owned(),
            breach: FormBreach::PaintedMoreThanOnce(2),
        }]
    );
    let inside = painting_a_form("/P <</MCID 0>> BDC /Fm0 Do EMC", "/StructParents 1");
    assert!(
        unmet_in(&inside).contains(&Unmet::FormIncorporation {
            part: 1,
            form: "10 0 R".to_owned(),
            breach: FormBreach::DoInContentItem,
        }),
        "{:?}",
        unmet_in(&inside)
    );
    let reference = painting_a_form(
        "/P <</MCID 0>> BDC EMC /Fm0 Do",
        "/StructParents 1 /Ref << /F (other.pdf) /Page 0 >>",
    );
    assert_eq!(
        unmet_in(&reference),
        vec![Unmet::ReferenceXObject {
            form: "10 0 R".to_owned()
        }]
    );
}

/// A part 1 file whose interactive form dictionary's XFA resource is the array of §K.2 holding a
/// `config` packet `config`.
fn with_xfa(config: &str) -> Document {
    let template = "<template xmlns=\"http://www.xfa.org/schema/xfa-template/3.3/\"/>";
    part_1_drawing_with(
        "/AcroForm << /Fields [] /XFA [(config) 10 0 R (template) 11 0 R] >> ",
        "/P <</MCID 0>> BDC EMC",
        "",
        &[
            &format!(
                "<< /Length {} >>\nstream\n{config}\nendstream",
                config.len()
            ),
            &format!(
                "<< /Length {} >>\nstream\n{template}\nendstream",
                template.len()
            ),
        ],
    )
}

/// ADR 4862: part 1 section 7.15 — "Dynamic XFA forms shall not be used", a form being dynamic
/// where its `dynamicRender` element, under `config`, `acrobat` and `acrobat7`, is "required" —
/// and part 2 section 8.10.1: "XFA forms (see ISO 32000-2:2020, Annex K) shall not be present."
#[test]
fn part_1_refuses_dynamic_xfa_and_part_2_any_xfa() {
    let config = |value: &str| {
        format!(
            "<config xmlns=\"http://www.xfa.org/schema/xci/3.0/\"><acrobat><acrobat7>\
             <dynamicRender>{value}</dynamicRender></acrobat7></acrobat></config>"
        )
    };
    let dynamic = with_xfa(&config("required"));
    assert_eq!(unmet_in(&dynamic), vec![Unmet::DynamicXfa]);
    let static_form = with_xfa(&config("forbidden"));
    assert_eq!(unmet_in(&static_form), Vec::new());
    assert!(check(&static_form, &part_2()).contains(&Unmet::XfaPresent));
    assert!(!check(&conforming_part_1(), &part_2()).contains(&Unmet::XfaPresent));
}

/// ADR 4862: part 2 section 8.10.1 — "A Form structure element shall enclose at most one widget
/// annotation."
#[test]
fn a_part_2_form_element_encloses_one_widget() {
    let form = |references: &str| {
        let widget = |at: u32, key: u32| {
            format!(
                "<< /Type /Annot /Subtype /Widget /Rect [10 {at} 50 {}] /P 3 0 R /StructParent \
                 {key} /FT /Tx /T (f{at}) /TU (A field) >>",
                at.saturating_add(20),
            )
        };
        file_of(&[
            "<< /Type /Catalog /Pages 2 0 R /Metadata 4 0 R /StructTreeRoot 5 0 R /MarkInfo << \
             /Marked true >> /ViewerPreferences << /DisplayDocTitle true >> /Lang (en-GB) \
             /AcroForm << /Fields [8 0 R 9 0 R] >> >>"
                .to_owned(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Annots [8 0 R 9 0 R] /Tabs /S \
             >>"
            .to_owned(),
            format!(
                "<< /Type /Metadata /Subtype /XML /Length {} >>\nstream\n{PART_2}\nendstream",
                PART_2.len()
            ),
            "<< /Type /StructTreeRoot /K 6 0 R >>".to_owned(),
            "<< /Type /StructElem /S /Document /P 5 0 R /K [7 0 R] >>".to_owned(),
            format!("<< /Type /StructElem /S /Form /P 6 0 R /Pg 3 0 R /K [{references}] >>"),
            widget(30, 1),
            widget(60, 2),
        ])
    };
    let two = form("<< /Type /OBJR /Obj 8 0 R >> << /Type /OBJR /Obj 9 0 R >>");
    assert!(check(&two, &part_2()).contains(&Unmet::FormWidgets(2)));
    let one = form("<< /Type /OBJR /Obj 8 0 R >>");
    assert!(
        !check(&one, &part_2())
            .iter()
            .any(|unmet| matches!(unmet, Unmet::FormWidgets(_)))
    );
}

/// RC4 (ARC4), the cipher §7.6.3's revision 2 handler uses, written out so that a test can state
/// its own encryption dictionary.
fn rc4(key: &[u8], data: &[u8]) -> Vec<u8> {
    let mut state: Vec<u8> = (0..=255).collect();
    let mut j: u8 = 0;
    for (i, byte) in (0..256).zip(key.iter().cycle()) {
        j = j.wrapping_add(state[i]).wrapping_add(*byte);
        state.swap(i, usize::from(j));
    }
    let (mut i, mut j) = (0u8, 0u8);
    data.iter()
        .map(|byte| {
            i = i.wrapping_add(1);
            j = j.wrapping_add(state[usize::from(i)]);
            state.swap(usize::from(i), usize::from(j));
            let at = state[usize::from(i)].wrapping_add(state[usize::from(j)]);
            byte ^ state[usize::from(at)]
        })
        .collect()
}

/// A file with no metadata, strings or streams, encrypted by §7.6.4's standard handler at
/// revision 2 under empty passwords, its `/P` being `permissions`: Algorithm 3's `/O`, Algorithm
/// 2's key and Algorithm 4's `/U`.
fn encrypted(permissions: i32) -> Document {
    use md5::Digest as _;
    use std::fmt::Write as _;
    const PADDING: [u8; 32] = [
        0x28, 0xBF, 0x4E, 0x5E, 0x4E, 0x75, 0x8A, 0x41, 0x64, 0x00, 0x4E, 0x56, 0xFF, 0xFA, 0x01,
        0x08, 0x2E, 0x2E, 0x00, 0xB6, 0xD0, 0x68, 0x3E, 0x80, 0x2F, 0x0C, 0xA9, 0xFE, 0x64, 0x53,
        0x69, 0x7A,
    ];
    let identifier = [0u8; 16];
    let owner_key = md5::Md5::digest(PADDING);
    let owner = rc4(&owner_key[..5], &PADDING);
    let mut hasher = md5::Md5::new();
    hasher.update(PADDING);
    hasher.update(&owner);
    hasher.update(permissions.to_le_bytes());
    hasher.update(identifier);
    let key = hasher.finalize();
    let user = rc4(&key[..5], &PADDING);
    let hex = |bytes: &[u8]| {
        bytes.iter().fold(String::new(), |mut out, byte| {
            let _ = write!(out, "{byte:02X}");
            out
        })
    };
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R /StructTreeRoot 4 0 R /MarkInfo << /Marked true >> \
         /ViewerPreferences << /DisplayDocTitle true >> >>"
            .to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] >>".to_owned(),
        "<< /Type /StructTreeRoot >>".to_owned(),
        format!(
            "<< /Filter /Standard /V 1 /R 2 /O <{}> /U <{}> /P {permissions} >>",
            hex(&owner),
            hex(&user)
        ),
    ];
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        let _ = write!(out, "{} 0 obj\n{body}\nendobj\n", index.saturating_add(1));
    }
    let xref_at = out.len();
    let _ = write!(out, "xref\n0 6\n0000000000 65535 f \n");
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size 6 /Root 1 0 R /Encrypt 5 0 R /ID [<{0}> <{0}>] >>\nstartxref\n\
         {xref_at}\n%%EOF\n",
        hex(&identifier)
    );
    Document::open(out.into_bytes()).expect("opens under the empty user password")
}

/// ADR 4864: part 1 section 7.16 — "An encrypted conforming file shall contain a P key in its
/// encryption dictionary (ISO 32000-1:2008, 7.6.3.2, Table 21). The 10th bit position of the P key
/// shall be true." -0xF40 (-3904) is a `/P` with bit 10 clear; setting it adds 0x200.
#[test]
fn an_encrypted_part_1_file_permits_extraction_for_accessibility() {
    let claim = part_1();
    let withheld = encrypted(-0xF40);
    assert!(withheld.permissions().is_some(), "the file is encrypted");
    assert!(check(&withheld, &claim).contains(&Unmet::AccessibilityPermission));
    let granted = encrypted(-0xF40 | 0x200);
    assert!(!check(&granted, &claim).contains(&Unmet::AccessibilityPermission));
    assert!(!check(&granted, &part_2()).contains(&Unmet::AccessibilityPermission));
}

/// Type 1's `eexec` and charstring encryption (Adobe's Type 1 Font Format, section 7.1).
fn type1_encrypt(plain: &[u8], mut r: u16) -> Vec<u8> {
    plain
        .iter()
        .map(|&byte| {
            let cipher = byte ^ r.to_be_bytes()[0];
            r = u16::from(cipher)
                .wrapping_add(r)
                .wrapping_mul(52845)
                .wrapping_add(22719);
            cipher
        })
        .collect()
}

/// A bare Type 1 program holding `.notdef` and each of `names`, every glyph `0 500 hsbw
/// endchar`, in the PFA shape, hex-encoded for an `ASCIIHexDecode` stream.
fn type1_program_hex(names: &[&str]) -> String {
    use std::fmt::Write as _;
    let mut charstring = vec![0_u8; 4];
    charstring.extend_from_slice(&[139, 248, 136, 13, 14]);
    let charstring = type1_encrypt(&charstring, 4330);
    let mut private = b"dup /Private 8 dict dup begin\n\
        /RD{string currentfile exch readstring pop}executeonly def\n\
        /ND{noaccess def}executeonly def\n\
        /NP{noaccess put}executeonly def\n\
        /lenIV 4 def\n/Subrs 0 array\n"
        .to_vec();
    let glyphs: Vec<&str> = std::iter::once(".notdef")
        .chain(names.iter().copied())
        .collect();
    private.extend_from_slice(
        format!("2 index /CharStrings {} dict dup begin\n", glyphs.len()).as_bytes(),
    );
    for name in glyphs {
        private.extend_from_slice(format!("/{name} {} RD ", charstring.len()).as_bytes());
        private.extend_from_slice(&charstring);
        private.extend_from_slice(b" ND\n");
    }
    private.extend_from_slice(b"end\nend\nmark currentfile closefile\n");
    let mut plain = b"\xff\xff\xff\xff".to_vec();
    plain.extend_from_slice(&private);
    let mut data = b"%!PS-AdobeFont-1.0: Fixture 001\n/FontName /Fixture def\n\
        /FontMatrix [0.001 0 0 0.001 0 0] readonly def\n/Encoding StandardEncoding def\n\
        currentfile eexec\n"
        .to_vec();
    data.extend_from_slice(&type1_encrypt(&plain, 55665));
    let mut hex = data.iter().fold(String::new(), |mut hex, byte| {
        let _ = write!(hex, "{byte:02X}");
        hex
    });
    hex.push('>');
    hex
}

/// ADR 5949: part 1 section 7.21.4.2's second note makes ISO 32000-1:2008 9.8's statements
/// normative, and Table 122 defines a `/CharSet` as listing the character names defined in the
/// subset. One naming `/c`, which the program does not define, breaches it as one omitting `/b`
/// does; one naming exactly the program's glyphs does not.
#[test]
fn a_charset_naming_a_glyph_the_program_lacks_is_unmet() {
    let hex = type1_program_hex(&["a", "b"]);
    let charset_rules = |charset: &str| {
        let font = "<< /Type /Font /Subtype /Type1 /BaseFont /Fixture /FirstChar 97 /LastChar 98 \
                    /Widths [500 500] /FontDescriptor 11 0 R >>";
        let descriptor = format!(
            "<< /Type /FontDescriptor /FontName /Fixture /Flags 32 /FontBBox [0 0 1 1] \
             /ItalicAngle 0 /Ascent 1 /Descent 0 /CapHeight 1 /StemV 1 /CharSet ({charset}) \
             /FontFile 12 0 R >>"
        );
        let program = format!(
            "<< /Filter /ASCIIHexDecode /Length {} >>\nstream\n{hex}\nendstream",
            hex.len()
        );
        let document = part_1_drawing(
            "/P <</MCID 0>> BDC BT /F1 12 Tf (ab) Tj ET EMC",
            "/Font << /F1 10 0 R >>",
            &[font, &descriptor, &program],
        );
        let claim = Claim::of(&document).expect("a claim");
        font_rules_shown(&document, &claim)
            .into_iter()
            .filter(|rule| matches!(rule, FontRule::CharSet(_)))
            .collect::<Vec<_>>()
    };
    assert_eq!(charset_rules("/a/b"), Vec::new());
    assert_eq!(
        charset_rules("/a/b/c"),
        vec![FontRule::CharSet("c".to_owned())]
    );
    assert_eq!(charset_rules("/a"), vec![FontRule::CharSet("b".to_owned())]);
}

/// A one-page document whose tree is `elements` from object 9 on, whose page content belongs to
/// object 9 and whose root lists `namespaces`; object 8 is a note not yet filed.
fn a_note_beside(namespaces: &str, elements: &[&str]) -> Document {
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R /StructTreeRoot 5 0 R /MarkInfo << /Marked true >> >>"
            .to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /StructParents 0 /Annots [8 0 R] >>"
            .to_owned(),
        "<< /Type /Namespace /NS (http://example.com/ns) /RoleMapNS << /para [/P 7 0 R] /block \
         [/Div 7 0 R] >> >>"
            .to_owned(),
        format!(
            "<< /Type /StructTreeRoot /K [10 0 R] /ParentTree 6 0 R /ParentTreeNextKey 1 \
             {namespaces} >>"
        ),
        "<< /Nums [0 [9 0 R]] >>".to_owned(),
        "<< /Type /Namespace /NS (http://iso.org/pdf2/ssn) >>".to_owned(),
        "<< /Type /Annot /Subtype /Text /Rect [0 0 10 10] /Contents (note) >>".to_owned(),
    ];
    objects.extend(elements.iter().map(|element| (*element).to_owned()));
    file_of(&objects)
}

/// `document` with object 8 filed, written as an update and read again.
fn with_the_note_filed(document: &Document) -> Document {
    let id = |number| ObjectId {
        number,
        generation: 0,
    };
    let mut replacements = BTreeMap::new();
    let mut next = 40;
    super::filing::file_annotation(document, &mut replacements, &mut next, id(3), id(8), None)
        .expect("it files");
    let bytes = pdf_syntax::write::incremental_update(document, &replacements)
        .expect("the update is written");
    Document::open(bytes).expect("what was written opens")
}

/// The new element's parent, its standard type and the root's count of `/Namespaces`: the filing
/// gives the element object 40.
fn the_filed_element(
    saved: &Document,
) -> (
    Option<ObjectId>,
    Option<crate::structure::StandardType>,
    usize,
) {
    let element = saved.get(ObjectId {
        number: 40,
        generation: 0,
    });
    let element = element.as_dict().expect("the element is written");
    let tree = crate::structure::Tree::of(saved).expect("a tree");
    let root = saved.get(ObjectId {
        number: 5,
        generation: 0,
    });
    let namespaces = saved
        .get_key(root.as_dict().expect("the root"), "Namespaces")
        .as_array()
        .map_or(0, <[Object]>::len);
    (
        element.get("P").and_then(Object::as_reference),
        tree.standard_role(saved, element),
        namespaces,
    )
}

/// ADR 9696, ISO 32000-2 §14.8.6.2: "all structure elements shall be in at least one of the
/// standard structure namespaces or in a namespace identified in 14.8.6.3". The page's content is
/// tagged in the producer's own namespace, whose role map says nothing of `Annot`, so the note's
/// element is in PDF 2.0's — through the dictionary the root lists, or one the update adds.
#[test]
fn a_note_in_a_producer_s_own_tag_set_is_a_standard_annotation() {
    let elements = [
        "<< /Type /StructElem /S /para /NS 4 0 R /P 11 0 R /Pg 3 0 R /K 0 >>",
        "<< /Type /StructElem /S /Document /NS 7 0 R /P 5 0 R /K [11 0 R] >>",
        "<< /Type /StructElem /S /block /NS 4 0 R /P 10 0 R /K [9 0 R] >>",
    ];
    for (listed, count) in [
        ("/Namespaces [4 0 R 7 0 R]", 2),
        ("/Namespaces [4 0 R]", 2),
        ("", 1),
    ] {
        let saved = with_the_note_filed(&a_note_beside(listed, &elements));
        assert_eq!(
            the_filed_element(&saved),
            (
                Some(ObjectId {
                    number: 11,
                    generation: 0
                }),
                Some(crate::structure::StandardType::Annotation),
                count
            ),
            "{listed}"
        );
        assert!(
            !check(&saved, &part_2())
                .iter()
                .any(|unmet| matches!(unmet, Unmet::StructureType { .. })),
            "{listed}"
        );
    }
}

/// ADR 9696: a parent in a standard namespace is followed as it is, and nothing is added to the
/// root: one stating PDF 2.0's by its own dictionary, and one stating none.
#[test]
fn a_note_beside_a_standard_element_takes_its_namespace() {
    for namespace in ["/NS 7 0 R", ""] {
        let elements = [
            format!("<< /Type /StructElem /S /P {namespace} /P 10 0 R /Pg 3 0 R /K 0 >>"),
            format!("<< /Type /StructElem /S /Document {namespace} /P 5 0 R /K [9 0 R] >>"),
        ];
        let elements: Vec<&str> = elements.iter().map(String::as_str).collect();
        let saved = with_the_note_filed(&a_note_beside("/Namespaces [7 0 R]", &elements));
        let (parent, kind, count) = the_filed_element(&saved);
        assert_eq!(parent.map(|parent| parent.number), Some(10));
        assert_eq!(
            (kind, count),
            (Some(crate::structure::StandardType::Annotation), 1)
        );
    }
}

/// ADR 9696: §14.8.6.3's `MathML` names no `Annot`, so a note on a formula is filed in the
/// `Formula` around the `math`, beside the `math` rather than in one of its rows.
#[test]
fn a_note_on_a_formula_is_filed_outside_its_mathml() {
    let saved = with_the_note_filed(&a_note_beside(
        "/Namespaces [7 0 R 13 0 R]",
        &[
            "<< /Type /StructElem /S /mi /NS 13 0 R /P 11 0 R /Pg 3 0 R /K 0 >>",
            "<< /Type /StructElem /S /Document /NS 7 0 R /P 5 0 R /K [12 0 R] >>",
            "<< /Type /StructElem /S /math /NS 13 0 R /P 12 0 R /K [9 0 R] >>",
            "<< /Type /StructElem /S /Formula /NS 7 0 R /P 10 0 R /K [11 0 R] >>",
            "<< /Type /Namespace /NS (http://www.w3.org/1998/Math/MathML) >>",
        ],
    ));
    let (parent, kind, count) = the_filed_element(&saved);
    assert_eq!(parent.map(|parent| parent.number), Some(12));
    assert_eq!(
        (kind, count),
        (Some(crate::structure::StandardType::Annotation), 2)
    );
}
