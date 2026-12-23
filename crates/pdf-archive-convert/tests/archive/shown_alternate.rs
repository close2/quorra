//! An image whose alternate this viewer draws is written as that alternate (review 2390 Q04,
//! `doc/adr/4143`).
//!
//! ISO 32000-2 §8.9.5.4, as Errata Collection 3's Issue #79 amends it: step d) draws "the first
//! alternate containing an OC entry specifying that its content is visible" in place of a base
//! image stating no `/OC`, and step c) the `DefaultForPrinting` alternate in print. ISO 19005-4
//! section 6.2.7.1 removes `/Alternates`; where an alternate is what was drawn, removing the entry
//! alone draws the base instead.

use pdf_model::optional_content::Purpose;

use super::*;

/// A 1 × 1 `DeviceRGB` image of one colour, as an object body.
fn one_colour(rgb: [u8; 3], extra: &str) -> String {
    String::from_utf8_lossy(&stream(
        &format!(
            "/Type /XObject /Subtype /Image /Width 1 /Height 1 /ColorSpace /DeviceRGB \
             /BitsPerComponent 8 {extra} /Length 3"
        ),
        &rgb,
    ))
    .into_owned()
}

const BLUE: [u8; 3] = [0, 0, 255];
const RED: [u8; 3] = [255, 0, 0];
const GREEN: [u8; 3] = [0, 255, 0];

/// Whether red is the strongest channel by a clear margin, whatever the output intent does to it.
fn reddest([r, g, b]: [u8; 3]) -> bool {
    r > g.saturating_add(32) && r > b.saturating_add(32)
}

/// Whether blue is the strongest channel by a clear margin.
fn bluest([r, g, b]: [u8; 3]) -> bool {
    b > r.saturating_add(32) && b > g.saturating_add(32)
}

/// A page drawing image 6 over the whole page: blue, stating `alternates`, beside a red image 7,
/// an optional content group 8 that `on` decides, and a green image 9.
fn an_image_with(alternates: &str, on: bool) -> Vec<u8> {
    let state = if on { "/ON [8 0 R]" } else { "/OFF [8 0 R]" };
    Conforming {
        catalog: format!("/OCProperties << /OCGs [8 0 R] /D << /Name (Default) {state} >> >>"),
        objects: vec![
            one_colour(BLUE, &format!("/Alternates {alternates}")),
            one_colour(RED, ""),
            "<< /Type /OCG /Name (Red) >>".to_owned(),
            one_colour(GREEN, ""),
        ],
        resources: "/XObject << /Im0 6 0 R >>".to_owned(),
        contents: Some((String::new(), b"q 612 0 0 792 0 0 cm /Im0 Do Q".to_vec())),
        ..Conforming::default()
    }
    .build()
}

/// The colour at the middle of the page as this viewer draws it on screen.
fn middle(bytes: &[u8]) -> [u8; 3] {
    middle_for(bytes, Purpose::View)
}

/// The colour at the middle of the page as this viewer draws it for `purpose`: the default
/// configuration reapplied for it, which is where §8.9.5.4's step c) is taken in print.
fn middle_for(bytes: &[u8], purpose: Purpose) -> [u8; 3] {
    use pdf_render::Rasterizer as _;
    let document = Document::open(bytes.to_vec()).expect("document");
    let page = pdf_model::Pages::new(&document).get(0).expect("page");
    let mut state = pdf_model::view::ViewState::of(&document);
    state.set_purpose(purpose);
    let drawn = pdf_model::content::interpret_with(&document, &page, &state);
    let target =
        pdf_render::TargetSpec::for_page(&drawn.display_list, 0.1, 32 << 20).expect("target");
    let raster = render_cpu::CpuRasterizer::new()
        .rasterize(&drawn.display_list, target)
        .expect("raster");
    let width = usize::try_from(raster.width).expect("a width in memory");
    let height = usize::try_from(raster.height).expect("a height in memory");
    let pixel = raster
        .data
        .chunks_exact(width.saturating_mul(4))
        .nth(height / 2)
        .and_then(|row| row.as_chunks::<4>().0.get(width / 2))
        .expect("the middle pixel");
    [pixel[0], pixel[1], pixel[2]]
}

const ROW: &str = "graphics/no-image-alternates-or-opi";

#[test]
fn the_alternate_drawn_on_screen_and_paper_takes_the_base_images_place() {
    let source = an_image_with("[<< /Image 7 0 R /OC 8 0 R >>]", true);
    let drawn = middle(&source);
    assert!(
        reddest(drawn),
        "the source draws the red alternate: {drawn:?}"
    );
    let (report, output) = to_part_four(&source);
    assert!(
        matches!(
            decision(&report, ROW),
            Decision::Stated {
                rewrite: Rewrite::ImageAlternatesAndOpi,
                ..
            }
        ),
        "{:?}",
        decision(&report, ROW)
    );
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    let held = holds(&output, Target::Four(Flavour::Plain));
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    assert_eq!(
        middle(&output),
        drawn,
        "the archive draws what the source drew"
    );
}

#[test]
fn where_the_base_is_drawn_removing_the_entry_is_mechanical() {
    // The group is off, so step d) finds no visible alternate and step e) draws the base.
    let source = an_image_with("[<< /Image 7 0 R /OC 8 0 R >>]", false);
    let drawn = middle(&source);
    assert!(bluest(drawn), "the source draws the blue base: {drawn:?}");
    let (report, output) = to_part_four(&source);
    assert_eq!(
        decision(&report, ROW),
        Decision::Mechanical(Rewrite::ImageAlternatesAndOpi)
    );
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    assert_eq!(middle(&output), drawn);
}

#[test]
fn an_alternate_with_no_oc_is_never_shown_and_the_base_stays() {
    // Step d): "Alternates that have no OC entry shall not be shown."
    let source = an_image_with("[<< /Image 7 0 R >>]", true);
    let (report, output) = to_part_four(&source);
    assert_eq!(
        decision(&report, ROW),
        Decision::Mechanical(Rewrite::ImageAlternatesAndOpi)
    );
    assert!(bluest(middle(&output.expect("converts"))));
}

/// Converts `source` to part 4 with the loss `printed-rendition` authorised, or not.
fn with_printed_rendition(source: &[u8], authorised: bool) -> (Converted, Option<Vec<u8>>) {
    convert(
        source,
        Target::Four(Flavour::Plain),
        Authorisations {
            printed_rendition: authorised,
            ..Authorisations::default()
        },
    )
}

#[test]
fn screen_and_paper_drawing_different_renditions_keep_the_screens_at_the_loss_printed_rendition() {
    // On screen step d) draws the red alternate; in print step c) draws the green one, which is
    // DefaultForPrinting. ISO 19005-2 section 6.9 and ISO 19005-4 section 6.9 have a conforming
    // reader draw the file in the default configuration's state, print or screen, so the archive
    // holds the red one at the base's object and the green print is the loss (`doc/adr/4187`).
    let source = an_image_with(
        "[<< /Image 7 0 R /OC 8 0 R >> << /Image 9 0 R /DefaultForPrinting true >>]",
        true,
    );
    let shown = middle(&source);
    assert!(
        reddest(shown),
        "the source shows the red alternate: {shown:?}"
    );
    let printed = middle_for(&source, Purpose::Print);
    assert!(
        !reddest(printed) && !bluest(printed),
        "and prints the green one: {printed:?}"
    );
    let (report, output) = with_printed_rendition(&source, false);
    assert_eq!(
        decision(&report, ROW),
        Decision::Unauthorised {
            losses: Losses::one(Loss::PrintedRendition),
            rewrite: Rewrite::ImageAlternatesAndOpi,
        }
    );
    assert!(output.is_none(), "the loss is not authorised by default");
    let (report, output) = with_printed_rendition(&source, true);
    assert_eq!(
        decision(&report, ROW),
        Decision::Authorised {
            losses: Losses::one(Loss::PrintedRendition),
            rewrite: Rewrite::ImageAlternatesAndOpi,
        }
    );
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    let held = holds(&output, Target::Four(Flavour::Plain));
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    assert_eq!(
        middle(&output),
        shown,
        "the archive shows what the window showed"
    );
    assert_eq!(
        middle_for(&output, Purpose::Print),
        shown,
        "and prints it, where the source printed green"
    );
}

#[test]
fn where_the_screen_draws_the_base_and_paper_an_alternate_the_base_is_kept_at_the_same_loss() {
    // The group is off, so on screen step d) finds no visible alternate and the blue base is
    // drawn; in print step c) draws the green `DefaultForPrinting` alternate.
    let source = an_image_with(
        "[<< /Image 7 0 R /OC 8 0 R >> << /Image 9 0 R /DefaultForPrinting true >>]",
        false,
    );
    assert!(bluest(middle(&source)));
    let (report, output) = with_printed_rendition(&source, true);
    assert_eq!(
        decision(&report, ROW),
        Decision::Authorised {
            losses: Losses::one(Loss::PrintedRendition),
            rewrite: Rewrite::ImageAlternatesAndOpi,
        }
    );
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    assert!(bluest(middle(&output)));
}

#[test]
fn three_shipped_profiles_take_the_printed_rendition() {
    // The archive keeps the image the window drew, and the one paper would have had is what goes
    // (`doc/adr/4187`, `doc/adr/9847`).
    for (name, text) in [
        (
            "as-shown",
            include_str!("../../../../doc/profiles/as-shown.toml"),
        ),
        (
            "state-every-loss",
            include_str!("../../../../doc/profiles/state-every-loss.toml"),
        ),
        (
            "at-least-a-scan",
            include_str!("../../../../doc/profiles/at-least-a-scan.toml"),
        ),
    ] {
        let target = Target::Four(Flavour::Plain);
        let config =
            pdf_archive_convert::Configuration::read(text, target).expect("the profile reads");
        assert!(
            config.authorisations(target).grants(Loss::PrintedRendition),
            "{name}"
        );
    }
}
