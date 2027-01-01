//! An `ICCBased` space that leads to no profile, written as the device space its colours are drawn
//! in (ADR 11649).
//!
//! ISO 32000-2 §8.6.5.5: "An ICCBased colour space shall be an array: \[/ICCBased stream ]". Where
//! the stream is missing, the array states no profile, no number of components and no alternate. What
//! is left is what each operator gives, and this reader reads that many numbers as the device space
//! that has them, so that space states the page as it was shown.

use super::*;

const ROW: &str = "graphics/icc-profiles-carry-the-tags-a-permitted-edition-requires";
const ROW_FOUR: &str = "graphics/icc-profiles-carry-the-tags-their-version-requires";

/// A page drawing `content` with `resources`, and `more` as objects 6 and up; object 99 is none.
fn page(resources: &str, content: &str, more: &[&str]) -> Vec<u8> {
    Conforming {
        resources: resources.to_owned(),
        objects: more.iter().map(|object| (*object).to_owned()).collect(),
        contents: Some((String::new(), content.as_bytes().to_vec())),
        ..Conforming::part_two()
    }
    .build()
}

/// The one page as this reader draws it, in the eight bits of a channel a window shows. The output
/// states an intent the source did not, and a colour through it may end a rounding apart.
pub(super) fn shown(bytes: &[u8]) -> Vec<u8> {
    use pdf_render::Rasterizer as _;
    let document = Document::open(bytes).expect("it opens");
    let page = pdf_model::Pages::new(&document).get(0).expect("a page");
    let list = pdf_model::interpret(&document, &page).display_list;
    let target = pdf_render::TargetSpec::for_page(&list, 1.0, 16 << 20).expect("a target");
    render_cpu::CpuRasterizer::new()
        .rasterize(&list, target)
        .expect("a raster")
        .data
}

/// The output of `source` at PDF/A-2b, which holds to it, draws as the source does and names no
/// `ICCBased` space but its output intent's.
fn written(source: &[u8]) -> (Converted, String) {
    assert!(
        holds(source, Target::Two(Level::B))
            .failures()
            .any(|failed| failed.id == ROW),
        "the witness fails the row before anything is converted"
    );
    let (report, output) = to_part_two(source);
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    let held = holds(&output, Target::Two(Level::B));
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    assert!(
        shown(source) == shown(&output),
        "the page is shown as it was"
    );
    let text = String::from_utf8_lossy(&output).into_owned();
    assert!(!text.contains("/ICCBased"), "no such array is left");
    (report, text)
}

#[test]
fn a_space_that_names_no_stream_is_the_device_space_of_its_operands() {
    for (space, more) in [
        ("[/ICCBased 99 0 R]", None),
        ("[/ICCBased]", None),
        ("[/ICCBased null]", None),
        ("6 0 R", Some("[/ICCBased 99 0 R]")),
        // A dictionary is no stream, whatever it states.
        (
            "[/ICCBased 6 0 R]",
            Some("<< /N 3 /Alternate /DeviceRGB >>"),
        ),
    ] {
        let source = page(
            &format!("/ColorSpace << /C0 {space} >>"),
            "/C0 cs 1 0 0 sc 10 10 50 50 re f /C0 CS 0 0 1 SCN 20 20 30 30 re S",
            more.as_slice(),
        );
        let (report, text) = written(&source);
        let Decision::Stated {
            rewrite: Rewrite::ProfileAlternateWritten,
            reinterprets,
            ..
        } = decision(&report, ROW)
        else {
            panic!("{space}: {:?}", decision(&report, ROW));
        };
        assert!(reinterprets.contains("names no stream"), "{reinterprets}");
        assert!(
            text.contains("/C0 /DeviceRGB") || text.contains("/DeviceRGB\nendobj"),
            "{space}"
        );
    }
}

#[test]
fn a_space_selected_and_given_no_colour_is_the_grey_its_black_was_drawn_in() {
    let source = page(
        "/ColorSpace << /C0 [/ICCBased 99 0 R] >>",
        "/C0 cs 10 10 50 50 re f",
        &[],
    );
    let (_, text) = written(&source);
    assert!(text.contains("/C0 /DeviceGray"));
}

#[test]
fn the_colour_is_counted_in_a_form_that_inherits_the_space() {
    let content = "0.5 sc 10 10 50 50 re f";
    let form = format!(
        "<< /Type /XObject /Subtype /Form /BBox [0 0 100 100] /Resources << >> \
         /Length {} >> stream\n{content}\nendstream",
        content.len()
    );
    let source = page(
        "/ColorSpace << /C0 [/ICCBased 99 0 R] >> /XObject << /F 6 0 R >>",
        "/C0 cs /F Do",
        &[&form],
    );
    let (_, text) = written(&source);
    assert!(text.contains("/C0 /DeviceGray"));
}

#[test]
fn a_default_that_names_no_stream_stood_in_for_nothing_and_goes() {
    // §8.6.5.6 puts the entry's value in the device space's place, and a value that is no space
    // leaves the device space. The entry made the check take the colour for a managed one, so the
    // output intent is what licenses it now.
    for (spaces, content, more) in [
        ("/DefaultRGB [/ICCBased 99 0 R]", "", None),
        (
            "/DefaultRGB 6 0 R /C0 6 0 R",
            "/C0 cs 0 0 1 sc 20 20 9 9 re f",
            Some("[/ICCBased 99 0 R]"),
        ),
    ] {
        let source = page(
            &format!("/ColorSpace << {spaces} >>"),
            &format!("1 0 0 rg 10 10 50 50 re f {content}"),
            more.as_slice(),
        );
        let (_, text) = written(&source);
        assert!(!text.contains("/DefaultRGB"), "{spaces}");
        assert!(text.contains("/OutputIntents"), "{spaces}");
    }
}

#[test]
fn operators_that_disagree_leave_the_space_to_its_refusal_in_its_own_words() {
    let image = "<< /Type /XObject /Subtype /Image /Width 1 /Height 1 /BitsPerComponent 8 \
                 /ColorSpace [/ICCBased 99 0 R] /Length 3 >> stream\nabc\nendstream";
    for (resources, content, more) in [
        (
            "/ColorSpace << /C0 [/ICCBased 99 0 R] >>",
            "/C0 cs 1 0 0 sc 10 10 50 50 re f 0 0 0 1 sc 20 20 9 9 re f",
            None,
        ),
        (
            "/ColorSpace << /C0 [/ICCBased 99 0 R] >>",
            "/C0 cs 1 0 sc 10 10 50 50 re f",
            None,
        ),
        ("/XObject << /I 6 0 R >>", "/I Do", Some(image)),
        (
            "/ColorSpace << /C0 [/Indexed [/ICCBased 99 0 R] 0 <FF0000>] >>",
            "/C0 cs 0 sc 10 10 50 50 re f",
            None,
        ),
    ] {
        let (report, output) = to_part_two(&page(resources, content, more.as_slice()));
        let sentence = not_built_sentence(&report, ROW);
        assert!(
            sentence.contains("names no stream") && !sentence.contains("depth"),
            "{content}: {sentence}"
        );
        assert!(output.is_none());
    }
}

#[test]
fn where_no_one_space_was_shown_a_profile_may_keep_the_page_as_a_picture() {
    let source = page(
        "/ColorSpace << /C0 [/ICCBased 99 0 R] >>",
        "/C0 cs 1 0 0 sc 10 10 50 50 re f 0 0 0 1 sc 20 20 9 9 re f",
        &[],
    );
    let text = format!(
        "[profile]\npicture-incomplete = \"discard\"\n\
         [site.\"{ROW}\"]\ntry = [\"picture:page\"]\n"
    );
    let target = Target::Two(Level::B);
    let config = pdf_archive_convert::Configuration::read(&text, target).expect("it reads");
    let plan = ArchivePlan {
        authorised: config.everywhere(),
        ..plan_from(&text, target)
    };
    let (report, output) = convert_with_plan(&source, &plan);
    let output = output.unwrap_or_else(|| panic!("{}", report.conversion.render()));
    let held = holds(&output, Target::Two(Level::B));
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    assert_eq!(report.conversion.photographed.len(), 1);
}

#[test]
fn the_same_answer_at_part_four() {
    let source = Conforming {
        resources: "/ColorSpace << /C0 [/ICCBased 99 0 R] >>".to_owned(),
        contents: Some((String::new(), b"/C0 cs 1 0 0 sc 10 10 50 50 re f".to_vec())),
        ..Conforming::default()
    }
    .build();
    let (report, output) = to_part_four(&source);
    assert!(
        matches!(
            decision(&report, ROW_FOUR),
            Decision::Stated {
                rewrite: Rewrite::ProfileAlternateWritten,
                ..
            }
        ),
        "{:?}",
        decision(&report, ROW_FOUR)
    );
    let output = output.unwrap_or_else(|| panic!("{}", conversion(&report).render()));
    let held = holds(&output, Target::Four(Flavour::Plain));
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    assert!(
        shown(&source) == shown(&output),
        "the page is shown as it was"
    );
}

#[test]
fn a_profile_whose_data_does_not_decode_is_written_as_the_space_it_was_drawn_in() {
    // No row of section 6.2.4.2 finds it: there are no bytes to judge. Table 65 has the alternate
    // drawn, and the report says of which profile.
    let source = page(
        "/ColorSpace << /C0 [/ICCBased 6 0 R] >>",
        "/C0 cs 1 0 0 sc 10 10 50 50 re f",
        &["<< /N 3 /Filter /FlateDecode /Length 9 >> stream\nnot flate\nendstream"],
    );
    let (report, output) = to_part_two(&source);
    let rendered = conversion(&report).render();
    let output = output.unwrap_or_else(|| panic!("{rendered}"));
    let held = holds(&output, Target::Two(Level::B));
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    assert!(
        shown(&source) == shown(&output),
        "the page is shown as it was"
    );
    assert_eq!(
        conversion(&report).undecodable_profiles,
        ["6 0: /DeviceRGB".to_owned()]
    );
    assert!(
        rendered.contains("hold data that does not decode"),
        "{rendered}"
    );
}
