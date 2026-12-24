//! A forbidden annotation's marks are put on a page only where its producer had them drawn.
//!
//! ISO 19005-2 and ISO 19005-4 section 6.3.1 ask for the annotation's removal and say nothing of
//! its marks. ISO 32000-2 §12.5.3's Table 167 says which marks were ever drawn — "do not render the
//! annotation" where `Hidden` is set, not on the screen where `NoView` is, not on paper where
//! `Print` is clear — and §8.11.3.3 lets the annotation's `/OC` decide with them. Marks nobody was
//! shown stay hidden, and their going is said. Table 166's `/BM` is how the marks were painted, so
//! it goes where they go.

use super::*;
use pdf_archive_convert::Configuration;
use pdf_archive_convert::profiles::named;

const TARGETS: [Target; 2] = [Target::Two(Level::B), Target::Four(Flavour::Plain)];

/// The plan the shipped `profile` makes at `target`, with the losses it grants.
fn shipped(profile: &str, target: Target) -> ArchivePlan {
    let text = named(profile).expect("a shipped profile").text;
    let config = Configuration::read(text, target).expect("it reads");
    ArchivePlan {
        authorised: config.everywhere(),
        stopped: config.stopped(target),
        ..plan_from(text, target)
    }
}

const fn row_for(target: Target) -> &'static str {
    match target {
        Target::Two(_) => "annotations/subtype-defined-in-iso-32000-1",
        Target::Four(_) => "annotations/subtype-defined-in-iso-32000-2",
    }
}

fn base(target: Target) -> Conforming {
    match target {
        Target::Two(_) => Conforming::part_two(),
        Target::Four(_) => Conforming::default(),
    }
}

/// The appearance form every fixture's `Sound` draws, stating `entries` beside its geometry.
fn form(entries: &str) -> Vec<u8> {
    let marks = b"1 1 0 rg 0 0 40 40 re f\n";
    stream(
        &format!(
            "/Type /XObject /Subtype /Form /BBox [0 0 40 40] /Resources << >> {entries} /Length {}",
            marks.len()
        ),
        marks,
    )
}

/// A page painting black in `DeviceRGB`, with a `Sound` annotation, object 6, stating `entries`
/// over the ink and drawing object 7; `catalog` and `more` add what the entries name.
fn a_sound(entries: &str, catalog: &str, more: &[&str], target: Target) -> Vec<u8> {
    let mut binary_objects = vec![form("")];
    binary_objects.extend(more.iter().map(|object| object.as_bytes().to_vec()));
    Conforming {
        catalog: catalog.to_owned(),
        page: "/Annots [6 0 R]".to_owned(),
        contents: Some((String::new(), b"0 0 0 rg 0 0 50 50 re f".to_vec())),
        objects: vec![format!(
            "<< /Type /Annot /Subtype /Sound /Rect [20 30 60 70] /AP << /N 7 0 R >> {entries} >>"
        )],
        binary_objects,
        ..base(target)
    }
    .build()
}

/// The pages of `output` as this viewer draws each at rest, as display lists.
fn drawn(output: &[u8]) -> Vec<String> {
    let document = Document::open_with_limits(output.to_vec(), Limits::DEFAULT).expect("it opens");
    let pages = pdf_model::Pages::new(&document);
    (0..pages.len())
        .map(|index| {
            let page = pages.get(index).expect("the page");
            let interpreted = pdf_model::content::interpret(&document, &page);
            format!("{:?}", interpreted.display_list)
        })
        .collect()
}

/// The first page of `bytes` as pixels, which two constructions of one painting share.
fn painted(bytes: &[u8]) -> Vec<u8> {
    use pdf_render::Rasterizer as _;
    let document = Document::open_with_limits(bytes.to_vec(), Limits::DEFAULT).expect("it opens");
    let page = pdf_model::Pages::new(&document).get(0).expect("the page");
    let drawn = pdf_model::interpret(&document, &page);
    assert!(drawn.unsupported.is_empty(), "{:?}", drawn.unsupported);
    let target =
        pdf_render::TargetSpec::for_page(&drawn.display_list, 1.0, 16 << 20).expect("a target");
    render_cpu::CpuRasterizer::new()
        .rasterize(&drawn.display_list, target)
        .expect("a raster")
        .data
}

/// Holds `output`'s page to `source`'s, but for one step of a component: the output reads
/// `DeviceRGB` through a stated profile, whose table rounds.
fn assert_painted_alike(output: &[u8], source: &[u8], label: &str) {
    let (output, source) = (painted(output), painted(source));
    assert_eq!(output.len(), source.len(), "{label}");
    let apart = output
        .iter()
        .zip(&source)
        .map(|(is, was)| is.abs_diff(*was))
        .max();
    assert!(apart <= Some(1), "{label}: {apart:?} apart");
}

/// The names of the pages' `XObject` resources: what a relocation adds one to.
fn xobjects(output: &[u8]) -> usize {
    let document = Document::open_with_limits(output.to_vec(), Limits::DEFAULT).expect("it opens");
    let pages = pdf_model::Pages::new(&document);
    (0..pages.len())
        .filter_map(|index| pages.get(index))
        .map(|page| {
            document
                .get_key(&page.resources, "XObject")
                .as_dict()
                .map_or(0, |dict| dict.iter().count())
        })
        .sum()
}

fn converts(source: &[u8], plan: &ArchivePlan, label: &str) -> (Converted, Vec<u8>) {
    let (report, output) = convert_with_plan(source, plan);
    let output =
        output.unwrap_or_else(|| panic!("{label}: it converts\n{}", conversion(&report).render()));
    assert_eq!(
        holds(&output, plan.target).verdict(),
        Verdict::Conforms,
        "{label}"
    );
    // For veraPDF, the second reader of every archive fixture's output.
    if let Some(directory) = std::env::var_os("PDF_ARCHIVE_ARTIFACTS") {
        let name = format!("hidden-marks-{}.pdf", label.replace([' ', '/'], "-"));
        std::fs::write(std::path::Path::new(&directory).join(name), &output)
            .expect("the artifact is written");
    }
    (report, output)
}

/// The marks of the one annotation are on no page, and the report says why.
fn assert_not_painted(source: &[u8], plan: &ArchivePlan, says: &str, label: &str) {
    let (report, output) = converts(source, plan, label);
    assert_eq!(xobjects(&output), 0, "{label}: no page invokes the marks");
    assert!(conversion(&report).preserved.is_empty(), "{label}");
    let because = conversion(&report)
        .removed_annotations
        .iter()
        .find_map(|removed| removed.marks_not_kept.clone())
        .unwrap_or_else(|| panic!("{label}: the annotation is named with why its marks went"));
    assert!(because.contains(says), "{label}: {because}");
    assert!(
        String::from_utf8_lossy(&output).contains("its flags kept"),
        "{label}: xmpMM:History names the marks that went"
    );
}

#[test]
fn marks_a_hidden_flag_kept_from_everybody_are_painted_for_nobody() {
    for target in TARGETS {
        // Table 167: 2 is Hidden, 32 is NoView without Print.
        for (profile, flags) in [
            ("as-shown", 2),
            ("as-shown", 32),
            ("at-least-a-scan", 2),
            ("at-least-a-scan", 32),
            ("state-every-loss", 2),
        ] {
            let source = a_sound(&format!("/F {flags}"), "", &[], target);
            let label = format!("{profile} F {flags} {target}");
            if profile == "state-every-loss" {
                let (report, output) = converts(&source, &shipped(profile, target), &label);
                assert_eq!(xobjects(&output), 0, "{label}");
                assert!(conversion(&report).statement.is_some(), "{label}: stated");
                continue;
            }
            assert_not_painted(
                &source,
                &shipped(profile, target),
                "annotations/printable-and-visible",
                &label,
            );
        }
    }
}

#[test]
fn a_profile_that_shows_hidden_annotations_refuses_marks_no_device_drew() {
    // `keep-everything` answers the flag row by showing the annotation, and an annotation section
    // 6.3.1 removes cannot be shown: painting its marks would show everybody what its producer
    // kept from everybody, and dropping them is a loss the profile never takes.
    for target in TARGETS {
        for flags in [2, 6, 32] {
            let source = a_sound(&format!("/F {flags}"), "", &[], target);
            let (report, output) = convert_with_plan(&source, &shipped("keep-everything", target));
            assert!(output.is_none(), "{target} F {flags}: nothing is written");
            let Decision::Refused(because) = decision(&report, row_for(target)) else {
                panic!("{target} F {flags}: {}", conversion(&report).render());
            };
            assert!(
                because.sentence().contains("neither the screen nor paper"),
                "{}",
                because.sentence()
            );
        }
    }
}

#[test]
fn marks_the_window_showed_and_paper_did_not_follow_each_profiles_own_answer() {
    // `/F 0`: Print clear, so shown and never printed. ISO 19005 section 6.3.2 leaves no such
    // state in an archive, so each profile's answer at its flag row says which device decides.
    for target in TARGETS {
        let source = a_sound("/F 0", "", &[], target);
        let label = format!("as-shown F 0 {target}");
        let (report, output) = converts(&source, &shipped("as-shown", target), &label);
        assert_eq!(xobjects(&output), 1, "{label}: the window drew them");
        assert_eq!(conversion(&report).preserved.len(), 1, "{label}");
        let label = format!("at-least-a-scan F 0 {target}");
        let (report, output) = converts(&source, &shipped("at-least-a-scan", target), &label);
        assert_eq!(xobjects(&output), 1, "{label}: what the screen shows stays");
        assert_eq!(conversion(&report).preserved.len(), 1, "{label}");
        let label = format!("keep-everything F 0 {target}");
        let (report, output) = converts(&source, &shipped("keep-everything", target), &label);
        assert_eq!(xobjects(&output), 1, "{label}");
        assert!(
            conversion(&report).shown_annotations.is_empty(),
            "{label}: an annotation that went is not one the report says was shown"
        );
    }
}

/// The catalog entry of a document with one group, object 8, that is off by default.
const OFF: &str = "/OCProperties << /OCGs [8 0 R] /D << /Name (Default) /Order [8 0 R] \
                   /OFF [8 0 R] >> >>";
const GROUP: &str = "<< /Type /OCG /Name (Layer) >>";

#[test]
fn marks_under_an_optional_content_group_stay_under_it() {
    // §8.11.3.3 makes the annotation's `/OC` decide its visibility with the flags, and §8.11.3.2
    // gives marked content the same `/OC`: so the marks stay in the group their producer put them
    // in, drawn where it is on and not where it is off.
    for target in TARGETS {
        for (state, catalog) in [
            ("off", OFF.to_owned()),
            ("on", OFF.replace("/OFF [8 0 R]", "")),
        ] {
            let source = a_sound("/F 4 /OC 8 0 R", &catalog, &[GROUP], target);
            for profile in ["as-shown", "at-least-a-scan", "keep-everything"] {
                let label = format!("{profile} OC {state} {target}");
                let (report, output) = converts(&source, &shipped(profile, target), &label);
                assert_eq!(xobjects(&output), 1, "{label}: the marks are kept");
                assert_painted_alike(&output, &source, &label);
                assert!(
                    conversion(&report)
                        .preserved
                        .iter()
                        .all(|row| row.subject.contains("optional content")),
                    "{label}: {:?}",
                    conversion(&report).preserved
                );
            }
        }
    }
}

#[test]
fn marks_under_an_optional_content_group_stay_under_it_on_an_appended_page() {
    for target in TARGETS {
        // A Square the page paints under the marks and that stays sends them to an appended page
        // (ADR 9871).
        let source = Conforming {
            catalog: OFF.to_owned(),
            page: "/Annots [9 0 R 6 0 R]".to_owned(),
            objects: vec![
                "<< /Type /Annot /Subtype /Sound /Rect [20 30 60 70] /F 4 /OC 8 0 R \
                 /AP << /N 7 0 R >> >>"
                    .to_owned(),
            ],
            contents: Some((String::new(), b"0 0 0 rg 0 0 50 50 re f".to_vec())),
            binary_objects: vec![
                form(""),
                GROUP.as_bytes().to_vec(),
                b"<< /Type /Annot /Subtype /Square /Rect [20 30 60 70] /F 4 /AP << /N 7 0 R >> >>"
                    .to_vec(),
            ],
            ..base(target)
        }
        .build();
        let label = format!("OC appended {target}");
        let (_, output) = converts(&source, &shipped("as-shown", target), &label);
        let pages = drawn(&output);
        assert_eq!(pages.len(), 2, "{label}: the marks take an appended page");
        assert!(
            pages[1].contains("commands: []"),
            "{label}: which draws nothing while the group is off: {}",
            pages[1]
        );
    }
}

#[test]
fn the_annotations_blend_mode_goes_with_its_marks() {
    // Table 166: `/BM` is "[t]he blend mode that shall be used when painting the annotation onto
    // the page", and §12.5.5 composites the appearance as one transparency group with it, whether
    // or not its stream states a `/Group`.
    for target in TARGETS {
        for group in ["", "/Group << /S /Transparency /I true >>"] {
            let source = Conforming {
                page: "/Annots [6 0 R] /Group << /S /Transparency /CS /DeviceRGB >>".to_owned(),
                objects: vec![
                    "<< /Type /Annot /Subtype /Sound /Rect [20 30 60 70] /F 4 /BM /Multiply \
                     /AP << /N 7 0 R >> >>"
                        .to_owned(),
                ],
                contents: Some((String::new(), b"0 0 0 rg 0 0 50 50 re f".to_vec())),
                binary_objects: vec![form(group)],
                ..base(target)
            }
            .build();
            let label = format!(
                "BM {} {target}",
                if group.is_empty() { "plain" } else { "group" }
            );
            let (_, output) = converts(&source, &shipped("as-shown", target), &label);
            assert!(
                drawn(&source)[0].contains("Multiply"),
                "{label}: the source multiplies: {}",
                drawn(&source)[0]
            );
            assert_painted_alike(&output, &source, &label);
        }
    }
}

#[test]
fn marks_over_an_annotation_this_conversion_shows_take_an_appended_page() {
    // ADR 9871: marks in the page's content go under every annotation that stays, and the page
    // lists this square before the sound, so the sound's marks are painted over it;
    // `keep-everything` shows the Hidden square over the same rectangle in the same conversion.
    for target in TARGETS {
        let source = Conforming {
            page: "/Annots [8 0 R 6 0 R]".to_owned(),
            objects: vec![
                "<< /Type /Annot /Subtype /Sound /Rect [20 30 60 70] /F 4 /AP << /N 7 0 R >> >>"
                    .to_owned(),
            ],
            contents: Some((String::new(), b"0 0 0 rg 0 0 50 50 re f".to_vec())),
            binary_objects: vec![
                form(""),
                b"<< /Type /Annot /Subtype /Square /Rect [20 30 60 70] /F 2 /AP << /N 7 0 R >> >>"
                    .to_vec(),
            ],
            ..base(target)
        }
        .build();
        let label = format!("shown over {target}");
        let (report, output) = converts(&source, &shipped("keep-everything", target), &label);
        assert_eq!(drawn(&output).len(), 2, "{label}: a page is appended");
        assert!(
            conversion(&report).preserved[0].declined.is_some(),
            "{label}: and the report says why"
        );
        // `as-shown` removes that square, so nothing stands over the marks.
        let label = format!("removed over {target}");
        let (_, output) = converts(&source, &shipped("as-shown", target), &label);
        assert_eq!(drawn(&output).len(), 1, "{label}: no page is appended");
    }
}

#[test]
fn marks_go_back_onto_a_page_whose_contents_entry_names_an_array_object() {
    // Table 31: `/Contents` is a stream or an array of them, and either is commonly written as a
    // reference; the relocated page states one array of streams and never an array inside it.
    for target in TARGETS {
        let mut source = a_sound("/F 4", "", &["[4 0 R]"], target);
        // The page's own entry, object 4, becomes the array, object 8: one digit, no offset moves.
        let at = source
            .windows(15)
            .position(|bytes| bytes == b"/Contents 4 0 R")
            .expect("the page states its contents");
        source[at.saturating_add(10)] = b'8';
        let label = format!("array contents {target}");
        let (_, output) = converts(&source, &shipped("as-shown", target), &label);
        assert_painted_alike(&output, &source, &label);
        let document = Document::open_with_limits(output, Limits::DEFAULT).expect("it opens");
        let page = pdf_model::Pages::new(&document).get(0).expect("the page");
        let contents = document.get_key(&page.dict, "Contents");
        let parts = contents.as_array().expect("an array");
        assert_eq!(parts.len(), 3, "{label}: {parts:?}");
        assert!(
            parts
                .iter()
                .all(|part| document.resolve(part).as_stream().is_some()),
            "{label}: each part is a stream: {parts:?}"
        );
    }
}

#[test]
fn marks_on_a_page_whose_contents_cannot_be_wrapped_take_an_appended_page() {
    // A part written as `null` is no reference this construction can carry over, and Table 31 admits
    // none, so the marks take the page `doc/adr/1123` falls back to.
    for target in TARGETS {
        let mut source = a_sound("/F 4", "", &["[4 0 R null]"], target);
        let at = source
            .windows(15)
            .position(|bytes| bytes == b"/Contents 4 0 R")
            .expect("the page states its contents");
        source[at.saturating_add(10)] = b'8';
        let (report, output) = convert_with_plan(&source, &shipped("as-shown", target));
        assert!(
            output.is_some(),
            "{target}: {}",
            conversion(&report).render()
        );
        let preserved = &conversion(&report).preserved;
        assert!(
            preserved.len() == 1 && preserved[0].declined.is_some(),
            "{target}: {preserved:?}"
        );
    }
}
