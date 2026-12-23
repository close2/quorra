//! ISO 19005-2 and ISO 19005-4 section 5.1 over the reader's log of repairs, answered by what the
//! repair was (ADR 3521, ADR 3522).
//!
//! Section 5.1 requires a conforming file to conform to the base standard. ISO 32000-2 §7.4.4
//! makes RFC 1950 and RFC 1951 the definition of `FlateDecode` data, so data that stops before its
//! final block states nothing past the cut, and this reader draws the bytes it decoded before it.
//! The stream is written as those bytes at the loss `damaged-data-as-decoded`. A literal string
//! with no closing parenthesis inside a content stream is §7.3.4.2's departure in bytes this verb
//! carries unchanged, so it is refused by name.

use super::*;
use pdf_archive_convert::profiles::named;
use pdf_syntax::object::Object;

const SITE: &str = "conformance/adheres-to-the-base-standard";

const TARGETS: [Target; 2] = [Target::Two(Level::B), Target::Four(Flavour::Plain)];

/// A content stream long enough that its compressed form has bytes to cut: one painted square,
/// then white space, which draws nothing wherever the cut falls in it.
fn content() -> Vec<u8> {
    let mut content = b"0 0 10 10 re f\n".to_vec();
    content.extend(std::iter::repeat_n(b' ', 4096));
    content
}

/// [`content`] compressed, with the last bytes of its final block and its check value cut off.
fn cut_flate() -> Vec<u8> {
    let whole = pdf_syntax::serialize::flate_encode(&content(), 0).expect("flate encodes");
    whole[..whole.len() / 2].to_vec()
}

/// A page whose one content stream is `data` under `dict`.
fn a_page_under(target: Target, dict: &str, data: &[u8]) -> Vec<u8> {
    let base = match target {
        Target::Two(_) => Conforming::part_two(),
        Target::Four(_) => Conforming::default(),
    };
    Conforming {
        contents: Some((dict.to_owned(), data.to_vec())),
        ..base
    }
    .build()
}

/// What a shipped profile contributes at `target`.
fn authorised_by(profile: &str, target: Target) -> Authorisations {
    pdf_archive_convert::Configuration::read(
        named(profile).expect("a shipped profile").text,
        target,
    )
    .expect("a shipped profile reads")
    .authorisations(target)
}

/// The bytes this reader decodes from the source's one content stream, which is what it draws.
fn decoded_from(source: &[u8]) -> Vec<u8> {
    let document = Document::open(source.to_vec()).expect("the source opens");
    let page = pdf_model::Pages::new(&document)
        .get(0)
        .expect("the source has a page");
    let stream = document
        .get_key(&page.dict, "Contents")
        .as_stream()
        .cloned()
        .expect("a content stream");
    document
        .decoded_stream_data_reported(&stream)
        .expect("the stream decodes in part")
        .data
        .to_vec()
}

#[test]
fn both_shipped_profiles_authorise_the_loss_at_both_parts() {
    for profile in ["at-least-a-scan", "as-shown", "state-every-loss"] {
        for target in TARGETS {
            assert!(
                authorised_by(profile, target).grants(Loss::DamagedDataAsDecoded),
                "{profile} at {target}"
            );
        }
    }
}

#[test]
fn cut_flate_data_is_written_as_the_bytes_decoded_under_each_profile() {
    for profile in ["at-least-a-scan", "as-shown"] {
        for target in TARGETS {
            let source = a_page_under(target, "/Filter /FlateDecode", &cut_flate());
            assert!(
                holds(&source, target)
                    .failures()
                    .any(|judgement| judgement.id == SITE),
                "the cut fails section 5.1"
            );
            let (report, output) = convert(&source, target, authorised_by(profile, target));
            assert_eq!(
                decision(&report, SITE),
                Decision::Authorised {
                    losses: Losses::one(Loss::DamagedDataAsDecoded),
                    rewrite: Rewrite::DamagedDataAsDecoded,
                },
                "{profile} at {target}"
            );
            let output = written(&report, output);
            let held = holds(&output, target);
            assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
            assert_eq!(page_contents(&output), vec![decoded_from(&source)]);
            let restated = &conversion(&report).damaged_data_restated;
            assert_eq!(restated.len(), 1, "{profile} at {target}");
            assert_eq!(restated[0].stage, "FlateDecode");
            assert_eq!(restated[0].encoded, cut_flate().len());
            assert!(
                conversion(&report)
                    .render()
                    .contains("losing damaged-data-as-decoded"),
                "the report names the loss"
            );
            let packet = String::from_utf8(document_packet(&output)).expect("the packet is UTF-8");
            assert!(
                packet.contains(&restated[0].sentence()),
                "{profile} at {target}: the history names the stream:\n{packet}"
            );
        }
    }
}

#[test]
fn nothing_is_written_without_the_loss() {
    for target in TARGETS {
        let source = a_page_under(target, "/Filter /FlateDecode", &cut_flate());
        let (report, output) = convert(&source, target, Authorisations::default());
        assert!(
            matches!(
                decision(&report, SITE),
                Decision::Unauthorised {
                    losses,
                    rewrite: Rewrite::DamagedDataAsDecoded,
                } if losses == Losses::one(Loss::DamagedDataAsDecoded)
            ),
            "{target}: {:?}",
            decision(&report, SITE)
        );
        assert!(output.is_none());
    }
}

/// A repair outside content — here a `/Length` that misstates the data, read to `endstream` — is
/// left behind by the whole-file rewrite, so the row loses nothing.
#[test]
fn a_repair_outside_content_is_answered_by_the_rewrite_alone() {
    for target in TARGETS {
        let source = a_page_under(target, "", b"0 0 10 10 re f\n");
        let at = source
            .windows(b"/Length 15".len())
            .position(|window| window == b"/Length 15")
            .expect("the content states its length");
        let mut source = source;
        source[at + b"/Length ".len()..at + b"/Length 15".len()].copy_from_slice(b"99");
        if !holds(&source, target)
            .failures()
            .any(|judgement| judgement.id == SITE)
        {
            continue;
        }
        let (report, output) = convert(&source, target, Authorisations::default());
        assert_eq!(
            decision(&report, SITE),
            Decision::Mechanical(Rewrite::WholeFileRewritten),
            "{target}"
        );
        assert_eq!(
            holds(&written(&report, output), target).verdict(),
            Verdict::Conforms
        );
    }
}

#[test]
fn a_string_left_open_in_a_content_stream_is_refused_by_name() {
    for target in TARGETS {
        let source = a_page_under(target, "", b"BT (left open ET\n");
        let (report, output) =
            convert_with_plan(&source, &annotation_flags::shipped("as-shown", target));
        let Decision::Refused(because) = decision(&report, SITE) else {
            panic!("{target}: {:?}", decision(&report, SITE));
        };
        assert_eq!(because.word(), "the-fence");
        assert!(
            because.sentence().contains("syntax/string-unterminated")
                && because.sentence().contains("ISO 32000-2 §7.3.4.2")
                && because.sentence().contains("section 5.1"),
            "{}",
            because.sentence()
        );
        assert!(output.is_none());
    }
}

/// Data no filter decodes has no bytes to write, and whether the output carries the stream is
/// another rewrite's to say, so the output's own check refuses it, naming the class (ADR 3521).
#[test]
fn data_no_filter_decodes_is_refused_by_name() {
    for target in TARGETS {
        let source = a_page_under(
            target,
            "/Filter /FlateDecode",
            b"\xff\xff not a zlib stream",
        );
        let (report, output) =
            convert_with_plan(&source, &annotation_flags::shipped("as-shown", target));
        assert!(output.is_none(), "{target}");
        let refusals = format!("{:?}", report.report.refused);
        assert!(
            refusals.contains("syntax/stream-data-undecodable")
                || conversion(&report).decided.iter().any(|decided| matches!(
                    &decided.decision,
                    Decision::Refused(because)
                        if because.sentence().contains("syntax/stream-data-undecodable")
                )),
            "{target}: {refusals}"
        );
    }
}

/// `0 0 10 10 re f \n` in base 85, four groups of five characters (ISO 32000-2 §7.4.3), then the
/// group `uuuuu`, whose value is past 2^32 - 1 and which §7.4.3 therefore says "shall cause an
/// error": the window draws the four groups before it and the reader logs that as damage (ADR
/// 6357), while the whole decode refuses the data (ADR 0587).
const WINDOW_DRAWS_A_PREFIX: &[u8] = b"0H`%l0ea_)0HbCI+D)`'uuuuu~>";

/// What the window draws of [`WINDOW_DRAWS_A_PREFIX`]: the four groups before the impossible one.
const THE_PREFIX: &[u8] = b"0 0 10 10 re f \n";

/// With nothing authorised, a content stream only its window decodes is refused naming the loss
/// writing its prefix would take: the prefix is this reader's recovery and not the standard's
/// data, so writing it is ADR 3522's loss `damaged-data-as-decoded` (ADR 6430).
#[test]
fn a_content_stream_only_its_window_decodes_is_refused_naming_the_loss_with_nothing_authorised() {
    for target in TARGETS {
        let source = a_page_under(target, "/Filter /ASCII85Decode", WINDOW_DRAWS_A_PREFIX);
        let (report, output) = convert(&source, target, Authorisations::default());
        assert!(
            matches!(
                decision(&report, SITE),
                Decision::Unauthorised {
                    losses,
                    rewrite: Rewrite::DamagedDataAsDecoded,
                } if losses == Losses::one(Loss::DamagedDataAsDecoded)
            ),
            "{target}: {}",
            conversion(&report).render()
        );
        assert!(
            conversion(&report)
                .render()
                .contains("damaged-data-as-decoded"),
            "{target}: the report names the loss"
        );
        assert!(output.is_none(), "{target}");
    }
}

/// With the loss authorised (`discard`), a content stream only its window decodes is written as
/// the prefix the window drew, one `FlateDecode` stream with no other filter and no parameters,
/// since the bytes are already past every stage the producer named (ADR 6430). Section 5.1 then
/// holds, and the file's own history names the stream.
#[test]
fn a_content_stream_only_its_window_decodes_is_written_as_the_prefix_it_draws() {
    for profile in ["at-least-a-scan", "as-shown"] {
        for target in TARGETS {
            let source = a_page_under(target, "/Filter /ASCII85Decode", WINDOW_DRAWS_A_PREFIX);
            let (report, output) = convert(&source, target, authorised_by(profile, target));
            assert_eq!(
                decision(&report, SITE),
                Decision::Authorised {
                    losses: Losses::one(Loss::DamagedDataAsDecoded),
                    rewrite: Rewrite::DamagedDataAsDecoded,
                },
                "{profile} at {target}: {}",
                conversion(&report).render()
            );
            let output = written(&report, output);
            let held = holds(&output, target);
            assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
            assert_eq!(page_contents(&output), vec![THE_PREFIX.to_vec()]);
            let document = Document::open(output.clone()).expect("the output opens");
            let page = pdf_model::Pages::new(&document)
                .get(0)
                .expect("the output has a page");
            let contents = document
                .get_key(&page.dict, "Contents")
                .as_stream()
                .cloned()
                .expect("a content stream");
            let filter = contents
                .dict
                .get("Filter")
                .and_then(Object::as_name)
                .map(|name| name.as_bytes().to_vec());
            assert_eq!(
                filter.as_deref(),
                Some(&b"FlateDecode"[..]),
                "{profile} at {target}"
            );
            assert!(contents.dict.get("DecodeParms").is_none());
            let restated = &conversion(&report).damaged_data_restated;
            assert_eq!(restated.len(), 1, "{profile} at {target}");
            assert_eq!(restated[0].stage, "ASCII85Decode");
            assert_eq!(restated[0].damage, "broken part way through");
            assert_eq!(restated[0].encoded, WINDOW_DRAWS_A_PREFIX.len());
            assert_eq!(
                conversion(&report).photographed,
                [] as [pdf_archive_convert::PhotographedPage; 0],
                "{profile} at {target}: the restatement answers the row, not a photograph"
            );
            let packet = String::from_utf8(document_packet(&output)).expect("the packet is UTF-8");
            assert!(
                packet.contains(&restated[0].sentence()),
                "{profile} at {target}: the history names the stream:\n{packet}"
            );
            // For veraPDF, the second reader of every archive fixture's output.
            if let Some(directory) = std::env::var_os("PDF_ARCHIVE_ARTIFACTS") {
                let part = match target {
                    Target::Two(_) => "2b",
                    Target::Four(_) => "4",
                };
                let path = std::path::Path::new(&directory)
                    .join(format!("window-prefix-{profile}-{part}.pdf"));
                std::fs::write(path, &output).expect("the artifact is written");
            }
        }
    }
}

/// Section 5.1's row answered by the run rewrite, for a `Q` with nothing saved, still takes the loss of an image whose data was cut: the image is written as the bytes decoded too.
#[test]
fn a_cut_image_beside_an_operator_written_out_is_written_as_decoded_too() {
    let samples = vec![0x80_u8; 4096];
    let whole = pdf_syntax::serialize::flate_encode(&samples, 0).expect("flate encodes");
    let cut = &whole[..whole.len() / 2];
    for target in TARGETS {
        let base = match target {
            Target::Two(_) => Conforming::part_two(),
            Target::Four(_) => Conforming::default(),
        };
        let source = Conforming {
            resources: "/XObject << /Im0 6 0 R >>".to_owned(),
            contents: Some((String::new(), b"q 64 0 0 64 0 0 cm /Im0 Do Q Q".to_vec())),
            binary_objects: vec![stream(
                &format!(
                    "/Type /XObject /Subtype /Image /Width 64 /Height 64 /BitsPerComponent 8 \
                     /ColorSpace [/CalGray << /WhitePoint [0.9505 1.0 1.089] >>] \
                     /Filter /FlateDecode /Length {}",
                    cut.len()
                ),
                cut,
            )],
            ..base
        }
        .build();
        let (report, output) =
            convert_with_plan(&source, &annotation_flags::shipped("as-shown", target));
        let Decision::Authorised { losses, rewrite } = decision(&report, SITE) else {
            panic!("{target}: {:?}", decision(&report, SITE));
        };
        assert_eq!(rewrite, Rewrite::RunWrittenAsDrawn, "{target}");
        for loss in [Loss::DamagedDataAsDecoded, Loss::ContentAsDrawn] {
            assert!(losses.contains(loss), "{target}: {}", losses.words());
        }
        let output = written(&report, output);
        for_verapdf(
            &format!(
                "cut-image-and-operator-{}.pdf",
                match target {
                    Target::Two(_) => "2b",
                    Target::Four(_) => "4",
                }
            ),
            &output,
        );
        assert_eq!(
            conversion(&report).settled,
            [] as [&str; 0],
            "{target}: nothing is left for a second conversion to answer"
        );
        let restated = &conversion(&report).damaged_data_restated;
        assert_eq!(restated.len(), 1, "{target}: {restated:?}");
        assert_eq!(restated[0].encoded, cut.len(), "{target}");
        let held = holds(&output, target);
        assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    }
}
