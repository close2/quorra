//! An image dictionary's `/Interpolate true` is written false behind the loss `image-smoothing`
//! under both shipped profiles, at both parts (`doc/adr/2490`, `doc/adr/2498`).
//!
//! ISO 32000-2 §8.9.5.3 calls the entry "only a hint", which a processor may ignore; ISO 19005-2
//! section 6.2.8.1 and ISO 19005-4 section 6.2.7.1 require it false where an image states it. An
//! inline image's `/I` sits in a content stream, which this converter carries byte for byte
//! (`doc/adr/0816`): `as-shown` keeps that refusal, and `at-least-a-scan` photographs the page, so
//! that the output holds no inline image to state the key (`doc/adr/2516`).

use super::*;
use pdf_archive_convert::profiles::named;

const IMAGE: &str = "/Type /XObject /Subtype /Image /Width 1 /Height 1 \
                     /ColorSpace [/CalGray << /WhitePoint [0.9505 1.0 1.089] >>] \
                     /BitsPerComponent 8 /Interpolate true /Length 1";

const TARGETS: [Target; 2] = [Target::Two(Level::B), Target::Four(Flavour::Plain)];

/// A page painting one image that states `/Interpolate true`.
fn a_smoothed_image(target: Target) -> Vec<u8> {
    let base = match target {
        Target::Two(_) => Conforming::part_two(),
        Target::Four(_) => Conforming::default(),
    };
    Conforming {
        objects: vec![String::from_utf8_lossy(&stream(IMAGE, b"\x00")).into_owned()],
        resources: "/XObject << /Im0 6 0 R >> /ColorSpace << /CS0 [/CalGray << /WhitePoint \
                    [0.9505 1.0 1.089] >>] >>"
            .to_owned(),
        contents: Some((String::new(), b"q 10 0 0 10 0 0 cm /Im0 Do Q".to_vec())),
        ..base
    }
    .build()
}

/// A page painting an inline image that states `/I true`.
fn an_inline_smoothed_image(target: Target) -> Vec<u8> {
    let base = match target {
        Target::Two(_) => Conforming::part_two(),
        Target::Four(_) => Conforming::default(),
    };
    Conforming {
        resources: "/ColorSpace << /CS0 [/CalGray << /WhitePoint [0.9505 1.0 1.089] >>] >>"
            .to_owned(),
        contents: Some((
            String::new(),
            b"q 10 0 0 10 0 0 cm BI /W 1 /H 1 /CS /CS0 /BPC 8 /I true ID \x00 EI Q".to_vec(),
        )),
        ..base
    }
    .build()
}

/// What a shipped profile contributes at `target`, as the command line and a window fold it in.
fn authorised_by(profile: &str, target: Target) -> Authorisations {
    pdf_archive_convert::Configuration::read(
        named(profile).expect("a shipped profile").text,
        target,
    )
    .expect("a shipped profile reads")
    .authorisations(target)
}

#[test]
fn both_shipped_profiles_authorise_image_smoothing_at_both_parts() {
    for profile in ["at-least-a-scan", "as-shown"] {
        for target in TARGETS {
            assert!(
                authorised_by(profile, target).grants(Loss::ImageSmoothing),
                "{profile} at {target}"
            );
        }
    }
}

#[test]
fn a_smoothed_image_converts_under_each_profile_with_the_loss_named() {
    for profile in ["at-least-a-scan", "as-shown"] {
        for target in TARGETS {
            let source = a_smoothed_image(target);
            let (report, output) = convert(&source, target, authorised_by(profile, target));
            let output = written(&report, output);
            assert!(
                String::from_utf8_lossy(&output).contains("/Interpolate false"),
                "{profile} at {target}: the entry is written false"
            );
            assert_eq!(
                holds(&output, target).verdict(),
                Verdict::Conforms,
                "{profile} at {target}"
            );
            assert_eq!(
                decision(&report, "graphics/image-interpolation-is-off"),
                Decision::Authorised {
                    losses: Losses::one(Loss::ImageSmoothing),
                    rewrite: Rewrite::InterpolationOff,
                },
                "{profile} at {target}"
            );
            let packet = String::from_utf8(document_packet(&output)).expect("the packet is UTF-8");
            assert!(
                packet.contains("had /Interpolate set to false; loss image-smoothing: image 6 0 R"),
                "{profile} at {target}: xmpMM:History in the file names the loss and the image"
            );
        }
    }
}

const INLINE: &str = "graphics/inline-image-interpolation-is-off";

/// The owner's `A978`: under `as-shown` the inline image's `/I` is written false inside its `BI`
/// dictionary at the loss `image-smoothing`, the history naming the stream, and no byte of the
/// content stream outside the `BI`…`ID` span moves — the samples included.
#[test]
fn an_inline_images_interpolation_is_written_false_under_as_shown() {
    for target in TARGETS {
        let source = an_inline_smoothed_image(target);
        let (report, output) = convert(&source, target, authorised_by("as-shown", target));
        assert_eq!(
            decision(&report, INLINE),
            Decision::Authorised {
                losses: Losses::one(Loss::ImageSmoothing),
                rewrite: Rewrite::InlineInterpolationOff,
            },
            "as-shown at {target}"
        );
        let output = written(&report, output);
        assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
        assert!(conversion(&report).photographed.is_empty(), "no photograph");
        assert_eq!(
            page_contents(&output),
            vec![b"q 10 0 0 10 0 0 cm BI /W 1 /H 1 /CS /CS0 /BPC 8 /I false ID \x00 EI Q".to_vec()],
            "as-shown at {target}: `true` became `false` and nothing else moved"
        );
        let packet = String::from_utf8(document_packet(&output)).expect("the packet is UTF-8");
        assert!(
            packet.contains(
                "1 inline image(s) had /I set to false inside their content stream; \
                 loss image-smoothing: stream"
            ),
            "as-shown at {target}: the history names the loss and the stream"
        );
    }
}

/// A profile that grants the photograph and not `image-smoothing` has the photograph for its answer:
/// ISO 19005-2 section 6.2.8.1 and ISO 19005-4 section 6.2.7.1 bind the key where an image states
/// it, and the photograph holds one image whose dictionary states no `/Interpolate`.
#[test]
fn an_inline_images_interpolation_is_photographed_where_the_smoothing_may_not_go() {
    let mut authorised = Authorisations::default();
    authorised.authorise(Loss::PageAsImage);
    authorised.authorise(Loss::TextAsImage);
    for target in TARGETS {
        let source = an_inline_smoothed_image(target);
        let (report, output) = convert(&source, target, authorised);
        let Decision::Authorised { losses, .. } = decision(&report, INLINE) else {
            panic!("{target}: {:?}", decision(&report, INLINE));
        };
        assert!(
            losses.iter().eq([Loss::TextAsImage, Loss::PageAsImage]),
            "{}",
            losses.words()
        );
        let output = output.expect("a file is written");
        assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
        let pages = &conversion(&report).photographed;
        assert_eq!(pages.len(), 1, "{pages:?}");
        assert!(pages[0].anywhere);
        assert!(pages[0].text.is_empty(), "a page showing no text");
    }
}

/// The profile's answer at this site is `["discard", "picture:page"]`, so the key is written false
/// inside the content stream first and the page keeps its text; the picture is for a stream that
/// cannot be written (ADR 9870).
#[test]
fn an_inline_images_interpolation_is_written_false_before_any_picture_is_taken() {
    for target in TARGETS {
        let source = an_inline_smoothed_image(target);
        let text = named("at-least-a-scan").expect("a shipped profile").text;
        let config = pdf_archive_convert::Configuration::read(text, target).expect("it reads");
        let plan = ArchivePlan {
            authorised: config.everywhere(),
            stopped: config.stopped(target),
            ..plan_from(text, target)
        };
        let (report, output) = convert_with_plan(&source, &plan);
        assert_eq!(
            decision(&report, INLINE),
            Decision::Authorised {
                losses: Losses::one(Loss::ImageSmoothing),
                rewrite: Rewrite::InlineInterpolationOff,
            },
            "at-least-a-scan at {target}"
        );
        let output = written(&report, output);
        assert_eq!(holds(&output, target).verdict(), Verdict::Conforms);
        assert!(conversion(&report).photographed.is_empty(), "no picture");
    }
}
