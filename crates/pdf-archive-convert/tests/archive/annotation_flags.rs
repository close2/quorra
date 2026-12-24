//! Table 167's screen and paper flags are independent answers inside one document.
use super::{
    Conforming, Decision, Flavour, Level, Limits, Target, Verdict, an_annotation_stating,
    conversion, convert_with_plan, decision, holds, plan_from, stream,
};
use pdf_archive_convert::{Configuration, RemedyKind, Rewrite};
use pdf_syntax::{Document, Object};

const SITE: &str = "annotations/printable-and-visible";
const SHAPES: &str = r#"
[site."annotations/printable-and-visible"]
remedy = "stop"
[site."annotations/printable-and-visible".shape."hidden-at-rest"]
remedy = "discard"
[site."annotations/printable-and-visible".shape."visible-nonprinting"]
remedy = "preserve"
"#;

fn mixed(target: Target) -> Vec<u8> {
    let marks = b"0 0 1 rg 0 0 20 20 re f\n";
    let base = if matches!(target, Target::Two(_)) {
        Conforming::part_two()
    } else {
        Conforming::default()
    };
    Conforming {
        page: "/Annots [6 0 R 7 0 R 8 0 R 9 0 R]".to_owned(),
        objects: [(0, 0, 20), (2, 30, 50), (32, 60, 80), (4, 90, 110)].into_iter().map(|(flags, left, right)| format!(
            "<< /Type /Annot /Subtype /Square /Rect [{left} 20 {right} 40] /F {flags} /AP << /N 10 0 R >> >>")).collect(),
        binary_objects: vec![stream("/Type /XObject /Subtype /Form /BBox [0 0 20 20] /Resources << >>", marks)],
        ..base
    }.build()
}

#[test]
fn shapes_keep_visible_marks_and_remove_hidden_ones_in_the_same_document() {
    // PDF/A §6.3.2 and Table 167: 0 is visible but nonprinting, 2/32 hide, 4 already conforms.
    for target in [Target::Two(Level::B), Target::Four(Flavour::Plain)] {
        let source = mixed(target);
        let plan = plan_from(SHAPES, target);
        let (report, output) = convert_with_plan(&source, &plan);
        let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
        assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
        assert!(matches!(
            decision(&report, SITE),
            Decision::Configured {
                rewrite: Rewrite::AnnotationFlagsByShape,
                ..
            }
        ));
        let converted = conversion(&report);
        assert_eq!(
            converted
                .removed_annotations
                .iter()
                .map(|row| row.flags)
                .collect::<Vec<_>>(),
            vec![Some(2), Some(32)]
        );
        assert_eq!(
            converted
                .shown_annotations
                .iter()
                .map(|row| (row.stated, row.written))
                .collect::<Vec<_>>(),
            vec![(0, 4)]
        );
        let document = Document::open_with_limits(output, Limits::DEFAULT).expect("output");
        let page = pdf_model::Pages::new(&document).get(0).expect("page");
        let annotations = document.get_key(&page.dict, "Annots");
        let annotations = annotations.as_array().expect("kept annotations");
        assert_eq!(annotations.len(), 2);
        for annotation in annotations {
            let annotation = document.resolve(annotation);
            let dict = annotation.as_dict().expect("annotation");
            assert_eq!(document.get_key(dict, "F"), Object::Integer(4));
            let appearance = document.get_key(dict, "AP");
            let normal = document.get_key(appearance.as_dict().expect("AP"), "N");
            assert_eq!(
                document
                    .decoded_stream_data(normal.as_stream().expect("normal"))
                    .expect("decoded")
                    .as_ref(),
                b"0 0 1 rg 0 0 20 20 re f\n"
            );
        }
    }
}

#[test]
fn shapes_refuse_ambiguous_flags_even_if_global_removal_is_authorised() {
    // 256 is hidden-on-hover, which these shapes do not name; -1 sets every bit and is no set of
    // flags Table 167 defines.
    for flags in [256, -1] {
        let source = an_annotation_stating(&flags.to_string(), "<< /N 7 0 R >>");
        let mut plan = plan_from(SHAPES, Target::Four(Flavour::Plain));
        plan.authorised.hidden_annotation = true;
        let (report, output) = convert_with_plan(&source, &plan);
        assert!(output.is_none());
        assert!(matches!(decision(&report, SITE), Decision::Refused(_)));
    }
}

#[test]
fn shape_configuration_preserves_unqualified_policy_and_order() {
    let target = Target::Four(Flavour::Plain);
    let plain = Configuration::read(
        &format!("[site.\"{SITE}\"]\nremedy = \"discard\"\n"),
        target,
    )
    .expect("plain");
    assert!(plain.annotation_flags.is_none());
    assert!(plain.authorisations(target).hidden_annotation);
    let first = Configuration::read(SHAPES, target).expect("shapes");
    assert!(!first.authorisations(target).hidden_annotation);
    let reverse = SHAPES
        .split("[site.")
        .skip(1)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .fold(String::new(), |mut text, block| {
            text.push_str("[site.");
            text.push_str(block);
            text
        });
    assert_eq!(
        first.annotation_flags,
        Configuration::read(&reverse, target)
            .expect("reordered")
            .annotation_flags
    );
    let answers = first.annotation_flags.expect("per-object answers");
    assert_eq!(answers.hidden, RemedyKind::Discard);
    assert_eq!(answers.visible, RemedyKind::Preserve);
    let shipped = pdf_archive_convert::profiles::Contribution::read(
        include_str!("../../../../doc/profiles/as-shown.toml"),
        target,
    )
    .expect("shipped");
    // The shipped profile names the third and the fourth shape as well (A2551, ADR 8677; A2683,
    // ADR 9848).
    assert_eq!((answers.hover, answers.on_screen), (None, None));
    assert_eq!(
        shipped.annotation_flags,
        Some(pdf_archive_convert::AnnotationFlagAnswers {
            hover: Some(RemedyKind::Preserve),
            on_screen: Some(RemedyKind::Preserve),
            ..answers
        })
    );
}

#[test]
fn shape_configuration_rejects_unknown_shapes_and_unhandled_fallback_options() {
    let target = Target::Four(Flavour::Plain);
    for text in [
        SHAPES.replace("hidden-at-rest", "hidden-at-resst"),
        SHAPES.replace("remedy = \"discard\"", "remedy = \"derive\""),
        SHAPES.replace(
            "remedy = \"stop\"",
            "remedy = \"preserve\"\non-failure = \"discard\"",
        ),
        SHAPES.replace(
            "remedy = \"preserve\"",
            "remedy = \"preserve\"\nplacement = \"append\"",
        ),
    ] {
        assert!(
            Configuration::read(&text, target).is_err(),
            "must reject {text}"
        );
    }
}

fn with_second_page(mut bytes: Vec<u8>) -> Vec<u8> {
    // §7.5.6: an incremental page-tree replacement, retaining shared annotation object identities.
    let text = String::from_utf8_lossy(&bytes);
    let previous = text
        .rsplit_once("startxref\n")
        .expect("xref")
        .1
        .lines()
        .next()
        .expect("offset")
        .to_owned();
    let tree = bytes.len();
    bytes.extend_from_slice(b"2 0 obj\n<< /Type /Pages /Kids [3 0 R 11 0 R] /Count 2 >>\nendobj\n");
    let page = bytes.len();
    bytes.extend_from_slice(b"11 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << >> /Contents 4 0 R /Annots [6 0 R 7 0 R 8 0 R 9 0 R] >>\nendobj\n");
    let xref = bytes.len();
    bytes.extend_from_slice(format!("xref\n2 1\n{tree:010} 00000 n \n11 1\n{page:010} 00000 n \ntrailer\n<< /Size 12 /Root 1 0 R /Prev {previous} /ID [<12345678901234567890123456789012> <12345678901234567890123456789012>] >>\nstartxref\n{xref}\n%%EOF\n").as_bytes());
    bytes
}

#[test]
fn shared_annotations_keep_one_identity_and_report_each_page_occurrence() {
    let target = Target::Four(Flavour::Plain);
    let source = with_second_page(mixed(target));
    let (report, output) = convert_with_plan(&source, &plan_from(SHAPES, target));
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    assert_eq!(
        conversion(&report)
            .removed_annotations
            .iter()
            .map(|row| row.page)
            .collect::<Vec<_>>(),
        vec![0, 0, 1, 1]
    );
    let shown = &conversion(&report).shown_annotations;
    assert_eq!(shown.len(), 2);
    assert_eq!(shown[0].at, shown[1].at);
    assert_eq!((shown[0].page, shown[1].page), (0, 1));
    let document = Document::open_with_limits(output, Limits::DEFAULT).expect("output");
    let pages = pdf_model::Pages::new(&document);
    let first = pages.get(0).expect("first page");
    let second = pages.get(1).expect("second page");
    assert_eq!(
        document.get_key(&first.dict, "Annots"),
        document.get_key(&second.dict, "Annots")
    );
}

#[test]
fn linked_annotations_are_refused_before_mixed_writes() {
    let target = Target::Four(Flavour::Plain);
    for (subtype, linked) in [("Square", "/Popup 8 0 R"), ("Square", "/Parent 8 0 R")] {
        let source = Conforming {
            page: "/Annots [6 0 R]".to_owned(),
            objects: vec![format!("<< /Type /Annot /Subtype /{subtype} /Rect [20 30 60 70] /F 2 /AP << /N 7 0 R >> {linked} >>")],
            binary_objects: vec![stream("/Type /XObject /Subtype /Form /BBox [0 0 40 40]", b"0 0 40 40 re f")],
            ..Conforming::default()
        }.build();
        let (report, output) = convert_with_plan(&source, &plan_from(SHAPES, target));
        assert!(output.is_none());
        assert!(matches!(decision(&report, SITE), Decision::Refused(_)));
    }
}

pub(super) fn raster(bytes: &[u8]) -> pdf_render::Raster {
    use pdf_render::Rasterizer as _;
    let document = Document::open_with_limits(bytes.to_vec(), Limits::DEFAULT).expect("document");
    let page = pdf_model::Pages::new(&document).get(0).expect("page");
    let drawn = pdf_model::interpret(&document, &page);
    assert!(drawn.unsupported.is_empty(), "{:?}", drawn.unsupported);
    let target =
        pdf_render::TargetSpec::for_page(&drawn.display_list, 2.0, 16 << 20).expect("target");
    render_cpu::CpuRasterizer::new()
        .rasterize(&drawn.display_list, target)
        .expect("raster")
}

#[test]
fn shown_profile_keeps_the_actual_page_at_rest() {
    for (label, target) in [
        ("2b", Target::Two(Level::B)),
        ("4", Target::Four(Flavour::Plain)),
    ] {
        let source = mixed(target);
        let shipped = include_str!("../../../../doc/profiles/as-shown.toml");
        let (report, output) = convert_with_plan(&source, &plan_from(shipped, target));
        let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
        let before = raster(&source);
        let after = raster(&output);
        assert_eq!((before.width, before.height), (after.width, after.height));
        assert_eq!(before.data, after.data);
        if let Some(directory) = std::env::var_os("ANNOTATION_FLAG_ARTIFACTS") {
            let directory = std::path::PathBuf::from(directory);
            std::fs::create_dir_all(&directory).expect("artifact directory");
            std::fs::write(directory.join(format!("{label}-source.pdf")), &source).expect("source");
            std::fs::write(directory.join(format!("{label}-output.pdf")), &output).expect("output");
            let file =
                std::fs::File::create(directory.join(format!("{label}.png"))).expect("picture");
            let mut encoder = png::Encoder::new(file, after.width, after.height);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            encoder
                .write_header()
                .expect("header")
                .write_image_data(&after.data)
                .expect("picture data");
        }
    }
}

#[test]
fn shown_profile_reads_a_malformed_flags_entry_as_the_window_does_as_none() {
    // Table 166 makes `/F` an integer whose default is 0. A value of another type states no flags,
    // the window draws the annotation, and section 6.3.2 has the entry written (ADR 9872).
    let target = Target::Four(Flavour::Plain);
    let shipped = include_str!("../../../../doc/profiles/as-shown.toml");
    for entry in ["", "/F null", "/F true", "/F /Unknown"] {
        // With an appearance stream, because without one ISO 32000-2 Table 167 ignores the Print
        // flag and the absent entry decides itself at part 4 (A2235, ADR 6198).
        let source = Conforming {
            page: "/Annots [6 0 R]".to_owned(),
            objects: vec![
                format!(
                    "<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /AP << /N 7 0 R >> {entry} >>"
                ),
                "<< /Type /XObject /Subtype /Form /BBox [0 0 10 10] /Length 0 >>\nstream\n\nendstream".to_owned(),
            ],
            ..Conforming::default()
        }
        .build();
        let mut plan = plan_from(shipped, target);
        plan.authorised.hidden_annotation = true;
        let (report, output) = convert_with_plan(&source, &plan);
        let output = output.unwrap_or_else(|| panic!("{entry}: {}", conversion(&report).render()));
        assert_eq!(
            holds(&output, target).verdict(),
            Verdict::Conforms,
            "{entry}"
        );
        assert_eq!(flags_written(&output), [Object::Integer(4)], "{entry}");
        if entry.is_empty() {
            assert!(
                convert_with_plan(&source, &plan_from(SHAPES, target))
                    .1
                    .is_none(),
                "shape policy does not authorise the separate absent-entry site"
            );
        }
    }
}

#[test]
fn the_previous_unqualified_stop_does_not_convert_the_mixed_population() {
    let target = Target::Four(Flavour::Plain);
    let old_answer = format!("[site.\"{SITE}\"]\nremedy = \"stop\"\n");
    let (report, output) = convert_with_plan(&mixed(target), &plan_from(&old_answer, target));
    assert!(
        output.is_none(),
        "the pre-split policy must remain a refusal"
    );
    assert!(!matches!(
        decision(&report, SITE),
        Decision::Configured { .. }
    ));
    let partial = format!(
        "{old_answer}[site.\"{SITE}\".shape.\"visible-nonprinting\"]\nremedy = \"preserve\"\n"
    );
    assert!(
        convert_with_plan(&mixed(target), &plan_from(&partial, target))
            .1
            .is_none(),
        "answering visible marks alone must not authorise hidden-object removal"
    );
}

/// A text field with one hidden widget (Table 167 bit 2), in the form and on the page: merged
/// into one dictionary, or a kid naming its field through Table 226's `/Parent`.
fn a_hidden_field(target: Target, kid: bool) -> Vec<u8> {
    let base = if matches!(target, Target::Two(_)) {
        Conforming::part_two()
    } else {
        Conforming::default()
    };
    let objects = if kid {
        vec![
            "<< /FT /Tx /T (Kept) /V (value) /Kids [7 0 R] >>".to_owned(),
            "<< /Type /Annot /Subtype /Widget /Parent 6 0 R /F 2 /Rect [20 30 60 70] \
             /AP << /N 8 0 R >> >>"
                .to_owned(),
        ]
    } else {
        vec![
            "<< /Type /Annot /Subtype /Widget /FT /Tx /T (Kept) /V (value) /F 2 \
             /Rect [20 30 60 70] /AP << /N 7 0 R >> >>"
                .to_owned(),
        ]
    };
    Conforming {
        catalog: "/AcroForm << /Fields [6 0 R] >>".to_owned(),
        page: format!("/Annots [{} 0 R]", if kid { 7 } else { 6 }),
        objects,
        binary_objects: vec![stream(
            "/Type /XObject /Subtype /Form /BBox [0 0 40 40]",
            b"0 0 40 40 re f",
        )],
        ..base
    }
    .build()
}

#[test]
fn a_hidden_widget_leaves_its_page_and_its_field_stays_in_the_form() {
    // `hidden-at-rest` discards an annotation whose Hidden flag is set (ISO 19005-2 and ISO
    // 19005-4 section 6.3.2; ISO 32000-2 Table 167). ISO 32000-2 §12.7.2: a terminal field "may
    // have children that are widget annotations", so the field and its value stay in the form
    // and only the page's Annots entry goes (ADR 2851).
    for (target, kid) in [
        (Target::Two(Level::B), false),
        (Target::Four(Flavour::Plain), false),
        (Target::Two(Level::B), true),
        (Target::Four(Flavour::Plain), true),
    ] {
        let source = a_hidden_field(target, kid);
        let (report, output) = convert_with_plan(&source, &plan_from(SHAPES, target));
        let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
        assert!(
            conversion(&report).settled.is_empty(),
            "the first pass answers it"
        );
        assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
        assert_eq!(
            conversion(&report)
                .removed_annotations
                .iter()
                .map(|row| (row.subtype.as_str(), row.flags))
                .collect::<Vec<_>>(),
            vec![("Widget", Some(2))]
        );
        let document = Document::open_with_limits(output, Limits::DEFAULT).expect("output");
        let page = pdf_model::Pages::new(&document).get(0).expect("page");
        let annotations = document.get_key(&page.dict, "Annots");
        assert!(
            annotations.as_array().is_none_or(<[Object]>::is_empty),
            "the hidden widget is off its page"
        );
        let catalog = document.catalog().expect("catalog");
        let form = document.get_key(&catalog, "AcroForm");
        let fields = document.get_key(form.as_dict().expect("the form stays"), "Fields");
        let fields = fields.as_array().expect("its fields stay");
        assert_eq!(fields.len(), 1);
        let field = document.resolve(&fields[0]);
        let field = field.as_dict().expect("a field");
        assert_eq!(
            document.get_key(field, "V").as_string().map(<[u8]>::to_vec),
            Some(b"value".to_vec()),
            "its value stays"
        );
    }
}

#[test]
fn a_signature_widget_takes_the_answer_its_flag_rule_was_given() {
    // ISO 19005-2 section 6.4.3 and ISO 19005-4 section 6.5.1 ask the annotation rules again of
    // a signature field's widget. A `preserve` at the flags row gives every annotation stating no
    // F the Print flag (section 6.3.2's first sentence), the widget among them, so the compound
    // row is answered by that answer rather than by the table's unauthorised loss (ADR 2850).
    const PRESERVE: &str = r#"
[site."annotations/flags-entry-present"]
remedy = "preserve"
"#;
    for target in [Target::Two(Level::B), Target::Four(Flavour::Plain)] {
        let base = if matches!(target, Target::Two(_)) {
            Conforming::part_two()
        } else {
            Conforming::default()
        };
        let source = Conforming {
            catalog: "/AcroForm << /Fields [6 0 R] >>".to_owned(),
            page: "/Annots [6 0 R]".to_owned(),
            objects: vec![
                "<< /Type /Annot /Subtype /Widget /FT /Sig /T (Signature) \
                 /Rect [10 10 90 90] /AP << /N 7 0 R >> >>"
                    .to_owned(),
            ],
            binary_objects: vec![stream(
                "/Type /XObject /Subtype /Form /BBox [0 0 80 80]",
                b"",
            )],
            ..base
        }
        .build();
        let (report, output) = convert_with_plan(&source, &plan_from(PRESERVE, target));
        let flags = decision(&report, "annotations/flags-entry-present");
        assert!(matches!(flags, Decision::Configured { .. }), "{flags:?}");
        assert_eq!(
            decision(
                &report,
                "signatures/signature-widgets-meet-the-annotation-rules"
            ),
            flags,
            "the compound row is the rule's own answer"
        );
        let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
        assert!(
            conversion(&report).settled.is_empty(),
            "the first pass answers it"
        );
        assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
    }
}

#[test]
fn invisible_on_a_standard_subtype_is_read_as_the_flags_beside_it() {
    // ISO 32000-2 Table 167: Invisible "[a]pplies only to annotations which do not belong to one
    // of the standard annotation types", and Square is one (Table 171). So /F 1 is the
    // visible-nonprinting shape, kept and written with section 6.3.2's flags (Print set, the four
    // forbidden bits clear: 4), and /F 3 (Hidden) is hidden-at-rest and leaves (ADR 2851). /F 5
    // and /F 21 (Print beside it) are read as flags section 6.3.2 already permits, so the
    // annotation stays as drawn and printed, with only the bit Table 167 gives no meaning here
    // cleared, whatever the configured shapes answer (veraPDF's part 4 `6-3-2-t02-fail-a`).
    for target in [Target::Two(Level::B), Target::Four(Flavour::Plain)] {
        for (flags, kept) in [(1, true), (3, false), (17, true), (5, true), (21, true)] {
            let base = if matches!(target, Target::Two(_)) {
                Conforming::part_two()
            } else {
                Conforming::default()
            };
            let source = Conforming {
                page: "/Annots [6 0 R]".to_owned(),
                objects: vec![format!(
                    "<< /Type /Annot /Subtype /Square /Rect [20 30 60 70] /F {flags} \
                     /AP << /N 7 0 R >> >>"
                )],
                binary_objects: vec![stream(
                    "/Type /XObject /Subtype /Form /BBox [0 0 40 40]",
                    b"0 0 40 40 re f",
                )],
                ..base
            }
            .build();
            let (report, output) = convert_with_plan(&source, &plan_from(SHAPES, target));
            let output =
                output.unwrap_or_else(|| panic!("{flags}: {}", conversion(&report).render()));
            assert!(conversion(&report).settled.is_empty(), "{flags}");
            assert_eq!(
                holds(&output, target).verdict(),
                Verdict::Conforms,
                "{flags}"
            );
            let document = Document::open_with_limits(output, Limits::DEFAULT).expect("output");
            let page = pdf_model::Pages::new(&document).get(0).expect("page");
            let annotations = document.get_key(&page.dict, "Annots");
            let annotations = annotations.as_array().unwrap_or_default();
            if kept {
                assert_eq!(annotations.len(), 1, "{flags}");
                let annotation = document.resolve(&annotations[0]);
                let written = document.get_key(annotation.as_dict().expect("annotation"), "F");
                // Print (4) set, Invisible (1) clear, NoRotate (16) the producer's.
                assert_eq!(written, Object::Integer((flags & 16) | 4), "{flags}");
            } else {
                assert!(annotations.is_empty(), "{flags}");
            }
        }
    }
}

/// The plan the shipped `at-least-a-scan` profile makes for `target`, with the authorisations its
/// `discard` steps stand for.
fn as_if_printed(target: Target) -> pdf_archive_convert::ArchivePlan {
    shipped("at-least-a-scan", target)
}

/// The plan the shipped profile `name` makes for `target`, with the authorisations its `discard`
/// steps stand for.
pub(super) fn shipped(name: &str, target: Target) -> pdf_archive_convert::ArchivePlan {
    let text = pdf_archive_convert::profiles::named(name)
        .expect("a shipped profile")
        .text;
    let config = Configuration::read(text, target).expect("it reads");
    pdf_archive_convert::ArchivePlan {
        authorised: config.everywhere(),
        stopped: config.stopped(target),
        ..plan_from(text, target)
    }
}

#[test]
fn a_printed_line_stays_under_the_site_wide_removal() {
    // `at-least-a-scan` removes what no shape keeps, and a Line stating /F 5 or /F 21 prints: Print is
    // set, and the Invisible beside it is a bit ISO 32000-2 Table 167 says "[a]pplies only to
    // annotations which do not belong to one of the standard annotation types" (Line is one,
    // Table 171). So it stays, written with that bit clear (4, or 20 with NoRotate), and since
    // the removal then takes nothing the row loses nothing (veraPDF's part 4 `6-3-2-t02-fail-a`).
    // Beside it, /F 2 is Hidden: off the screen and off paper, so it leaves, and the report
    // files it under its flags, not under a subtype.
    for target in [Target::Two(Level::B), Target::Four(Flavour::Plain)] {
        for (flags, hidden_beside) in [(5, false), (21, false), (5, true)] {
            let base = if matches!(target, Target::Two(_)) {
                Conforming::part_two()
            } else {
                Conforming::default()
            };
            let line = format!(
                "<< /Type /Annot /Subtype /Line /Rect [20 30 60 70] /L [20 30 60 70] \
                 /F {flags} /AP << /N 8 0 R >> >>"
            );
            let square = "<< /Type /Annot /Subtype /Square /Rect [70 30 90 50] /F 2 \
                 /AP << /N 8 0 R >> >>"
                .to_owned();
            let source = Conforming {
                page: if hidden_beside {
                    "/Annots [6 0 R 7 0 R]"
                } else {
                    "/Annots [6 0 R]"
                }
                .to_owned(),
                objects: vec![line, square],
                binary_objects: vec![stream(
                    "/Type /XObject /Subtype /Form /BBox [0 0 40 40]",
                    b"0 0 m 40 40 l S",
                )],
                ..base
            }
            .build();
            let (report, output) = convert_with_plan(&source, &as_if_printed(target));
            let text = conversion(&report).render();
            let output = output.unwrap_or_else(|| panic!("{flags}: {text}"));
            assert_eq!(
                holds(&output, target).verdict(),
                Verdict::Conforms,
                "{flags}"
            );
            let document = Document::open_with_limits(output, Limits::DEFAULT).expect("output");
            let page = pdf_model::Pages::new(&document).get(0).expect("page");
            let annotations = document.get_key(&page.dict, "Annots");
            let annotations = annotations.as_array().unwrap_or_default();
            assert_eq!(annotations.len(), 1, "{flags}: {text}");
            let annotation = document.resolve(&annotations[0]);
            let annotation = annotation.as_dict().expect("annotation");
            assert_eq!(
                document
                    .get_key(annotation, "Subtype")
                    .as_name()
                    .map(|name| name.as_bytes().to_vec()),
                Some(b"Line".to_vec())
            );
            // Print (4) set, Invisible (1) clear, NoRotate (16) the producer's.
            assert_eq!(
                document.get_key(annotation, "F"),
                Object::Integer((flags & 16) | 4),
                "{flags}"
            );
            assert!(
                text.contains(
                    "1 annotation(s) kept whose only forbidden bit was an Invisible ISO 32000-2 \
                     Table 167 gives no meaning on its subtype"
                ),
                "{text}"
            );
            assert!(!text.contains("removed for a subtype"), "{text}");
            if hidden_beside {
                assert!(
                    text.contains("1 annotation(s) removed for an F entry ISO 19005 forbids"),
                    "{text}"
                );
                assert!(text.contains("whose F was 2"), "{text}");
            } else {
                assert!(!text.contains("removed for an F entry"), "{text}");
                assert!(
                    matches!(
                        decision(&report, SITE),
                        Decision::Mechanical(Rewrite::HiddenAnnotationRemoved)
                    ),
                    "{flags}: {text}"
                );
            }
        }
    }
}

#[test]
fn a_line_hidden_only_on_hover_stays_under_both_shipped_profiles() {
    // veraPDF's part 4 `6-3-2-t02-fail-e`: a Line with /F 268, NoZoom (8), Print (4) and
    // ToggleNoView (256), NoView clear. ISO 32000-2 Table 167 has ToggleNoView "invert the
    // interpretation of the NoView flag for annotation selection and mouse hovering", so the line
    // is drawn at rest and printed and hidden only under the pointer. Both shipped profiles answer
    // that shape `preserve` (A2551, ADR 8677): the line stays, written 12 (ToggleNoView clear, the
    // producer's NoZoom kept), and the report and the file's xmpMM:History name the loss
    // `hidden-on-hover`. Beside it, a Square with /F 2 (Hidden) still leaves under both.
    for profile in ["as-shown", "at-least-a-scan"] {
        for target in [Target::Two(Level::B), Target::Four(Flavour::Plain)] {
            for hidden_beside in [false, true] {
                let base = if matches!(target, Target::Two(_)) {
                    Conforming::part_two()
                } else {
                    Conforming::default()
                };
                let line = "<< /Type /Annot /Subtype /Line /Rect [20 30 60 70] /L [20 30 60 70] \
                     /F 268 /AP << /N 8 0 R >> >>"
                    .to_owned();
                let square = "<< /Type /Annot /Subtype /Square /Rect [70 30 90 50] /F 2 \
                     /AP << /N 8 0 R >> >>"
                    .to_owned();
                let source = Conforming {
                    page: if hidden_beside {
                        "/Annots [6 0 R 7 0 R]"
                    } else {
                        "/Annots [6 0 R]"
                    }
                    .to_owned(),
                    objects: vec![line, square],
                    binary_objects: vec![stream(
                        "/Type /XObject /Subtype /Form /BBox [0 0 40 40]",
                        b"0 0 m 40 40 l S",
                    )],
                    ..base
                }
                .build();
                let at = format!("{profile} {target:?} {hidden_beside}");
                let (report, output) = convert_with_plan(&source, &shipped(profile, target));
                let text = conversion(&report).render();
                let output = output.unwrap_or_else(|| panic!("{at}: {text}"));
                assert_eq!(holds(&output, target).verdict(), Verdict::Conforms, "{at}");
                assert!(
                    text.contains(
                        "1 annotation(s) kept whose only forbidden bit was ToggleNoView with \
                         NoView clear, written clear at the loss hidden-on-hover"
                    ) && text.contains("a Line annotation on page 1, whose F was 268 and is 12"),
                    "{at}: {text}"
                );
                if hidden_beside {
                    assert!(
                        text.contains("1 annotation(s) removed for an F entry ISO 19005 forbids"),
                        "{at}: {text}"
                    );
                } else {
                    assert!(!text.contains("removed for an F entry"), "{at}: {text}");
                    assert!(
                        matches!(
                            decision(&report, SITE),
                            Decision::Configured {
                                kind: RemedyKind::Preserve,
                                rewrite: Rewrite::AnnotationFlagsByShape,
                                ..
                            }
                        ),
                        "{at}: {text}"
                    );
                }
                let packet = String::from_utf8(super::document_packet(&output))
                    .expect("the packet is UTF-8");
                let entry = packet
                    .split("stEvt:parameters")
                    .find(|part| part.contains("hidden-on-hover"))
                    .unwrap_or_else(|| panic!("{at}: no history entry\n{packet}"));
                assert!(
                    entry.contains(
                        "1 annotation(s) whose ToggleNoView was set with NoView clear written with \
                         it clear"
                    ) && entry.contains(
                        "loss hidden-on-hover: annotation 6 0 R (Line on page 1, F \
                         268 written 12)"
                    ),
                    "{at}: {entry}"
                );
                let document = Document::open_with_limits(output, Limits::DEFAULT).expect("output");
                let page = pdf_model::Pages::new(&document).get(0).expect("page");
                let annotations = document.get_key(&page.dict, "Annots");
                let annotations = annotations.as_array().unwrap_or_default();
                assert_eq!(annotations.len(), 1, "{at}: {text}");
                let annotation = document.resolve(&annotations[0]);
                let annotation = annotation.as_dict().expect("annotation");
                assert_eq!(
                    document
                        .get_key(annotation, "Subtype")
                        .as_name()
                        .map(|name| name.as_bytes().to_vec()),
                    Some(b"Line".to_vec()),
                    "{at}"
                );
                assert_eq!(
                    document.get_key(annotation, "F"),
                    Object::Integer(12),
                    "{at}"
                );
            }
        }
    }
}

/// A one-page file whose annotations are the Squares `squares`, each `(flags, more)`, objects 6 on.
fn squares<F: std::fmt::Display>(target: Target, squares: &[(F, &str)]) -> Vec<u8> {
    let base = if matches!(target, Target::Two(_)) {
        Conforming::part_two()
    } else {
        Conforming::default()
    };
    let drawn = squares.len().saturating_add(6);
    let listed: Vec<String> = (6..drawn).map(|number| format!("{number} 0 R")).collect();
    Conforming {
        page: format!("/Annots [{}]", listed.join(" ")),
        objects: squares
            .iter()
            .map(|(flags, more)| {
                // A popup has no appearance of its own (ISO 32000-2 Table 186).
                let appearance = if more.contains("/Subtype /Popup") {
                    String::new()
                } else {
                    format!("/AP << /N {drawn} 0 R >>")
                };
                format!("<< /Type /Annot /Rect [20 30 60 70] /F {flags} {appearance} {more} >>")
            })
            .collect(),
        binary_objects: vec![stream(
            "/Type /XObject /Subtype /Form /BBox [0 0 40 40]",
            b"0 0 m 40 40 l S",
        )],
        ..base
    }
    .build()
}

/// Each annotation the first page of `output` holds: its object number's order and its `/F`.
fn flags_written(output: &[u8]) -> Vec<Object> {
    let document = Document::open_with_limits(output.to_vec(), Limits::DEFAULT).expect("output");
    let page = pdf_model::Pages::new(&document).get(0).expect("page");
    let annotations = document.get_key(&page.dict, "Annots");
    annotations
        .as_array()
        .unwrap_or_default()
        .iter()
        .map(|annotation| {
            let annotation = document.resolve(annotation);
            document.get_key(annotation.as_dict().expect("annotation"), "F")
        })
        .collect()
}

/// ISO 32000-2 §12.5.3 makes `/F` "an integer interpreted as one-bit flags", and the reader takes
/// `2.0` for the 2 it spells: an annotation its producer hid (Table 167, bit 2) is hidden however the
/// number is written, so the archive answers it as one and writes no Print over it.
#[test]
fn flags_spelled_as_a_real_are_the_flags_they_spell() {
    for profile in ["as-shown", "at-least-a-scan", "no-data-loss"] {
        for target in [Target::Two(Level::B), Target::Four(Flavour::Plain)] {
            let plan = shipped(profile, target);
            for (integer, real) in [("2", "2.0"), ("4", "4.0"), ("52", "52."), ("0", "0.0")] {
                let at = format!("{profile} {target} /F {real}");
                let answered = |flags| {
                    let source = squares(target, &[(flags, "/Subtype /Square")]);
                    let (report, output) = convert_with_plan(&source, &plan);
                    if let Some(output) = &output {
                        assert_eq!(holds(output, target).verdict(), Verdict::Conforms, "{at}");
                    }
                    (
                        output.map(|output| flags_written(&output)),
                        conversion(&report).removed_annotations.len(),
                        conversion(&report).render(),
                    )
                };
                let stated = answered(integer);
                let spelled = answered(real);
                assert_eq!(
                    (&spelled.0, spelled.1),
                    (&stated.0, stated.1),
                    "{at}: {}\n{}",
                    spelled.2,
                    stated.2
                );
            }
        }
    }
}

#[test]
fn what_the_window_drew_and_paper_did_not_stays_under_the_lowest_bar_too() {
    // ISO 32000-2 Table 167's Print, clear at /F 0: "If clear, never print the annotation". The
    // window drew it, so an archive that shows what the screen shows keeps it, Print (4) set as ISO
    // 19005 section 6.3.2 requires (ADR 9848), beside a Hidden one (2) that leaves.
    for profile in ["as-shown", "at-least-a-scan"] {
        for target in [Target::Two(Level::B), Target::Four(Flavour::Plain)] {
            let at = format!("{profile} {target}");
            let source = squares(target, &[(0, "/Subtype /Square"), (2, "/Subtype /Square")]);
            let (report, output) = convert_with_plan(&source, &shipped(profile, target));
            let text = conversion(&report).render();
            let output = output.unwrap_or_else(|| panic!("{at}: {text}"));
            assert_eq!(holds(&output, target).verdict(), Verdict::Conforms, "{at}");
            assert_eq!(flags_written(&output), [Object::Integer(4)], "{at}: {text}");
            assert!(text.contains("whose F was 0 and is 4"), "{at}: {text}");
            assert_eq!(conversion(&report).removed_annotations.len(), 1, "{at}");
        }
    }
}

#[test]
fn an_annotation_printed_and_kept_off_the_screen_is_shown_and_named() {
    // Table 167: NoView (32) with Print (4) is off the screen and on paper, a state section 6.3.2
    // admits nowhere. The owner's A2683: a shape of its own, `preserve` or `discard`, and both
    // shipped profiles show it. NoRotate (16) is the producer's and stays.
    for profile in ["as-shown", "at-least-a-scan"] {
        for target in [Target::Two(Level::B), Target::Four(Flavour::Plain)] {
            let at = format!("{profile} {target}");
            let source = squares(target, &[(52, "/Subtype /Square")]);
            let (report, output) = convert_with_plan(&source, &shipped(profile, target));
            let text = conversion(&report).render();
            let output = output.unwrap_or_else(|| panic!("{at}: {text}"));
            assert_eq!(holds(&output, target).verdict(), Verdict::Conforms, "{at}");
            assert_eq!(
                flags_written(&output),
                [Object::Integer(20)],
                "{at}: {text}"
            );
            assert!(
                text.contains(
                    "kept whose NoView was set with Print set, written clear at \
                     the loss hidden-on-screen"
                ) && text.contains("whose F was 52 and is 20"),
                "{at}: {text}"
            );
            let packet =
                String::from_utf8(super::document_packet(&output)).expect("the packet is UTF-8");
            assert!(
                packet.contains(
                    "loss hidden-on-screen: annotation 6 0 R (Square on page 1, F 52 written 20)"
                ),
                "{at}: {packet}"
            );
        }
    }
}

#[test]
fn the_shape_answered_with_discard_or_stop_is_removed_or_refused() {
    let target = Target::Four(Flavour::Plain);
    let source = squares(target, &[(36, "/Subtype /Square")]);
    let answering = |site: &str, shape: &str| {
        let text = format!(
            "[site.\"{SITE}\"]\nremedy = \"{site}\"\n\
             [site.\"{SITE}\".shape.\"hidden-on-screen\"]\nremedy = \"{shape}\"\n"
        );
        let config = Configuration::read(&text, target).expect("it reads");
        convert_with_plan(
            &source,
            &pdf_archive_convert::ArchivePlan {
                authorised: config.everywhere(),
                stopped: config.stopped(target),
                ..plan_from(&text, target)
            },
        )
    };
    let (report, output) = answering("discard", "discard");
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    assert_eq!(flags_written(&output), []);
    let (report, output) = answering("discard", "stop");
    assert!(output.is_none(), "{}", conversion(&report).render());
    let (report, output) = answering("discard", "preserve");
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    assert_eq!(flags_written(&output), [Object::Integer(4)]);
}

#[test]
fn a_popup_kept_off_the_screen_leaves_with_the_hidden_annotation_it_belongs_to() {
    // Tables 172 and 186 tie the two, and a popup shows nothing its annotation does not open: the
    // Text's /F 2 is Hidden, so the pair leaves, the popup's own NoView and Print (36) or not.
    for profile in ["as-shown", "at-least-a-scan"] {
        for target in [Target::Two(Level::B), Target::Four(Flavour::Plain)] {
            let source = squares(
                target,
                &[
                    (2, "/Subtype /Text /Popup 7 0 R"),
                    (36, "/Subtype /Popup /Parent 6 0 R /Open false"),
                ],
            );
            let (report, output) = convert_with_plan(&source, &shipped(profile, target));
            let text = conversion(&report).render();
            let output = output.unwrap_or_else(|| panic!("{profile} {target}: {text}"));
            assert!(
                flags_written(&output).is_empty(),
                "{profile} {target}: {text}"
            );
        }
    }
}

#[test]
fn a_shape_that_keeps_costs_no_document_the_conversion_the_site_s_removal_gave_it() {
    // -1 is no set of flags Table 167 defines, so it is outside every shape. Under a site that stops,
    // `as-shown` refuses it; under one that discards it goes, as it goes where no shape is named
    // (ADR 9848).
    for target in [Target::Two(Level::B), Target::Four(Flavour::Plain)] {
        let source = squares(target, &[(0, "/Subtype /Square"), (-1, "/Subtype /Square")]);
        let (report, output) = convert_with_plan(&source, &shipped("at-least-a-scan", target));
        let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
        assert_eq!(flags_written(&output), [Object::Integer(4)], "{target}");
        let (_, output) = convert_with_plan(&source, &shipped("as-shown", target));
        assert!(output.is_none(), "{target}");
    }
}

/// What a configuration does with one Square stating `flags`, read off ISO 32000-2 Table 167 and
/// the four shapes' definitions: the shape's own answer where it has one, else the site's.
///
/// `shapes` answers `hidden-at-rest`, `visible-nonprinting`, `hidden-on-hover` and
/// `hidden-on-screen`, in that order. `None` is an annotation section 6.3.2 permits already.
fn expected<'a>(flags: i64, site: &'a str, shapes: [Option<&'a str>; 4]) -> Option<&'a str> {
    let (hidden, print) = (flags & 2 != 0, flags & 4 != 0);
    let (no_view, toggles) = (flags & 32 != 0, flags & 256 != 0);
    let [at_rest, nonprinting, on_hover, on_screen] = shapes;
    if print && !hidden && !no_view && !toggles {
        return None;
    }
    let shape = if print && !hidden && no_view {
        // A configuration that does not name the shape has it where it was: with what is hidden,
        // whatever ToggleNoView says of the pointer.
        on_screen.or(at_rest)
    } else if hidden || no_view {
        at_rest
    } else if toggles {
        // Drawn at rest, whether it prints or not.
        on_hover
    } else {
        nonprinting
    };
    Some(shape.unwrap_or(site))
}

/// An answer to the other three shapes that is not `answer`.
fn other_than(answer: &str) -> &'static str {
    match answer {
        "preserve" => "discard",
        "discard" => "stop",
        _ => "preserve",
    }
}

#[test]
fn every_combination_of_flags_has_its_shapes_answer_or_the_sites() {
    const ANSWERS: [Option<&str>; 4] = [None, Some("preserve"), Some("discard"), Some("stop")];
    const NAMES: [&str; 4] = [
        "hidden-at-rest",
        "visible-nonprinting",
        "hidden-on-hover",
        "hidden-on-screen",
    ];
    let target = Target::Four(Flavour::Plain);
    // Each set of the bits section 6.3.2 names that select something on a Square: Hidden 2,
    // Print 4, NoView 32 and ToggleNoView 256. Invisible is
    // `invisible_on_a_standard_subtype_is_read_as_the_flags_beside_it`'s.
    let every_flags: Vec<i64> = (0..16)
        .map(|bits: i64| ((bits & 3) << 1) | ((bits & 4) << 3) | ((bits & 8) << 5))
        .collect();
    let sources: Vec<Vec<u8>> = every_flags
        .iter()
        .map(|flags| squares(target, &[(*flags, "/Subtype /Square")]))
        .collect();
    let mut wrong = Vec::new();
    for site in ["stop", "discard", "preserve"] {
        // One shape answered each way beside three unnamed, and beside three answered another way:
        // an answer that leaks from one shape to another, or to the site, shows in one of the two.
        for named in 0..4 {
            for answer in ANSWERS {
                for others in [None, Some(answer.map_or("discard", other_than))] {
                    let mut shapes = [others; 4];
                    if let Some(shape) = shapes.get_mut(named) {
                        *shape = answer;
                    }
                    let mut rows = vec![format!("[site.\"{SITE}\"]\nremedy = \"{site}\"\n")];
                    rows.extend(NAMES.iter().zip(shapes).filter_map(|(name, answer)| {
                        let answer = answer?;
                        Some(format!(
                            "[site.\"{SITE}\".shape.\"{name}\"]\nremedy = \"{answer}\"\n"
                        ))
                    }));
                    let text = rows.concat();
                    let config = Configuration::read(&text, target).expect("it reads");
                    let plan = pdf_archive_convert::ArchivePlan {
                        authorised: config.everywhere(),
                        stopped: config.stopped(target),
                        ..plan_from(&text, target)
                    };
                    for (flags, source) in every_flags.iter().zip(&sources) {
                        let (report, output) = convert_with_plan(source, &plan);
                        let kept = [Object::Integer(4)];
                        let as_expected = match (expected(*flags, site, shapes), &output) {
                            (Some("stop"), None) => true,
                            // An annotation Hidden for good that shows nothing goes at no cost,
                            // whatever the site is answered with.
                            (Some("stop"), Some(_)) => {
                                flags & 2 != 0
                                    && matches!(decision(&report, SITE), Decision::Mechanical(_))
                            }
                            (Some("discard"), Some(output)) => flags_written(output).is_empty(),
                            (None | Some("preserve"), Some(output)) => {
                                flags_written(output) == kept
                            }
                            _ => false,
                        };
                        if !as_expected {
                            wrong.push(format!(
                                "{flags} {site} {shapes:?}: {:?} {:?}",
                                output.as_deref().map(flags_written),
                                decision(&report, SITE)
                            ));
                        }
                    }
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{}: {:#?}", wrong.len(), wrong);
}

#[test]
fn an_annotation_shown_from_paper_keeps_the_popup_it_opens() {
    // Table 172's /Popup is the window the annotation opens. The Square's NoView and Print (36) keep
    // it, so its Hidden popup (2) stays with it, and the pair is not refused or lost for the popup.
    for profile in ["as-shown", "at-least-a-scan"] {
        for target in [Target::Two(Level::B), Target::Four(Flavour::Plain)] {
            for popup in [0, 2, 34, 36, 4] {
                let at = format!("{profile} {target} {popup}");
                let source = squares(
                    target,
                    &[
                        (36, "/Subtype /Square /Popup 7 0 R"),
                        (popup, "/Subtype /Popup /Parent 6 0 R /Open false"),
                    ],
                );
                let (report, output) = convert_with_plan(&source, &shipped(profile, target));
                let text = conversion(&report).render();
                let output = output.unwrap_or_else(|| panic!("{at}: {text}"));
                assert_eq!(holds(&output, target).verdict(), Verdict::Conforms, "{at}");
                assert_eq!(
                    flags_written(&output),
                    [Object::Integer(4), Object::Integer(4)],
                    "{at}: {text}"
                );
            }
        }
    }
}

#[test]
fn a_history_that_takes_no_entry_costs_the_annotation_and_not_the_document() {
    // Showing the annotation is conditional on `xmpMM:History` naming it (A2683), and this packet's
    // History says something and is no one sequence an entry could go in. The profile's bound lets what the screen
    // never had go, so it goes, named, and the document converts (ADR 9848).
    let target = Target::Four(Flavour::Plain);
    for history in [
        "<xmpMM:History>made by hand</xmpMM:History>",
        "<xmpMM:History><rdf:Seq><rdf:li xmlns:stEvt=\"http://ns.adobe.com/xap/1.0/sType/ResourceEvent#\" \
     rdf:parseType=\"Resource\"><stEvt:action>made</stEvt:action>\
     <stEvt:when>2016-04-05T13:19:21+01:00</stEvt:when></rdf:li></rdf:Seq></xmpMM:History>\
         <xmpMM:History><rdf:Seq></rdf:Seq></xmpMM:History>",
    ] {
        let packet = format!(
            "<?xpacket begin=\"\u{feff}\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\n\
             <x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\n\
             <rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\n\
             <rdf:Description rdf:about=\"\" xmlns:pdfaid=\"http://www.aiim.org/pdfa/ns/id/\" \
             xmlns:xmpMM=\"http://ns.adobe.com/xap/1.0/mm/\">\n\
             <pdfaid:part>4</pdfaid:part>\n<pdfaid:rev>2020</pdfaid:rev>\n{history}\n\
             </rdf:Description>\n</rdf:RDF>\n</x:xmpmeta>\n<?xpacket end=\"w\"?>"
        );
        let source = Conforming {
            page: "/Annots [6 0 R]".to_owned(),
            objects: vec![
                "<< /Type /Annot /Subtype /Square /Rect [20 30 60 70] /F 36 /AP << /N 7 0 R >> >>"
                    .to_owned(),
            ],
            binary_objects: vec![stream(
                "/Type /XObject /Subtype /Form /BBox [0 0 40 40]",
                b"0 0 m 40 40 l S",
            )],
            metadata: super::Packet::Stated(packet),
            ..Conforming::default()
        }
        .build();
        for profile in ["as-shown", "at-least-a-scan"] {
            let at = format!("{profile} {history}");
            let (report, output) = convert_with_plan(&source, &shipped(profile, target));
            let text = conversion(&report).render();
            let output = output.unwrap_or_else(|| panic!("{at}: {text}"));
            assert_eq!(holds(&output, target).verdict(), Verdict::Conforms, "{at}");
            assert!(flags_written(&output).is_empty(), "{at}: {text}");
            let removed = &conversion(&report).removed_annotations;
            assert_eq!(removed.len(), 1, "{at}: {text}");
            assert_eq!(removed.first().and_then(|row| row.flags), Some(36), "{at}");
        }
    }
}

#[test]
fn an_annotation_hidden_under_the_pointer_alone_stays_whether_it_prints_or_not() {
    // ISO 32000-2 Table 167 has ToggleNoView (256) "invert the interpretation of the NoView flag for
    // annotation selection and mouse hovering": with NoView clear the window draws the annotation at
    // rest, whatever Print says of paper. It stays, written 4, and the hiding is named (ADR 9872).
    for profile in ["as-shown", "at-least-a-scan", "state-every-loss"] {
        for target in [Target::Two(Level::B), Target::Four(Flavour::Plain)] {
            let at = format!("{profile} {target}");
            let source = squares(target, &[(256, "/Subtype /Square")]);
            let (report, output) = convert_with_plan(&source, &shipped(profile, target));
            let text = conversion(&report).render();
            let output = output.unwrap_or_else(|| panic!("{at}: {text}"));
            assert_eq!(holds(&output, target).verdict(), Verdict::Conforms, "{at}");
            assert_eq!(flags_written(&output), [Object::Integer(4)], "{at}: {text}");
            assert!(text.contains("the loss hidden-on-hover"), "{at}: {text}");
            assert!(conversion(&report).statement.is_none(), "{at}: {text}");
        }
    }
}

#[test]
fn what_the_window_draws_at_rest_decides_whatever_the_pointer_toggles() {
    // 288 is NoView with ToggleNoView and 258 is Hidden with it: nothing is drawn at rest, so each
    // goes as an annotation hidden at rest does, where `as-shown` stopped the document (ADR 9872).
    for target in [Target::Two(Level::B), Target::Four(Flavour::Plain)] {
        for flags in [288, 258] {
            let source = squares(
                target,
                &[(4, "/Subtype /Square"), (flags, "/Subtype /Square")],
            );
            let (report, output) = convert_with_plan(&source, &shipped("as-shown", target));
            let text = conversion(&report).render();
            let output = output.unwrap_or_else(|| panic!("{flags} {target}: {text}"));
            assert_eq!(
                flags_written(&output),
                [Object::Integer(4)],
                "{flags} {target}: {text}"
            );
        }
    }
}

#[test]
fn state_every_loss_keeps_what_the_window_drew_and_lists_what_went_alone() {
    // /F 0 is drawn and does not print; /F 2 is Hidden. The first stays with Print set and costs
    // nothing; the second goes, and the page names it and not the first (ADR 9872).
    for target in [Target::Two(Level::B), Target::Four(Flavour::Plain)] {
        let source = squares(target, &[(0, "/Subtype /Square"), (2, "/Subtype /Square")]);
        let (_, output, statement) =
            super::every_loss_stated::converted_with_statement(&source, target);
        assert_eq!(flags_written(&output), [Object::Integer(4)], "{target}");
        let page = super::statement::stated(&output, &statement);
        assert!(
            super::statement::holds_fact(&page, "Loss: hidden-annotation,"),
            "{target}: {page}"
        );
        assert!(
            super::statement::holds_fact(&page, "Failed at: object 7 0"),
            "{target}: {page}"
        );
        assert!(
            !super::statement::holds_fact(&page, "Failed at: object 6 0"),
            "{target}: {page}"
        );
        // Where a shape keeps every annotation there is nothing to state, and no page.
        let source = squares(target, &[(0, "/Subtype /Square")]);
        let (report, output) = convert_with_plan(&source, &shipped("state-every-loss", target));
        let text = conversion(&report).render();
        let output = output.unwrap_or_else(|| panic!("{target}: {text}"));
        assert_eq!(flags_written(&output), [Object::Integer(4)], "{target}");
        assert!(conversion(&report).statement.is_none(), "{target}: {text}");
    }
}
