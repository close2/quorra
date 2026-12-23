//! What an output intent this conversion adds does to the page this renderer draws, and that the
//! sentence the report carries for it says so (`doc/adr/2691`).
//!
//! ISO 19005-2 and ISO 19005-4 section 6.2.4.3 license a device colour space through a PDF/A
//! output intent whose destination profile is of that space's family, and a conforming reader
//! colour-manages the space through that profile. Where the file stated none, the source was drawn
//! without one: `DeviceRGB` as this processor's own sRGB (ADR 0009), and `DeviceCMYK` through its
//! assumed process inks (ADR 0263). The shipped sRGB profile draws the first to within a level of
//! 255, and so does the profile this program writes of the second (ADR 2700); the shipped real
//! press, which only a profile accepting an assumed press is given (ADR 2701), moves it, and the
//! report's sentence — `doc/adr/0927`'s condition on the rewrite — has to say which happened.

use super::*;

/// ISO 19005-2 section 6.2.4.3's `DeviceCMYK` row.
const CMYK_ROW_PART_TWO: &str = "graphics/device-cmyk-needs-a-default-or-a-cmyk-output-intent";

/// ISO 19005-4 section 6.2.4.3's `DeviceCMYK` row.
const CMYK_UNDER_PART_FOUR: &str =
    "graphics/device-cmyk-needs-a-default-a-blending-space-or-a-cmyk-output-intent";

/// ISO 19005-2 section 6.2.4.3's `DeviceRGB` row.
const RGB_ROW_PART_TWO: &str = "graphics/device-rgb-needs-a-default-or-an-rgb-output-intent";

/// The page as this program's window draws it at 72 dots to the inch.
fn drawn(bytes: &[u8]) -> pdf_render::Raster {
    let document = Document::open_with_limits(bytes.to_vec(), Limits::DEFAULT).expect("it opens");
    let page = pdf_model::Pages::new(&document)
        .get(0)
        .expect("a first page");
    pdf_transform::render::render_page(
        &document,
        &page,
        &pdf_model::view::ViewState::of(&document),
        &pdf_model::content::FontCache::new(),
        &mut render_cpu::CpuRasterizer::new(),
        pdf_transform::render::Drawing {
            size: pdf_transform::render::Sizing::Dpi(72.0),
            page_box: None,
            annotations: true,
        },
        &Budget::default(),
    )
    .expect("the page draws")
    .raster
}

/// The largest difference of one channel between the two pages' pixels.
fn largest_difference(source: &[u8], output: &[u8]) -> u8 {
    let (before, after) = (drawn(source), drawn(output));
    assert_eq!((before.width, before.height), (after.width, after.height));
    before
        .data
        .iter()
        .zip(&after.data)
        .map(|(a, b)| a.abs_diff(*b))
        .max()
        .unwrap_or(0)
}

/// A part 2 page stating no output intent whose content is `contents`.
fn part_two_drawing(contents: &str) -> Vec<u8> {
    Conforming {
        contents: Some((String::new(), contents.as_bytes().to_vec())),
        ..Conforming::part_two()
    }
    .build()
}

/// Four ramps of 256 steps each, across the page: grey, then red, green and blue alone.
fn device_rgb_ramps() -> String {
    let mut contents = String::new();
    for (bottom, weights) in
        [0u8, 50, 100, 150]
            .into_iter()
            .zip([[1u8, 1, 1], [1, 0, 0], [0, 1, 0], [0, 0, 1]])
    {
        for step in 0..256u16 {
            let value = f32::from(step) / 255.0;
            let [red, green, blue] = weights.map(|weight| value * f32::from(weight));
            let left = f32::from(step) * 0.75;
            let _ = writeln!(
                contents,
                "{red} {green} {blue} rg {left} {bottom} 0.75 50 re f"
            );
        }
    }
    contents
}

/// The sentence the report states for `row`, which has to be the output intent's.
fn intent_sentence(report: &Converted, row: &str) -> &'static str {
    let Decision::Stated {
        rewrite,
        reinterprets,
    } = decision(report, row)
    else {
        panic!("a statement: {:?}", decision(report, row));
    };
    assert_eq!(rewrite, Rewrite::OutputIntent);
    reinterprets
}

#[test]
fn the_shipped_rgb_intent_draws_every_device_rgb_colour_within_a_level_and_says_so() {
    // The shipped sRGB profile's primaries are the sRGB standard's, rounded to the profile's
    // s15Fixed16 numbers, and its curves are sampled; what is left of that, through this
    // renderer's route out of a profile, is at most one level (`colorspace_cos`, ADR 2691).
    let source = part_two_drawing(&device_rgb_ramps());
    let (report, output) = convert(&source, Target::Two(Level::B), Authorisations::default());
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    let sentence = intent_sentence(&report, RGB_ROW_PART_TWO);
    assert!(
        sentence.contains("already showed those colours"),
        "{sentence}"
    );
    let largest = largest_difference(&source, &output);
    assert!(largest <= 1, "a DeviceRGB colour moved by {largest} levels");
}

/// Four ramps of 256 steps of one ink each, then a grid of every ink at five levels each.
fn device_cmyk_patches() -> String {
    let mut contents = String::new();
    for (ink, bottom) in [0u8, 40, 80, 120].into_iter().enumerate() {
        for step in 0..256u16 {
            let mut inks = [0.0f32; 4];
            inks[ink] = f32::from(step) / 255.0;
            let [c, m, y, k] = inks;
            let left = f32::from(step) * 0.75;
            let _ = writeln!(contents, "{c} {m} {y} {k} k {left} {bottom} 0.75 40 re f");
        }
    }
    let levels = [0.0f32, 0.25, 0.5, 0.75, 1.0];
    // 625 patches, 25 to a row of 7.5 points, the rows 6 points apart above the ramps.
    let mut patches =
        (0u16..625).map(|at| (f32::from(at % 25) * 7.5, 160.0 + 6.0 * f32::from(at / 25)));
    for c in levels {
        for m in levels {
            for y in levels {
                for k in levels {
                    let Some((left, bottom)) = patches.next() else {
                        return contents;
                    };
                    let _ = writeln!(contents, "{c} {m} {y} {k} k {left} {bottom} 7.5 6 re f");
                }
            }
        }
    }
    contents
}

/// A source stating no output intent whose content is `contents`, for `target`.
fn drawing_for(target: Target, contents: &str) -> Vec<u8> {
    let base = match target {
        Target::Two(_) => Conforming::part_two(),
        Target::Four(_) => Conforming::default(),
    };
    Conforming {
        contents: Some((String::new(), contents.as_bytes().to_vec())),
        ..base
    }
    .build()
}

/// The `DeviceCMYK` row of `target`'s part.
fn cmyk_row(target: Target) -> &'static str {
    match target {
        Target::Two(_) => CMYK_ROW_PART_TWO,
        Target::Four(_) => CMYK_UNDER_PART_FOUR,
    }
}

/// The two targets the census converts to.
const TARGETS: [Target; 2] = [Target::Two(Level::B), Target::Four(Flavour::Plain)];

#[test]
fn the_assumed_inks_intent_draws_every_device_cmyk_colour_within_a_level_and_says_so() {
    // A file naming no press was drawn through this renderer's assumed inks (ADR 0263), and the
    // profile this conversion writes for it is those inks sampled at the renderer's own press grid
    // (`pdf_colour::colour::assumed_inks_profile`, ADR 2700), so the archive draws as the source did.
    for target in TARGETS {
        let source = drawing_for(target, &device_cmyk_patches());
        let (report, output) = convert(&source, target, Authorisations::default());
        let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
        let sentence = intent_sentence(&report, cmyk_row(target));
        assert!(
            sentence.contains("already showed those colours")
                && sentence.contains("not a physical press"),
            "{sentence}"
        );
        let largest = largest_difference(&source, &output);
        assert!(
            largest <= 1,
            "a DeviceCMYK colour moved by {largest} levels"
        );
    }
}

#[test]
fn where_an_assumed_press_is_authorised_the_shipped_press_moves_the_drawing_and_says_so() {
    // A cyan this renderer drew through its assumed inks, and the press the shipped GRACoL profile
    // describes, are different colours: the report may not claim this renderer showed it so
    // (`postscript_type4_many_outputs`, `issue9940`, ADR 2691). Only a profile that accepts an
    // assumed real press gets that press (A780, ADR 2701).
    //
    // The inks' sixteen corners are that press evaluated at them (ADR 6517), so full cyan draws
    // alike on both sides, and the colours part between the corners, where the window draws a
    // straight line and the press its own tables. The press's cyan lies outside sRGB, its red at 0
    // from about 70 % of the ramp (ADR 2691), so at three-quarter cyan the window keeps a quarter
    // of paper's red, 255 / 4, about 64 levels, and the press keeps none.
    let mut authorised = Authorisations::default();
    authorised.authorise(Loss::PressAssumed);
    for target in TARGETS {
        let source = drawing_for(target, "0.75 0 0 0 k 0 0 200 200 re f");
        let (report, output) = convert(&source, target, authorised);
        let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
        let sentence = intent_sentence(&report, cmyk_row(target));
        assert!(
            !sentence.contains("already showed") && sentence.contains("assumed process inks"),
            "{sentence}"
        );
        assert!(
            sentence.contains("this program ships") && sentence.contains("--output-intent-profile"),
            "{sentence}"
        );
        assert!(
            largest_difference(&source, &output) > 1,
            "the sentence says the drawing moves, and it does"
        );
    }
}

/// The four shipped profiles that write a CMYK output intent for colour nobody characterised.
const PROFILES: [(&str, &str); 4] = [
    (
        "at-least-a-scan",
        include_str!("../../../../doc/profiles/at-least-a-scan.toml"),
    ),
    (
        "as-shown",
        include_str!("../../../../doc/profiles/as-shown.toml"),
    ),
    (
        "no-data-loss",
        include_str!("../../../../doc/profiles/no-data-loss.toml"),
    ),
    (
        "state-every-loss",
        include_str!("../../../../doc/profiles/state-every-loss.toml"),
    ),
];

/// Converts `source` to `target` under the shipped profile `text`, as `--config` would.
fn convert_under(source: &[u8], text: &str, target: Target) -> (Converted, Option<Vec<u8>>) {
    let config = pdf_archive_convert::Configuration::read(text, target).expect("the profile reads");
    let plan = ArchivePlan {
        authorised: config.everywhere(),
        stopped: config.stopped(target),
        ..plan_from(text, target)
    };
    let sinks = MemorySinks::new();
    let report = pdf_archive_convert::convert(
        &plan,
        &[&Source::new(source.to_vec())],
        &sinks,
        &Policy::default(),
        &Budget::default(),
    )
    .expect("the conversion applies");
    let output = sinks.into_outputs().pop().map(|(_, bytes)| bytes);
    (report, output)
}

#[test]
fn each_shipped_profile_states_the_inks_the_window_drew_the_page_through() {
    // An archive shows what the screen showed (`doc/profiles/README.md`), so the intent is the inks
    // this renderer drew the source through, and a real press is an operator's to name
    // (`doc/adr/9846`).
    for (name, text) in PROFILES {
        for target in TARGETS {
            let source = drawing_for(target, "0.2 0.4 0.6 0.1 k 0 0 200 200 re f");
            let (report, _) = convert_under(&source, text, target);
            let sentence = intent_sentence(&report, cmyk_row(target));
            assert!(
                !sentence.contains("this program ships")
                    && sentence.contains("not a physical press"),
                "{name} at {target:?}: {sentence}"
            );
        }
    }
}

#[test]
fn the_two_pdf_js_documents_the_shipped_press_moved_draw_as_their_sources_under_as_shown() {
    // Both paint in DeviceCMYK and state no profile; under the shipped real press the first moved
    // by up to 76 levels in every pixel and the second by 7 (ADR 2691 section 1).
    let (_, text) = PROFILES[1];
    for path in [
        "doc/pdf.js/test/pdfs/postscript_type4_many_outputs.pdf",
        "doc/pdf.js/test/pdfs/issue9940.pdf",
    ] {
        let full = format!("{}/../../{path}", env!("CARGO_MANIFEST_DIR"));
        let Ok(source) = std::fs::read(&full) else {
            eprintln!("{path} is not checked out; not checked");
            continue;
        };
        for target in TARGETS {
            let (report, output) = convert_under(&source, text, target);
            let output =
                output.unwrap_or_else(|| panic!("{path}: {}", conversion(&report).render()));
            let largest = largest_difference(&source, &output);
            assert!(
                largest <= 1,
                "{path} at {target:?} moved by {largest} levels"
            );
        }
    }
}

#[test]
fn a_cmyk_intent_the_operator_supplied_is_named_as_their_press() {
    let target = Target::Two(Level::B);
    let sinks = MemorySinks::new();
    let mut plan = plan_from("", target);
    plan.profile = Some(std::sync::Arc::from(PRESS));
    let report = pdf_archive_convert::convert(
        &plan,
        &[&Source::new(part_two_drawing("1 0 0 0 k 0 0 200 200 re f"))],
        &sinks,
        &Policy::default(),
        &Budget::default(),
    )
    .expect("the conversion applies");
    let sentence = intent_sentence(&report, CMYK_ROW_PART_TWO);
    assert!(
        sentence.contains("you supplied") && sentence.contains("assumed process inks"),
        "{sentence}"
    );
    assert!(!sentence.contains("already showed"), "{sentence}");
}

#[test]
fn a_cmyk_profile_the_file_already_held_keeps_the_sentence_it_was_drawn_through() {
    // A press-condition intent (§14.11.5's `GTS_PDFX`) is not the PDF/A one the row asks for, so
    // the conversion adds one naming the same profile object, as ISO 19005-2 section 6.2.3 requires.
    // The source was already drawn through that profile, so nothing this renderer showed moves.
    let mut hex = String::new();
    for byte in PRESS {
        let _ = write!(hex, "{byte:02X}");
    }
    hex.push('>');
    let source = Conforming {
        catalog: "/OutputIntents [7 0 R]".to_owned(),
        objects: vec![
            format!(
                "<< /N 4 /Filter /ASCIIHexDecode /Length {} >> stream\n{hex}\nendstream",
                hex.len()
            ),
            "<< /Type /OutputIntent /S /GTS_PDFX /OutputConditionIdentifier (Custom) \
             /DestOutputProfile 6 0 R >>"
                .to_owned(),
        ],
        contents: Some((String::new(), b"1 0 0 0 k 0 0 200 200 re f".to_vec())),
        ..Conforming::part_two()
    }
    .build();
    let (report, output) = convert(&source, Target::Two(Level::B), Authorisations::default());
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    let sentence = intent_sentence(&report, CMYK_ROW_PART_TWO);
    assert!(
        sentence.contains("already showed those colours"),
        "{sentence}"
    );
    let largest = largest_difference(&source, &output);
    assert!(
        largest <= 1,
        "a DeviceCMYK colour moved by {largest} levels"
    );
}

/// The red, green and blue of the pixel at `x`, `y` points from the top left of a page drawn at
/// 72 dots to the inch, so one point is one pixel.
fn pixel(raster: &pdf_render::Raster, x: u32, y: u32) -> [f64; 3] {
    assert_eq!(raster.format, pdf_render::RasterFormat::Rgba8);
    let width = usize::try_from(raster.width).expect("a width that fits in memory");
    let pixels: &[[u8; 4]] = raster.data.as_chunks::<4>().0;
    let row = pixels
        .chunks_exact(width)
        .nth(usize::try_from(y).expect("a row index"))
        .expect("a row inside the raster");
    let rgba = row[usize::try_from(x).expect("a column index")];
    [0, 1, 2].map(|channel| f64::from(rgba[channel]))
}

/// A 200-point page: across the top, an unmasked patch of `0 0 0 1 k`; across the bottom,
/// `0 0 0 1 k` painted through a `/Luminosity` soft mask whose group states `/CS /DeviceCMYK` and
/// paints `left` over its left half and `right` over its right.
fn black_through_a_cmyk_mask(target: Target, left: &str, right: &str) -> Vec<u8> {
    black_through_a_cmyk_mask_beside(target, left, right, "")
}

/// [`black_through_a_cmyk_mask`], with `beside` painted on the page first, outside every group.
fn black_through_a_cmyk_mask_beside(
    target: Target,
    left: &str,
    right: &str,
    beside: &str,
) -> Vec<u8> {
    let base = match target {
        Target::Two(_) => Conforming::part_two(),
        Target::Four(_) => Conforming::default(),
    };
    Conforming {
        resources: "/ExtGState << /M << /Type /ExtGState /SMask << /Type /Mask /S /Luminosity \
                    /G 6 0 R >> >> >>"
            .to_owned(),
        binary_objects: vec![stream(
            "/Type /XObject /Subtype /Form /BBox [0 0 200 100] /Group << /S /Transparency \
             /CS /DeviceCMYK >> /Resources << >>",
            format!("{left} 0 0 100 100 re f\n{right} 100 0 100 100 re f\n").as_bytes(),
        )],
        contents: Some((
            String::new(),
            format!("{beside}0 0 0 1 k 0 100 200 100 re f\nq /M gs 0 0 0 1 k 0 0 200 100 re f Q\n")
                .into_bytes(),
        )),
        ..base
    }
    .build()
}

/// The mask value a masked pixel `masked` implies, over the page's white, for the unmasked
/// black `black` of the same page: §11.3.7.2's `Normal` with the mask as the source's alpha,
/// solved for the alpha, in the channel the two differ most.
fn mask_of(masked: [f64; 3], black: [f64; 3]) -> f64 {
    let (spread, channel) = (0..3)
        .map(|channel| (255.0 - black[channel], channel))
        .fold(
            (0.0, 0),
            |most, next| if next.0 > most.0 { next } else { most },
        );
    (255.0 - masked[channel]) / spread
}

/// The mask values `bytes` draws under its left and right halves.
fn masks_drawn(bytes: &[u8]) -> [f64; 2] {
    let page = drawn(bytes);
    let black = pixel(&page, 100, 50);
    [50, 150].map(|x| mask_of(pixel(&page, x, 150), black))
}

#[test]
fn a_cmyk_ink_masks_the_same_in_the_source_and_under_the_assumed_inks_intent() {
    // §11.5.3 takes a mask group's luminosity "depending on the group's colour space", and this
    // reader takes its device branch in every space (the owner's A23, ADR 2552): EXAMPLE 2's
    // `1 − min(1, 0.3 C + 0.59 M + 0.11 Y + K)` of the four components composited. Half black,
    // and a mixed ink whose sum is 0.25, mask by 0.5 and 0.75 in the source, where the group is
    // `DeviceCMYK` itself, and in the archive, where section 6.2.4.3 of both parts makes it the
    // intent's profile — a CMYK colour is the same four numbers in either.
    for target in TARGETS {
        let source = black_through_a_cmyk_mask(target, "0 0 0 0.5 k", "0.25 0.25 0.25 0 k");
        let (report, output) = convert(&source, target, Authorisations::default());
        let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
        let sentence = intent_sentence(&report, cmyk_row(target));
        assert!(sentence.contains("soft mask"), "{sentence}");
        for bytes in [&source, &output] {
            let drew = masks_drawn(bytes);
            for (mask, wanted) in drew.iter().zip([0.5, 0.75]) {
                assert!(
                    (mask - wanted).abs() < 0.01,
                    "{target:?}: the mask drew {drew:?} where §11.5.3's device branch is 0.5 and 0.75"
                );
            }
        }
    }
}

#[test]
fn a_grey_painted_into_a_cmyk_mask_masks_by_its_grey_in_the_source_and_the_archive() {
    // A `DeviceGray` 0.5 painted into a `DeviceCMYK` mask group. In the source the group is a
    // device space, and §10.4.2.3's conversion — "black = 1.0 − gray" with the other three zero
    // — composed with EXAMPLE 2 gives the grey back: 0.5. In the archive the group is the intent's
    // profile, and ISO 19005-2 and ISO 19005-4 section 6.2.4.3 convert a `DeviceGray` colour in a
    // PDF/A file under a CMYK intent to CMYK by that same classic method before the profile, which
    // this reader follows (the owner's A788, ADR 2712): the grey is black ink alone, and the mask
    // is 0.5 again. The sentence the conversion carries says so. No `/DefaultGray` is written
    // beside a grey that composites in four components; every grey here is inside the mask's
    // group, whose `CS` §11.5.3 composites it in whether or not the group is isolated, so no grey
    // moves and the grey rows are no loss (`doc/adr/4188`).
    for target in TARGETS {
        let source = black_through_a_cmyk_mask(target, "0.5 g", "0.5 g");
        let (report, output) = convert(&source, target, Authorisations::default());
        assert!(
            !conversion(&report).decided.iter().any(|decided| matches!(
                decided.decision,
                Decision::Authorised { losses, .. } | Decision::Unauthorised { losses, .. }
                    if losses.contains(Loss::GreyAsThePressBlack)
            )),
            "{target:?}: no grey moved, so no row names the loss"
        );
        let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
        let sentence = intent_sentence(&report, cmyk_row(target));
        assert!(
            sentence.contains("black ink alone") && sentence.contains("soft mask"),
            "{sentence}"
        );
        let [before, _] = masks_drawn(&source);
        let [after, _] = masks_drawn(&output);
        assert!(
            (before - 0.5).abs() < 0.01,
            "{target:?}: the source masked by {before}"
        );
        assert!(
            (after - before).abs() < 0.01,
            "{target:?}: the archive masked by {after}, the source by {before}"
        );
    }
}

#[test]
fn a_grey_on_the_page_beside_a_cmyk_mask_is_the_loss_grey_as_the_press_black() {
    // The same mask, and a `0.5 g` patch painted on the page, outside every group. The grey in the
    // mask still withholds the `/DefaultGray`, so the intent alone draws the patch as the press's
    // black ink where the source drew the sRGB grey: the loss `grey-as-the-press-black`, which a
    // caller authorises (ADR 4146, narrowed by ADR 4188).
    for target in TARGETS {
        let source =
            black_through_a_cmyk_mask_beside(target, "0.5 g", "0.5 g", "0.5 g 0 0 1 1 re f\n");
        let (_, output) = convert(&source, target, Authorisations::default());
        assert!(
            output.is_none(),
            "{target:?}: the loss is not authorised by default"
        );
        let authorised = Authorisations {
            grey_as_the_press_black: true,
            ..Authorisations::default()
        };
        let (report, output) = convert(&source, target, authorised);
        assert!(
            conversion(&report).decided.iter().any(|decided| matches!(
                decided.decision,
                Decision::Authorised { losses, .. }
                    if losses == Losses::one(Loss::GreyAsThePressBlack)
            )),
            "{target:?}: the grey row names the loss"
        );
        let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
        let [before, _] = masks_drawn(&source);
        let [after, _] = masks_drawn(&output);
        assert!(
            (after - before).abs() < 0.01,
            "{target:?}: the archive masked by {after}, the source by {before}"
        );
    }
}

#[test]
fn a_grey_on_the_page_beside_a_cmyk_mask_painting_no_grey_keeps_its_default() {
    // The `DeviceCMYK` mask group paints ink alone, so no grey is composited in four components,
    // and the grey on the page takes the `/DefaultGray` of the window's grey, a statement and no
    // loss (ADR 4066; the survey records the mask group's blending, ADR 4188).
    for target in TARGETS {
        let source = black_through_a_cmyk_mask_beside(
            target,
            "0 0 0 0.5 k",
            "0 0 0 0.5 k",
            "0.5 g 0 0 1 1 re f\n",
        );
        let (report, output) = convert(&source, target, Authorisations::default());
        assert!(
            conversion(&report).decided.iter().any(|decided| matches!(
                decided.decision,
                Decision::Stated {
                    rewrite: Rewrite::DefaultGray,
                    ..
                }
            )),
            "{target:?}: the grey rows state the default"
        );
        let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
        assert!(
            largest_difference(&source, &output) <= 1,
            "{target:?}: the archive draws as its source"
        );
    }
}

#[test]
fn a_page_blending_in_device_cmyk_draws_as_its_source_under_the_assumed_inks() {
    // §11.4.7's page group stating `/CS /DeviceCMYK` composites the page in four components with
    // and without the intent: the assumed inks as this renderer's own press in the source, and the
    // profile written of them in the archive (§11.7.2's redefinition of `DeviceCMYK`). Multiply
    // and a constant alpha over five inks put each overlap through §11.3's arithmetic, and the two
    // presses agree to the level the profile was sampled to (`doc/adr/2700`), so the blending space
    // is not what moves a transparent page (`doc/adr/2708`).
    let inks = [
        "0 0 0 0",
        "1 0 0 0",
        "0 1 0 0",
        "0 0 1 0",
        "0.2 0.4 0.6 0.3",
    ];
    let mut contents = String::new();
    for (at, ink) in inks.iter().enumerate() {
        let _ = writeln!(contents, "{ink} k 0 {} 200 40 re f", at * 40);
    }
    for (at, ink) in inks.iter().enumerate() {
        let _ = writeln!(contents, "q /B gs {ink} k {} 0 40 200 re f Q", at * 40);
    }
    for target in TARGETS {
        let base = match target {
            Target::Two(_) => Conforming::part_two(),
            Target::Four(_) => Conforming::default(),
        };
        let source = Conforming {
            page: "/Group << /S /Transparency /CS /DeviceCMYK >>".to_owned(),
            resources: "/ExtGState << /B << /Type /ExtGState /BM /Multiply /ca 0.7 >> >>"
                .to_owned(),
            contents: Some((String::new(), contents.clone().into_bytes())),
            ..base
        }
        .build();
        let (report, output) = convert(&source, target, Authorisations::default());
        let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
        let largest = largest_difference(&source, &output);
        assert!(
            largest <= 1,
            "{target:?}: a composite moved by {largest} levels"
        );
    }
}

/// The `as-shown` profile, which archives what this viewer's window showed of each page.
const AS_SHOWN: &str = include_str!("../../../../doc/profiles/as-shown.toml");

#[test]
fn a_page_painting_device_rgb_and_device_cmyk_draws_as_its_source_at_part_two() {
    // A page drawing in both device families takes the sRGB intent (ADR 1153), and its
    // `DeviceCMYK` marks then take the `/DefaultCMYK` ISO 19005-2 section 6.2.4.3 admits, which
    // §8.6.5.6 says "shall be used". The source drew them through this renderer's assumed inks
    // (ADR 0263), so the default the archive draws them through has to be those inks, which the
    // inks' `ICCBased` profile states to a level (ADR 2700), and not §10.4.2.5's formula, which
    // puts process magenta at (255, 0, 255) where the inks drew (230, 0, 126): the shipped press
    // evaluated at that corner under Table 51's relative colorimetric intent with black point
    // compensation (ADR 6517).
    let source = part_two_drawing(
        "1 0 0 rg 0 0 100 200 re f 0 1 0 0 k 100 0 100 100 re f 0 0 0 1 k 100 100 100 100 re f",
    );
    let target = Target::Two(Level::B);
    let (report, output) = convert_under(&source, AS_SHOWN, target);
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    let largest = largest_difference(&source, &output);
    assert!(
        largest <= 1,
        "a DeviceCMYK mark moved by {largest} levels: {:?}",
        decision(&report, CMYK_ROW_PART_TWO)
    );
}

#[test]
fn a_grey_beside_a_cmyk_intent_draws_as_its_source() {
    // A document whose unlicensed device colour is `DeviceCMYK` alone takes a CMYK intent
    // (ADR 1153), and under one ISO 19005-2 section 6.2.4.3 has a conforming reader draw
    // `DeviceGray` as the press's black ink alone, as this renderer does (ADR 2712), where the
    // source drew `0 g` as (0, 0, 0). The subclause's first licence, a device independent
    // `/DefaultGray`, outranks that rule (§8.6.5.6, ADR 2765), so the archive can draw the grey
    // the window drew.
    let source = part_two_drawing(
        "0 0 0 1 k 0 0 200 100 re f 0 g 0 100 100 100 re f 0.5 g 100 100 100 100 re f",
    );
    for (name, text) in PROFILES {
        let target = Target::Two(Level::B);
        let (report, output) = convert_under(&source, text, target);
        let output = output.unwrap_or_else(|| panic!("{name}: {}", conversion(&report).render()));
        let (before, after) = (drawn(&source), drawn(&output));
        for (x, y) in [(50, 50), (150, 50)] {
            let (was, is) = (pixel(&before, x, y), pixel(&after, x, y));
            let moved = was
                .iter()
                .zip(&is)
                .map(|(a, b)| (a - b).abs())
                .fold(0.0, f64::max);
            assert!(
                moved <= 1.0,
                "{name}: the grey at ({x}, {y}) drew {was:?} and draws {is:?}: {}",
                conversion(&report).render()
            );
        }
    }
}

/// The data of the tag `signature` in an ICC profile, by its tag table (ICC.1 section 6.3).
fn tag_data(profile: &mut [u8], signature: [u8; 4]) -> &mut [u8] {
    let count = u32::from_be_bytes(profile[128..132].try_into().expect("a tag count"));
    let (offset, size) = profile[132..]
        .as_chunks::<12>()
        .0
        .iter()
        .take(usize::try_from(count).expect("a count"))
        .find(|entry| entry[..4] == signature)
        .map(|entry| {
            let field = |bytes: &[u8]| {
                let bytes: [u8; 4] = bytes.try_into().expect("four bytes");
                usize::try_from(u32::from_be_bytes(bytes)).expect("a field")
            };
            (field(&entry[4..8]), field(&entry[8..12]))
        })
        .expect("the profile states the tag");
    let end = offset.checked_add(size).expect("inside the profile");
    &mut profile[offset..end]
}

/// The shipped sRGB profile with its three colorant tags restated as Adobe RGB (1998)'s
/// primaries adapted to D50 — the values Adobe's own profile of that space states — and its
/// profile identifier cleared, since the bytes it was computed over have changed.
fn wider_rgb_profile() -> Vec<u8> {
    let mut profile = SRGB.to_vec();
    for (signature, xyz) in [
        (b"rXYZ", [0.6097, 0.3111, 0.0195]),
        (b"gXYZ", [0.2053, 0.6257, 0.0609]),
        (b"bXYZ", [0.1492, 0.0632, 0.7446]),
    ] {
        // ICC.1 section 5.1.11's s15Fixed16Number, after the `XYZType`'s eight-byte header.
        let values = &mut tag_data(&mut profile, *signature)[8..20];
        for (slot, value) in values.as_chunks_mut::<4>().0.iter_mut().zip(xyz) {
            #[expect(
                clippy::cast_possible_truncation,
                reason = "a colorant's component lies in 0..1, far inside an i32 of 1/65536ths"
            )]
            let fixed = (value * 65536.0_f64).round() as i32;
            *slot = fixed.to_be_bytes();
        }
    }
    profile[84..100].fill(0);
    profile
}

#[test]
fn an_rgb_intent_the_operator_supplied_says_the_drawing_moves_where_it_does() {
    // The source's DeviceRGB was drawn as sRGB (ADR 0009) and the output's through the intent of
    // the same component count, so a supplied RGB profile with Adobe RGB's wider primaries moves
    // the green ramp, and the sentence says so instead of "already showed" (ADR 4067).
    let target = Target::Two(Level::B);
    let source = part_two_drawing(&device_rgb_ramps());
    let mut plan = plan_from("", target);
    plan.profile = Some(std::sync::Arc::from(wider_rgb_profile()));
    let sinks = MemorySinks::new();
    let report = pdf_archive_convert::convert(
        &plan,
        &[&Source::new(source.clone())],
        &sinks,
        &Policy::default(),
        &Budget::default(),
    )
    .expect("the conversion applies");
    let output = sinks.into_outputs().pop().map_or_else(
        || panic!("{}", conversion(&report).render()),
        |(_, bytes)| bytes,
    );
    let sentence = intent_sentence(&report, RGB_ROW_PART_TWO);
    assert!(!sentence.contains("already showed"), "{sentence}");
    assert!(
        sentence.contains("RGB one you supplied") && sentence.contains("differs from sRGB"),
        "{sentence}"
    );
    let largest = largest_difference(&source, &output);
    assert!(
        largest > 1,
        "the profile moves the drawing, which is what the sentence says: {largest}"
    );
}

/// The grey profile this program writes of its own grey, with its tone curve made linear: a
/// statement that a grey value is its luminance, where this renderer drew it as sRGB's encoding.
fn linear_grey_profile() -> Vec<u8> {
    let mut profile = include_bytes!("../../../../data/icc/quorra-srgb-grey.icc").to_vec();
    // ICC.1 section 6.5.3's `curveType`: the entry count after the type's eight bytes, then the
    // entries.
    let curve = tag_data(&mut profile, *b"kTRC");
    let count: [u8; 4] = curve[8..12].try_into().expect("a count");
    let last = u32::from_be_bytes(count)
        .checked_sub(1)
        .expect("a sampled curve");
    for (at, slot) in (0u32..).zip(curve[12..].as_chunks_mut::<2>().0.iter_mut()) {
        let value = at
            .checked_mul(65535)
            .and_then(|scaled| scaled.checked_div(last))
            .and_then(|value| u16::try_from(value).ok())
            .expect("at most 65535");
        *slot = value.to_be_bytes();
    }
    profile
}

#[test]
fn a_grey_intent_the_operator_supplied_says_the_drawing_moves_where_it_does() {
    // The source's DeviceGray was drawn as the sRGB grey of equal components and the output's
    // through the intent of one component, so a supplied grey profile whose tone curve is linear
    // moves every grey between black and white, and the sentence says so instead of "already
    // showed" (ADR 4067).
    let target = Target::Two(Level::B);
    let source = part_two_drawing("0.5 g 0 0 200 200 re f");
    let mut plan = plan_from("", target);
    plan.profile = Some(std::sync::Arc::from(linear_grey_profile()));
    let sinks = MemorySinks::new();
    let report = pdf_archive_convert::convert(
        &plan,
        &[&Source::new(source.clone())],
        &sinks,
        &Policy::default(),
        &Budget::default(),
    )
    .expect("the conversion applies");
    let output = sinks.into_outputs().pop().map_or_else(
        || panic!("{}", conversion(&report).render()),
        |(_, bytes)| bytes,
    );
    let sentence = intent_sentence(
        &report,
        "graphics/device-gray-needs-a-default-or-an-output-intent",
    );
    assert!(!sentence.contains("already showed"), "{sentence}");
    assert!(
        sentence.contains("grey one you supplied") && sentence.contains("tone curve differs"),
        "{sentence}"
    );
    let largest = largest_difference(&source, &output);
    assert!(
        largest > 1,
        "the profile moves the drawing, which is what the sentence says: {largest}"
    );
}
