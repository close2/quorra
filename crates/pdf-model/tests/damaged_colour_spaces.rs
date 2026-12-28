//! What a page says and draws where a colour space departs from ISO 32000-2 §8.6: a profile that
//! cannot be used, a tint transform that does not fit its alternate, a colour table or a white point
//! that is not what the clause asks (reviews 2333 and 2344; ADRs 10418 to 10424).
//!
//! Each file is written here, so the expected colour is the clause's arithmetic on numbers the test
//! states. The ICC texts are cited and not quoted.

#![expect(
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    reason = "test code: a fixture that does not open or draw is the failure the test reports, and \
              its layout arithmetic is over its own small constants"
)]

use pdf_model::{Interpretation, Pages};
use pdf_render::{Rasterizer as _, TargetSpec};
use pdf_syntax::{Document, ObjectId, Site};
use render_cpu::CpuRasterizer;

use crate::hostile_shapes;

/// D50, the connection space's white (ICC.1:2022 clause 7.2.16).
const D50: [f32; 3] = [0.9642, 1.0, 0.8249];

/// A one-page file whose `/Cs1` is `space`, painted over the whole page under `paint`, with `rest`
/// as objects 6 onwards.
fn painted(space: &str, paint: &str, rest: &[Vec<u8>]) -> Document {
    drawing(space, &format!("/Cs1 cs {paint} 0 0 10 10 re f"), rest)
}

/// The same with the page's content given.
fn drawing(space: &str, content: &str, rest: &[Vec<u8>]) -> Document {
    let mut objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Resources << \
          /ColorSpace << /Cs1 5 0 R >> /XObject << /Im1 6 0 R >> >> /Contents 4 0 R >>"
            .to_vec(),
        hostile_shapes::stream("", content.as_bytes()),
        space.as_bytes().to_vec(),
    ];
    objects.extend(rest.iter().cloned());
    Document::open(hostile_shapes::file(&objects, 1, "")).expect("the table is exact")
}

/// What the page's interpretation is.
fn read(document: &Document) -> Interpretation {
    let page = Pages::new(document).get(0).expect("page one");
    pdf_model::interpret(document, &page)
}

/// The page's middle pixel.
fn middle(interpretation: &Interpretation) -> [u8; 3] {
    let list = &interpretation.display_list;
    let target = TargetSpec::for_page(list, 1.0, 1 << 20).expect("a small page");
    let raster = CpuRasterizer::new()
        .rasterize(list, target)
        .expect("a filled rectangle");
    let at = (5 * raster.width as usize + 5) * 4;
    [raster.data[at], raster.data[at + 1], raster.data[at + 2]]
}

/// The colour layer's classes in the page's own report.
fn said(interpretation: &Interpretation) -> Vec<&'static str> {
    interpretation
        .repaired
        .iter()
        .map(|class| class.name)
        .filter(|name| name.starts_with("colour/"))
        .collect()
}

/// The colour layer's classes on the document's channel, with their places.
fn logged(document: &Document) -> Vec<(&'static str, Site)> {
    document
        .repairs()
        .into_iter()
        .map(|repair| (repair.class.name, repair.at))
        .filter(|(name, _)| name.starts_with("colour/"))
        .collect()
}

/// Object `number`, as a site.
fn object(number: u32) -> Site {
    Site::Object(ObjectId::new(number, 0))
}

/// Asserts that `document`'s page is drawn whole, says `class` once and logs it at `at`; answers
/// its middle pixel.
fn repaired(document: &Document, class: &'static str, at: Site) -> [u8; 3] {
    let page = read(document);
    assert!(page.is_complete(), "{:?}", page.unsupported);
    assert_eq!(said(&page), [class]);
    assert_eq!(logged(document), [(class, at)]);
    middle(&page)
}

/// Asserts that `document`'s page is drawn whole and nothing is said of its colours; answers its
/// middle pixel.
fn sound(document: &Document) -> [u8; 3] {
    let page = read(document);
    assert!(page.is_complete(), "{:?}", page.unsupported);
    assert_eq!(said(&page), Vec::<&str>::new());
    assert_eq!(logged(document), []);
    middle(&page)
}

/// A profile of major `version` and device `class` over `space` and PCSXYZ, holding `tags`: the
/// 128-byte header, the tag count, twelve bytes a tag, then the tags.
fn profile(version: u8, class: [u8; 4], space: [u8; 4], tags: &[([u8; 4], Vec<u8>)]) -> Vec<u8> {
    let mut out = vec![0u8; 128];
    out[8] = version;
    out[12..16].copy_from_slice(&class);
    out[16..20].copy_from_slice(&space);
    out[20..24].copy_from_slice(b"XYZ ");
    out[36..40].copy_from_slice(b"acsp");
    out.extend((tags.len() as u32).to_be_bytes());
    let mut offset = 132 + 12 * tags.len();
    for (name, tag) in tags {
        out.extend(name);
        out.extend((offset as u32).to_be_bytes());
        out.extend((tag.len() as u32).to_be_bytes());
        offset += tag.len();
    }
    for (_, tag) in tags {
        out.extend(tag);
    }
    out
}

/// An `XYZ ` tag.
fn xyz(value: [f32; 3]) -> Vec<u8> {
    let mut tag = b"XYZ \0\0\0\0".to_vec();
    for value in value {
        tag.extend(((value * 65536.0).round() as i32).to_be_bytes());
    }
    tag
}

/// A `curv` tag of no entries, which ICC.1:2022 clause 10.6 makes the identity.
fn straight() -> Vec<u8> {
    b"curv\0\0\0\0\0\0\0\0".to_vec()
}

/// The tags of an RGB profile whose three colourants add up to D50 and whose curves are straight,
/// so that a grey of 0.6 is six tenths of white's light.
fn straight_rgb() -> Vec<([u8; 4], Vec<u8>)> {
    let third = |share: f32| xyz(D50.map(|white| white * share));
    vec![
        (*b"rXYZ", third(0.25)),
        (*b"gXYZ", third(0.5)),
        (*b"bXYZ", third(0.25)),
        (*b"rTRC", straight()),
        (*b"gTRC", straight()),
        (*b"bTRC", straight()),
    ]
}

/// Object 6, a profile stream with `entries` in its dictionary.
fn profile_object(entries: &str, data: &[u8]) -> Vec<Vec<u8>> {
    vec![hostile_shapes::stream(entries, data)]
}

/// Six tenths of white's light in sRGB: IEC 61966-2-1's curve of 0.6 is 0.7977, 203 of 255.
const GREY_OF_LIGHT: [u8; 3] = [203; 3];

/// `DeviceRGB`'s 0.6, 153 of 255.
const GREY_OF_THE_DEVICE: [u8; 3] = [153; 3];

/// The control of every profile test: the profile is used, and nothing is said.
#[test]
fn a_sound_profile_is_used_and_nothing_is_said() {
    for class in [*b"scnr", *b"mntr", *b"prtr", *b"spac"] {
        let data = profile(2, class, *b"RGB ", &straight_rgb());
        let document = painted(
            "[/ICCBased 6 0 R]",
            "0.6 0.6 0.6 sc",
            &profile_object("/N 3 /Alternate /DeviceRGB", &data),
        );
        assert_eq!(sound(&document), GREY_OF_LIGHT);
    }
}

/// **Review 2344's I07.** ICC.1:2022 Annex G requires the three tone curves of a matrix profile and
/// clause 10.18 defines parametric functions 0 to 4. Without one the profile states no colour, and
/// §8.6.5.5's Table 65 has `/Alternate` used; it was drawn with a straight curve in silence.
#[test]
fn a_profile_without_a_tone_curve_is_replaced_by_its_alternate_and_said() {
    let absent: Vec<_> = straight_rgb()
        .into_iter()
        .filter(|(name, _)| name != b"rTRC")
        .collect();
    let mut unknown = straight_rgb();
    unknown[4].1 = [b"para\0\0\0\0\0\x07\0\0".as_slice(), &[0; 28]].concat();
    let mut short = straight_rgb();
    short[5].1 = b"curv\0\0\0\0\0\0\0\x09\0\0".to_vec();
    for tags in [absent, unknown, short] {
        let data = profile(2, *b"mntr", *b"RGB ", &tags);
        let document = painted(
            "[/ICCBased 6 0 R]",
            "0.6 0.6 0.6 sc",
            &profile_object("/N 3 /Alternate /DeviceRGB", &data),
        );
        let drawn = repaired(&document, "colour/icc-profile-unusable", object(6));
        assert_eq!(drawn, GREY_OF_THE_DEVICE);
    }
}

/// The same of a grey profile without `kTRC`, which has no `/Alternate`: the device space of `/N`.
/// A second page over the same stream is told it too, from what the first reading kept.
#[test]
fn a_grey_profile_without_its_curve_is_the_grey_of_n_each_time_it_is_read() {
    let data = profile(2, *b"mntr", *b"GRAY", &[(*b"wtpt", xyz(D50))]);
    let document = painted(
        "[/ICCBased 6 0 R]",
        "0.6 sc",
        &profile_object("/N 1", &data),
    );
    let drawn = repaired(&document, "colour/icc-profile-unusable", object(6));
    assert_eq!(drawn, GREY_OF_THE_DEVICE);
    assert_eq!(said(&read(&document)), ["colour/icc-profile-unusable"]);
}

/// **Review 2344's I08.** Table 67 admits input, display, output and colour-space profiles. The
/// tables of a device link, an abstract and a named-colour profile are other transforms.
#[test]
fn a_profile_of_a_class_table_67_does_not_admit_is_replaced_and_said() {
    for class in [*b"link", *b"abst", *b"nmcl"] {
        let data = profile(2, class, *b"RGB ", &straight_rgb());
        let document = painted(
            "[/ICCBased 6 0 R]",
            "0.6 0.6 0.6 sc",
            &profile_object("/N 3 /Alternate /DeviceRGB", &data),
        );
        let drawn = repaired(&document, "colour/icc-profile-unusable", object(6));
        assert_eq!(drawn, GREY_OF_THE_DEVICE);
    }
}

/// A header naming no class at all says nothing against the tags: the profile is used, and said.
#[test]
fn a_profile_whose_header_names_no_class_is_used_and_said() {
    let data = profile(2, [0; 4], *b"RGB ", &straight_rgb());
    let document = painted(
        "[/ICCBased 6 0 R]",
        "0.6 0.6 0.6 sc",
        &profile_object("/N 3 /Alternate /DeviceRGB", &data),
    );
    let drawn = repaired(&document, "colour/icc-device-class", object(6));
    assert_eq!(drawn, GREY_OF_LIGHT);
}

/// §8.6.5.5: "A PDF processor shall substitute the alternate colour space for embedded profiles
/// conforming to later ICC versions, if the PDF processor is not capable of properly processing the
/// embedded ICC profile." That is the clause carried out, and nothing is repaired. The profile is a
/// fifth version whose header states no D50 illuminant.
#[test]
fn a_profile_of_a_later_version_is_replaced_without_a_word() {
    let data = profile(5, *b"mntr", *b"RGB ", &straight_rgb());
    let document = painted(
        "[/ICCBased 6 0 R]",
        "0.6 0.6 0.6 sc",
        &profile_object("/N 3 /Alternate /DeviceRGB", &data),
    );
    assert_eq!(sound(&document), GREY_OF_THE_DEVICE);
}

/// **Beside review 2344's I06.** Table 65: `/N` "shall match the number of components actually in
/// the ICC profile". The profile states the space, so it is what draws, and the difference is said.
#[test]
fn a_profile_of_another_count_than_n_is_used_and_said() {
    let data = profile(2, *b"mntr", *b"RGB ", &straight_rgb());
    let document = painted(
        "[/ICCBased 6 0 R]",
        "0.6 0.6 0.6 sc",
        &profile_object("/N 4 /Alternate /DeviceCMYK", &data),
    );
    let drawn = repaired(&document, "colour/icc-components-mismatched", object(6));
    assert_eq!(drawn, GREY_OF_LIGHT);
}

/// **Review 2344's I06.** The perceptual table takes four components of an RGB profile's three. It
/// is passed over as an absent one is (ICC.1:2022 clause 8.10.2), the matrix draws, and it is said.
#[test]
fn an_intents_table_that_does_not_fit_is_passed_over_and_said() {
    let mut tags = straight_rgb();
    tags.push((
        *b"A2B2",
        [b"mft2\0\0\0\0\x04\x03\x02\0".as_slice(), &[0; 200]].concat(),
    ));
    let data = profile(2, *b"mntr", *b"RGB ", &tags);
    let document = painted(
        "[/ICCBased 6 0 R]",
        "/Saturation ri 0.6 0.6 0.6 sc",
        &profile_object("/N 3 /Alternate /DeviceRGB", &data),
    );
    let drawn = repaired(&document, "colour/icc-table-passed-over", object(6));
    assert_eq!(drawn, GREY_OF_LIGHT);
}

/// **Review 2333's K04.** §8.6.6.4: the tint transform "shall return the corresponding colour
/// component values" of the alternate space. Two values are no `DeviceRGB` colour, and neither are
/// four: the space is refused and reported, where yellow was drawn in silence. A tint of 1.0 is "the
/// darkest", so what stands in for the ink at full strength is black.
#[test]
fn a_tint_transform_that_does_not_fit_its_alternate_is_reported() {
    let with = |zero: &str, one: &str| {
        painted(
            &format!(
                "[/Separation /Spot /DeviceRGB << /FunctionType 2 /Domain [0 1] \
                 /C0 [{zero}] /C1 [{one}] /N 1 >>]"
            ),
            "1 scn",
            &[],
        )
    };
    for (zero, one) in [("0 0", "1 1"), ("0 0 0 0", "1 1 0 0")] {
        let page = read(&with(zero, one));
        assert_eq!(page.unsupported.len(), 1, "{:?}", page.unsupported);
        assert!(
            format!("{:?}", page.unsupported).contains("/Cs1"),
            "{:?}",
            page.unsupported
        );
        assert_eq!(middle(&page), [0, 0, 0]);
    }
    assert_eq!(sound(&with("0 0 0", "1 1 0")), [255, 255, 0]);
}

/// The same of a `DeviceN` space, §8.6.6.5's *m* values.
#[test]
fn a_devicen_transform_that_does_not_fit_its_alternate_is_reported() {
    let program = hostile_shapes::stream(
        "/FunctionType 4 /Domain [0 1 0 1] /Range [0 1 0 1]",
        b"{ exch }",
    );
    let document = painted(
        "[/DeviceN [/One /Two] /DeviceRGB 6 0 R]",
        "1 0 scn",
        &[program],
    );
    let page = read(&document);
    assert!(
        format!("{:?}", page.unsupported).contains("TintOutputs"),
        "{:?}",
        page.unsupported
    );
}

/// **Review 2333's K03.** §8.6.6.3 has the table hold every entry up to *hival*. One that stops in
/// its first entry's third byte states red, and 0.0 is read for what it does not state: said, on
/// the page of an operator and of an image alike.
#[test]
fn a_colour_table_that_ends_early_is_said() {
    let space = "[/Indexed /DeviceRGB 1 <FF0000>]";
    let document = painted(space, "1 sc", &[]);
    let drawn = repaired(&document, "colour/indexed-table-short", object(5));
    assert_eq!(drawn, [0, 0, 0]);

    let image = hostile_shapes::stream(
        "/Type /XObject /Subtype /Image /Width 1 /Height 1 /BitsPerComponent 8 /ColorSpace 5 0 R",
        &[0],
    );
    let document = drawing(space, "q 10 0 0 10 0 0 cm /Im1 Do Q", &[image]);
    // An image's space reaches its reader without the reference that named it.
    let drawn = repaired(&document, "colour/indexed-table-short", Site::WholeFile);
    assert_eq!(drawn, [255, 0, 0]);
}

/// A table that is exact, and one that goes on past its last entry: every entry is the file's.
#[test]
fn a_colour_table_that_holds_every_entry_is_not_spoken_of() {
    for table in ["FF000000FF00", "FF000000FF000A"] {
        let space = format!("[/Indexed /DeviceRGB 1 <{table}>]");
        assert_eq!(sound(&painted(&space, "1 sc", &[])), [0, 255, 0]);
    }
}

/// §8.6.6.3: *hival* "shall be no greater than 255", and an index outside the range is "adjusted to
/// the nearest value within that range", so index 300 of a table said to reach 400 is entry 255.
#[test]
fn a_hival_past_255_is_read_as_255_and_said() {
    let table = "0000FF".repeat(256);
    let space = format!("[/Indexed /DeviceRGB 400 <{table}>]");
    let document = painted(&space, "300 sc", &[]);
    let drawn = repaired(&document, "colour/indexed-hival-past-255", object(5));
    assert_eq!(drawn, [0, 0, 255]);
}

/// §8.6.6.3: the base "shall not be a Pattern space or another Indexed space". It is refused as a
/// `Pattern` base is.
#[test]
fn an_indexed_base_of_an_indexed_space_is_refused_and_reported() {
    let document = painted(
        "[/Indexed [/Indexed /DeviceRGB 0 <00FF00>] 0 <00>]",
        "0 sc",
        &[],
    );
    let page = read(&document);
    assert_eq!(page.unsupported.len(), 1, "{:?}", page.unsupported);
}

/// **Review 2333's K05.** Tables 62 to 64 require `/WhitePoint`, its X and Z positive. D50 stands in
/// where there is none, which leaves the white of the space white, and it is said for each family.
#[test]
fn a_white_point_that_is_missing_or_unusable_is_said() {
    let matrix = "/Matrix [0.4361 0.2225 0.0139 0.3851 0.7169 0.0971 0.1431 0.0606 0.7139]";
    for (space, paint) in [
        ("[/CalGray << >>]".to_owned(), "1 sc"),
        (format!("[/CalRGB << {matrix} >>]"), "1 1 1 sc"),
        (
            "[/Lab << /WhitePoint [0 1 0.8] >>]".to_owned(),
            "100 0 0 sc",
        ),
        ("[/CalGray << /WhitePoint [0.9 1] >>]".to_owned(), "1 sc"),
    ] {
        let document = painted(&space, paint, &[]);
        let drawn = repaired(&document, "colour/white-point-unusable", object(5));
        assert_eq!(drawn, [255; 3], "{space}");
    }
}

/// The same tables: Y "shall be equal to 1.0". One in percent, with its `/Matrix` in percent, is one
/// space in other units: it is used as written, and said.
#[test]
fn a_white_point_in_percent_is_used_as_written_and_said() {
    let document = painted(
        "[/CalRGB << /WhitePoint [96.42 100 82.49] \
         /Matrix [43.61 22.25 1.39 38.51 71.69 9.71 14.31 6.06 71.39] >>]",
        "1 1 1 sc",
        &[],
    );
    let drawn = repaired(&document, "colour/white-point-not-unit", object(5));
    assert_eq!(drawn, [255; 3]);
}

/// A white point as the tables ask, named in its own object, says nothing; without one the class is
/// recorded at the dictionary that lacks it.
#[test]
fn a_white_point_is_recorded_at_the_dictionary_that_lacks_it() {
    let whole = b"<< /WhitePoint [0.9505 1.0 1.089] >>".to_vec();
    assert_eq!(
        sound(&painted("[/CalGray 6 0 R]", "1 sc", &[whole])),
        [255; 3]
    );
    let lacking = b"<< /Gamma 1 >>".to_vec();
    let document = painted("[/CalGray 6 0 R]", "1 sc", &[lacking]);
    repaired(&document, "colour/white-point-unusable", object(6));
}

/// A page's `/Cs1` over `paint`, drawn, with what the report holds of colour spaces.
fn inked(space: &str, paint: &str, rest: &[Vec<u8>]) -> ([u8; 3], String) {
    let page = read(&painted(space, paint, rest));
    (middle(&page), format!("{:?}", page.unsupported))
}

/// A tint transform of two values for an alternate of three: refused whatever the inks are.
const MISFIT: &str = "<< /FunctionType 2 /Domain [0 1] /C0 [0 0] /C1 [1 1] /N 1 >>";

/// **Review 3384's C05 and 3376's N01.** §8.6.6.5: a `DeviceN` tint is subtractive, as a
/// `Separation`'s is, whose 1.0 is "the darkest" (§8.6.6.4). A space of one colourant that was refused
/// drew full ink as white, and one of three reported an operand count that was the file's own.
#[test]
fn full_ink_of_a_refused_devicen_space_is_never_white() {
    let one = format!("[/DeviceN [/Spot] /DeviceRGB {MISFIT}]");
    for (paint, wanted) in [("1 scn", [0; 3]), ("0 scn", [255; 3])] {
        let (drawn, said) = inked(&one, paint, &[]);
        assert_eq!(drawn, wanted, "{paint}");
        assert!(said.contains("TintOutputs"), "{said}");
    }
    // An array that ends after its family's name still takes one tint.
    for (paint, wanted) in [("1 scn", [0; 3]), ("0 scn", [255; 3])] {
        let (drawn, said) = inked("[/Separation]", paint, &[]);
        assert_eq!(drawn, wanted, "{paint}");
        assert!(said.contains("AlternateSpace"), "{said}");
    }
    let program = hostile_shapes::stream(
        "/FunctionType 4 /Domain [0 1 0 1 0 1] /Range [0 1 0 1]",
        b"{ pop }",
    );
    let three = "[/DeviceN [/One /Two /Three] /DeviceRGB 6 0 R]";
    for (paint, wanted) in [("1 1 1 scn", [0; 3]), ("0 0 0 scn", [255; 3])] {
        let page = read(&painted(three, paint, std::slice::from_ref(&program)));
        assert_eq!(middle(&page), wanted, "{paint}");
        // The three operands are the three the space takes, so the space is all there is to say.
        assert_eq!(page.unsupported.len(), 1, "{:?}", page.unsupported);
        assert!(page.repaired.is_empty(), "{:?}", page.repaired);
    }
}

/// §8.6.6.5 reserves `Cyan`, `Magenta`, `Yellow` and `Black` for the process colourants of a CMYK
/// device, so a refused space that names them is drawn as `DeviceCMYK` draws them, and an ink Table
/// 70's `/Colorants` describes as it is described there: §8.6.6.4's alternate of green.
#[test]
fn a_refused_devicen_space_keeps_what_the_file_says_of_its_inks() {
    let two = hostile_shapes::stream(
        "/FunctionType 4 /Domain [0 1 0 1] /Range [0 1 0 1]",
        b"{ exch }",
    );
    let (drawn, _) = inked(
        "[/DeviceN [/Yellow /Black] /DeviceRGB 6 0 R]",
        "1 0 scn",
        std::slice::from_ref(&two),
    );
    let yellow = read(&drawing("/DeviceCMYK", "0 0 1 0 k 0 0 10 10 re f", &[]));
    assert_eq!(drawn, middle(&yellow));

    let green = "[/Separation /Two /DeviceRGB \
                 << /FunctionType 2 /Domain [0 1] /C0 [1 1 1] /C1 [0 1 0] /N 1 >>]";
    let space =
        format!("[/DeviceN [/One /Two] /DeviceRGB 6 0 R << /Colorants << /Two {green} >> >>]");
    let (drawn, _) = inked(&space, "0 1 scn", std::slice::from_ref(&two));
    assert_eq!(drawn, [0, 255, 0]);
    let (drawn, _) = inked(&space, "1 1 scn", &[two]);
    assert_eq!(drawn, [0, 0, 0]);
}

/// The alternate space of either family is a required element. Without one that is read the inks are
/// still inks, and the page says that it was the alternate.
#[test]
fn an_ink_whose_alternate_is_not_read_is_drawn_as_an_ink() {
    for space in [
        "[/Separation /Spot /NoSuchSpace << /FunctionType 2 /Domain [0 1] /N 1 >>]",
        "[/Separation /Spot]",
        "[/DeviceN [/Spot] null null]",
    ] {
        let (drawn, said) = inked(space, "1 scn", &[]);
        assert_eq!(drawn, [0; 3], "{space}");
        assert!(said.contains("AlternateSpace"), "{space}: {said}");
    }
}

/// **Review 3384's C06.** The report says what stood in for the space, and an image in a refused
/// `Separation` was not drawn at all. Its samples are the same tints: 255 is the darkest.
#[test]
fn an_image_in_a_refused_ink_is_drawn_as_the_operator_is() {
    let image = |sample: u8| {
        hostile_shapes::stream(
            "/Type /XObject /Subtype /Image /Width 1 /Height 1 /BitsPerComponent 8 \
             /ColorSpace /Cs1",
            &[sample],
        )
    };
    let space = format!("[/Separation /Spot /DeviceRGB {MISFIT}]");
    for (sample, wanted) in [(255, [0; 3]), (0, [255; 3])] {
        let document = drawing(&space, "q 10 0 0 10 0 0 cm /Im1 Do Q", &[image(sample)]);
        let page = read(&document);
        assert_eq!(page.unsupported.len(), 1, "{:?}", page.unsupported);
        assert_eq!(middle(&page), wanted);
    }
}

/// Where the standard has something better than a refused space's inks, that is drawn: the device
/// space a `/DefaultCMYK` was to replace (§8.6.5.6), and an `NChannel` space's own tint transform
/// where its attributes dictionary gives a process space that is refused (§8.6.6.5).
#[test]
fn a_refused_space_displaces_nothing_the_file_says_better() {
    let objects = |default: &str, content: &str| {
        vec![
            b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] \
                 /Resources << /ColorSpace << {default} >> >> /Contents 4 0 R >>"
            )
            .into_bytes(),
            hostile_shapes::stream("", content.as_bytes()),
        ]
    };
    let page = |default: &str, content: &str| {
        let file = hostile_shapes::file(&objects(default, content), 1, "");
        read(&Document::open(file).expect("the table is exact"))
    };
    // Review 3394's C03: `k` and `K` select the space as `cs` does, and said nothing of it. A page
    // that does both says it once.
    for content in [
        "/DeviceCMYK cs 1 0 0 0 scn 0 0 10 10 re f",
        "1 0 0 0 k 0 0 10 10 re f",
        "1 0 0 0 K 10 w 0 5 m 10 5 l S",
        "1 0 0 0 k /DeviceCMYK cs 1 0 0 0 scn 0 0 10 10 re f",
    ] {
        let refused = page(
            &format!("/DefaultCMYK [/DeviceN [/A /B /C /D] /DeviceRGB {MISFIT}]"),
            content,
        );
        assert_eq!(middle(&refused), middle(&page("", content)), "{content}");
        assert_eq!(refused.unsupported.len(), 1, "{:?}", refused.unsupported);
        let said = format!("{:?}", refused.unsupported);
        assert!(said.contains("WithoutTheDefault"), "{content}: {said}");
    }
    for (family, content) in [
        ("Gray", "0.5 g 0 0 10 10 re f"),
        ("RGB", "1 0 0 rg 0 0 10 10 re f"),
    ] {
        let refused = page(
            &format!("/Default{family} [/Separation /A /DeviceRGB {MISFIT}]"),
            content,
        );
        let said = format!("{:?}", refused.unsupported);
        assert!(said.contains("WithoutTheDefault"), "{content}: {said}");
    }

    let green = "<< /FunctionType 2 /Domain [0 1] /C0 [1 1 1] /C1 [0 1 0] /N 1 >>";
    let (drawn, said) = inked(
        &format!(
            "[/DeviceN [/Spot] /DeviceRGB {green} << /Subtype /NChannel /Process << \
             /ColorSpace [/Separation /Spot /DeviceRGB {MISFIT}] /Components [/Spot] >> >>]"
        ),
        "1 scn",
        &[],
    );
    assert_eq!(drawn, [0, 255, 0]);
    assert!(said.contains("WithoutTheDescription"), "{said}");
}

/// A one-page file under an output intent whose `/DestOutputProfile` is `profile`, painting six
/// tenths of each of `DeviceRGB`'s components.
fn under_an_intent(profile: &str, rest: &[Vec<u8>]) -> Document {
    intended(profile, "", "0.6 0.6 0.6 rg 0 0 10 10 re f", rest)
}

/// The same with `entries` in the page's dictionary and its content given.
fn intended(profile: &str, entries: &str, content: &str, rest: &[Vec<u8>]) -> Document {
    let mut objects = vec![
        format!(
            "<< /Type /Catalog /Pages 2 0 R /OutputIntents [<< /Type /OutputIntent \
             /S /GTS_PDFA1 /DestOutputProfile {profile} >>] >>"
        )
        .into_bytes(),
        b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
        format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Contents 4 0 R {entries} >>")
            .into_bytes(),
        hostile_shapes::stream("", content.as_bytes()),
    ];
    objects.extend(rest.iter().cloned());
    Document::open(hostile_shapes::file(&objects, 1, "")).expect("the table is exact")
}

/// **Review 3384's C04.** An output intent's profile that is damaged, is none, or is no stream was
/// passed over and the page drawn as though the file stated no intent, in silence (§14.11.5).
#[test]
fn an_output_intent_whose_profile_is_not_used_is_said() {
    let class = "model/output-intent-profile-unusable";
    let mut tags = straight_rgb();
    let whole = profile(2, *b"mntr", *b"RGB ", &tags);
    tags.retain(|(name, _)| name != b"rTRC");
    let damaged = profile(2, *b"mntr", *b"RGB ", &tags);
    for (stated, rest, at) in [
        ("5 0 R", profile_object("/N 3", &damaged), object(5)),
        ("5 0 R", profile_object("/N 3", b"no profile"), object(5)),
        ("(a string)", Vec::new(), Site::WholeFile),
    ] {
        let document = under_an_intent(stated, &rest);
        let page = read(&document);
        assert!(page.is_complete(), "{:?}", page.unsupported);
        let told: Vec<_> = page.repaired.iter().map(|class| class.name).collect();
        assert_eq!(told, [class], "{stated}");
        assert!(
            document
                .repairs()
                .iter()
                .any(|repair| repair.class.name == class && repair.at == at),
            "{stated}"
        );
    }
    for (stated, rest) in [
        ("5 0 R", profile_object("/N 3", &whole)),
        ("null", Vec::new()),
    ] {
        let page = read(&under_an_intent(stated, &rest));
        assert!(page.repaired.is_empty(), "{stated}: {:?}", page.repaired);
    }
}

/// **Review 3384's C07.** A group's `/CS` is read before the first operator that names the same
/// stream, by a reader that reported nothing, and the operator then found the space remembered: the
/// page said nothing of its profile. What is said does not depend on who read it first, or whether
/// anybody read it after.
#[test]
fn what_is_said_of_a_space_does_not_depend_on_who_read_it_first() {
    let data = profile(2, [0; 4], *b"RGB ", &straight_rgb());
    let class = "colour/icc-device-class";
    let form = hostile_shapes::stream(
        "/Type /XObject /Subtype /Form /BBox [0 0 10 10] \
         /Group << /S /Transparency /I true /CS [/ICCBased 7 0 R] >> \
         /Resources << /ColorSpace << /Cs1 5 0 R >> >>",
        b"0 0 10 10 re f",
    );
    let stream = hostile_shapes::stream("/N 3", &data);
    for content in [
        "/Im1 Do",
        "/Im1 Do /Cs1 cs 0.6 0.6 0.6 sc 0 0 10 10 re f",
        "/Cs1 cs 0.6 0.6 0.6 sc 0 0 10 10 re f /Im1 Do",
    ] {
        let document = drawing(
            "[/ICCBased 7 0 R]",
            content,
            &[form.clone(), stream.clone()],
        );
        assert_eq!(said(&read(&document)), [class], "{content}");
    }
}

/// **3376's N04.** The second page is answered from what the document keeps of the first, and is
/// told what the first was.
#[test]
fn a_page_answered_from_the_documents_memory_is_told_too() {
    let data = profile(2, [0; 4], *b"RGB ", &straight_rgb());
    let page = b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Resources << \
          /ColorSpace << /Cs1 [/ICCBased 6 0 R] >> >> /Contents 5 0 R >>";
    let objects = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        b"<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>".to_vec(),
        page.to_vec(),
        page.to_vec(),
        hostile_shapes::stream("", b"/Cs1 cs 0.6 0.6 0.6 sc 0 0 10 10 re f"),
        hostile_shapes::stream("/N 3", &data),
    ];
    let document =
        Document::open(hostile_shapes::file(&objects, 1, "")).expect("the table is exact");
    let pages = Pages::new(&document);
    let fonts = pdf_model::FontCache::new();
    let view = pdf_model::view::ViewState::of(&document);
    for index in 0..2 {
        let page = pages.get(index).expect("two pages");
        let drawn = pdf_model::content::interpret_with_fonts(&document, &page, &view, &fonts);
        assert_eq!(said(&drawn), ["colour/icc-device-class"], "page {index}");
    }
}

/// **3376's N03.** Table 65 requires `/N`, and gives the alternate "the number of components specified
/// by N". A profile without the one is used and an alternate of another count is drawn by its own,
/// and either is said.
#[test]
fn a_profile_stream_without_n_or_with_another_alternate_is_said() {
    let whole = profile(2, *b"mntr", *b"RGB ", &straight_rgb());
    let document = painted(
        "[/ICCBased 6 0 R]",
        "0.6 0.6 0.6 sc",
        &profile_object("", &whole),
    );
    let drawn = repaired(&document, "colour/icc-components-unusable", object(6));
    assert_eq!(drawn, GREY_OF_LIGHT);

    let document = painted(
        "[/ICCBased 6 0 R]",
        "0.6 sc",
        &profile_object("/N 3 /Alternate /DeviceGray", b"no profile"),
    );
    let page = read(&document);
    let mut told = said(&page);
    told.sort_unstable();
    assert_eq!(
        told,
        [
            "colour/icc-alternate-mismatched",
            "colour/icc-profile-unusable"
        ]
    );
    assert_eq!(middle(&page), GREY_OF_THE_DEVICE);
}

/// **3376's N02.** A saturation table whose header is right and whose body ends early is passed over
/// for the colour, as one that does not fit is, and was in silence.
#[test]
fn an_intents_table_that_ends_early_is_passed_over_and_said() {
    let mut tags = straight_rgb();
    tags.push((
        *b"A2B2",
        [
            b"mft2\0\0\0\0\x03\x03\x02\0".as_slice(),
            &[0; 36],
            &[0, 2, 0, 2],
        ]
        .concat(),
    ));
    let data = profile(2, *b"mntr", *b"RGB ", &tags);
    let document = painted(
        "[/ICCBased 6 0 R]",
        "/Saturation ri 0.6 0.6 0.6 sc",
        &profile_object("/N 3 /Alternate /DeviceRGB", &data),
    );
    let drawn = repaired(&document, "colour/icc-table-passed-over", object(6));
    assert_eq!(drawn, GREY_OF_LIGHT);
}

/// A table for another intent that states more entries than this reader reads of one: it is a bound
/// of this reader's and no damage, so the document records a cut, the page says no repair, and the
/// colour's own transform is used (ADR 10420).
#[test]
fn an_intents_table_past_the_bound_is_a_cut_and_the_colour_is_drawn() {
    let mut tags = straight_rgb();
    // 255 grid points a side are 255³ × 3 entries, over 2^22.
    tags.push((
        *b"A2B2",
        [
            b"mft2\0\0\0\0\x03\x03\xFF\0".as_slice(),
            &[0; 36],
            &[0, 2, 0, 2],
        ]
        .concat(),
    ));
    let data = profile(2, *b"mntr", *b"RGB ", &tags);
    let document = painted(
        "[/ICCBased 6 0 R]",
        "/Saturation ri 0.6 0.6 0.6 sc",
        &profile_object("/N 3 /Alternate /DeviceRGB", &data),
    );
    let page = read(&document);
    assert_eq!(told(&page), Vec::<&str>::new());
    assert_eq!(middle(&page), GREY_OF_LIGHT);
    let cuts: Vec<_> = document.cuts().iter().map(|cut| cut.bound.name).collect();
    assert_eq!(cuts, ["colour/icc-clut-entries"]);
}

/// `data` as one stored block of deflate data in its zlib wrapper (RFC 1950, RFC 1951), under its
/// own check value or, where `right` is false, under one that is not its own.
fn zlib(data: &[u8], right: bool) -> Vec<u8> {
    let length = u16::try_from(data.len()).expect("one block");
    let mut out = vec![0x78, 0x01, 0x01];
    out.extend(length.to_le_bytes());
    out.extend((!length).to_le_bytes());
    out.extend(data);
    let (mut a, mut b) = (1u32, 0u32);
    for byte in data {
        a = (a + u32::from(*byte)) % 65_521;
        b = (b + a) % 65_521;
    }
    let sum = ((b << 16) | a) ^ u32::from(!right);
    out.extend(sum.to_be_bytes());
    out
}

/// The repairs a page says.
fn told(page: &Interpretation) -> Vec<&'static str> {
    page.repaired.iter().map(|class| class.name).collect()
}

/// **Review 3394's C01.** An intent states no `/Alternate`, so declining a profile whose stream
/// decoded to its end under a wrong check value loses what the producer said of every device colour.
/// It is used and said (ADR 10522). A stream that stops short is a prefix of a directory whose tables
/// lie further on, and is not. An `ICCBased` space of the same bytes has its alternate (§8.6.5.5).
#[test]
fn an_intents_profile_under_a_wrong_check_value_is_used_and_said() {
    let whole = profile(2, *b"mntr", *b"RGB ", &straight_rgb());
    let flate = |data: &[u8]| profile_object("/N 3 /Filter /FlateDecode", data);
    let sound = read(&under_an_intent("5 0 R", &flate(&zlib(&whole, true))));
    assert_eq!(middle(&sound), GREY_OF_LIGHT);
    assert_eq!(told(&sound), Vec::<&str>::new());

    let document = under_an_intent("5 0 R", &flate(&zlib(&whole, false)));
    let page = read(&document);
    assert!(page.is_complete(), "{:?}", page.unsupported);
    assert_eq!(middle(&page), GREY_OF_LIGHT);
    assert_eq!(told(&page), ["model/output-intent-profile-doubted"]);

    let mut short = zlib(&whole, true);
    short.truncate(200);
    let page = read(&under_an_intent("5 0 R", &flate(&short)));
    assert_eq!(middle(&page), GREY_OF_THE_DEVICE);
    assert_eq!(told(&page), ["model/output-intent-profile-unusable"]);

    // One stream under both readings, in either order.
    let page = "/Resources << /ColorSpace << /Cs1 [/ICCBased 5 0 R] >> >>";
    for (content, wanted) in [
        (
            "0.6 0.6 0.6 rg 0 0 10 10 re f /Cs1 cs 0.6 0.6 0.6 sc 0 0 10 10 re f",
            0,
        ),
        (
            "/Cs1 cs 0.6 0.6 0.6 sc 0 0 10 10 re f 0.6 0.6 0.6 rg 0 0 10 10 re f",
            1,
        ),
    ] {
        let document = intended("5 0 R", page, content, &flate(&zlib(&whole, false)));
        let page = read(&document);
        // The device space of `/N` is itself read under no intent (Table 65).
        assert_eq!(
            middle(&page),
            [GREY_OF_THE_DEVICE, GREY_OF_LIGHT][wanted],
            "{content}"
        );
        assert_eq!(
            told(&page),
            [
                "colour/icc-profile-unusable",
                "model/output-intent-profile-doubted"
            ]
        );
    }
}

/// A sound profile of a version this reader does not read, over `space`.
fn of_a_later_version(space: [u8; 4], n: u8) -> Vec<Vec<u8>> {
    profile_object(
        &format!("/N {n}"),
        &profile(5, *b"mntr", space, &straight_rgb()),
    )
}

/// **Review 3394's C02.** §14.11.5: "PDF processors are free to disregard it". A page that paints no
/// colour the intent would have decided is drawn as it would have been with it, so it is whole,
/// whatever it selects and does not paint (ADR 10523).
#[test]
fn a_page_an_unread_intent_decides_nothing_of_is_whole() {
    let resources = "/Resources << /ColorSpace << \
                     /Cs1 [/CalRGB << /WhitePoint [0.9505 1 1.089] >>] >> >>";
    let by_default = "/Resources << /ColorSpace << \
                      /DefaultRGB [/CalRGB << /WhitePoint [0.9505 1 1.089] >>] >> >>";
    for (entries, content) in [
        (resources, "/Cs1 cs 0.6 0.6 0.6 sc 0 0 10 10 re f"),
        (resources, "1 0 0 rg /Cs1 cs 0.6 0.6 0.6 sc 0 0 10 10 re f"),
        ("", "0.6 g 0 0 10 10 re f"),
        ("", "0 0 0 1 k 0 0 10 10 re f"),
        (by_default, "0.6 0.6 0.6 rg 0 0 10 10 re f"),
        ("", ""),
    ] {
        let page = read(&intended(
            "5 0 R",
            entries,
            content,
            &of_a_later_version(*b"RGB ", 3),
        ));
        assert!(page.is_complete(), "{content}: {:?}", page.unsupported);
        assert!(page.repaired.is_empty(), "{content}: {:?}", page.repaired);
    }
    // Nor is one told of an intent that is damaged.
    let page = read(&intended(
        "5 0 R",
        resources,
        "/Cs1 cs 0.6 0.6 0.6 sc 0 0 10 10 re f",
        &profile_object("/N 3", b"no profile"),
    ));
    assert!(page.repaired.is_empty(), "{:?}", page.repaired);
}

/// The other half: wherever a page paints a colour the intent would have decided, it is told, once.
#[test]
fn a_page_that_paints_what_an_unread_intent_decides_is_told() {
    let axial = "<< /ShadingType 2 /ColorSpace /DeviceRGB /Coords [0 0 10 0] /Extend [true true] \
                 /Function << /FunctionType 2 /Domain [0 1] /C0 [1 0 0] /C1 [1 0 0] /N 1 >> >>";
    let resources = format!(
        "/Resources << /ColorSpace << /Ink [/Separation /Spot /DeviceRGB << /FunctionType 2 \
         /Domain [0 1] /C0 [1 1 1] /C1 [1 0 0] /N 1 >>] /Table [/Indexed /DeviceRGB 0 <FF0000>] \
         /Poured [/Pattern /DeviceRGB] >> /Shading << /Sh1 {axial} >> \
         /Pattern << /Shaded << /PatternType 2 /Shading {axial} >> /Cell 6 0 R >> \
         /XObject << /Im1 7 0 R >> >>"
    );
    let cell = hostile_shapes::stream(
        "/PatternType 1 /PaintType 2 /TilingType 1 /BBox [0 0 10 10] /XStep 10 /YStep 10 \
         /Resources << >>",
        b"0 0 10 10 re f",
    );
    let image = hostile_shapes::stream(
        "/Type /XObject /Subtype /Image /Width 1 /Height 1 /BitsPerComponent 8 \
         /ColorSpace /DeviceRGB",
        &[255, 0, 0],
    );
    let mut rest = of_a_later_version(*b"RGB ", 3);
    rest.extend([cell, image]);
    for content in [
        "1 0 0 rg 0 0 10 10 re f 0 1 0 rg 0 0 10 10 re f",
        "1 0 0 RG 0 5 m 10 5 l S",
        "/DeviceRGB cs 1 0 0 sc 0 0 10 10 re f",
        "/Ink cs 1 scn 0 0 10 10 re f",
        "/Table cs 0 sc 0 0 10 10 re f",
        "/Sh1 sh",
        "/Pattern cs /Shaded scn 0 0 10 10 re f",
        "/Poured cs 1 0 0 /Cell scn 0 0 10 10 re f",
        "q 10 0 0 10 0 0 cm /Im1 Do Q",
        "1 0 0 rg q 10 0 0 10 0 0 cm BI /W 1 /H 1 /IM true ID \x00 EI Q",
    ] {
        let page = read(&intended("5 0 R", &resources, content, &rest));
        assert_eq!(
            page.unsupported.len(),
            1,
            "{content}: {:?}",
            page.unsupported
        );
        let said = format!("{:?}", page.unsupported);
        assert!(said.contains("WithoutTheIntent"), "{content}: {said}");
    }
}

/// Four components: a grey is the press's black ink (§10.3.2), a page whose group is `DeviceCMYK` is
/// composited in the press (§11.4.7), and an intent past a bound of this reader's names it.
#[test]
fn an_unread_press_is_told_of_where_it_would_have_composited() {
    let cal = "/Resources << /ColorSpace << \
               /Cs1 [/CalRGB << /WhitePoint [0.9505 1 1.089] >>] >> >>";
    let group = format!("{cal} /Group << /S /Transparency /CS /DeviceCMYK >>");
    let paint = "/Cs1 cs 0.6 0.6 0.6 sc 0 0 10 10 re f";
    for (entries, content, whole) in [
        (cal, paint, true),
        (group.as_str(), paint, false),
        (cal, "0.6 g 0 0 10 10 re f", false),
        (cal, "0 0 0 1 k 0 0 10 10 re f", false),
        (cal, "1 0 0 rg 0 0 10 10 re f", true),
    ] {
        let page = read(&intended(
            "5 0 R",
            entries,
            content,
            &of_a_later_version(*b"CMYK", 4),
        ));
        let said = format!("{:?}", page.unsupported);
        assert_eq!(page.is_complete(), whole, "{entries} {content}: {said}");
        assert_eq!(said.contains("WithoutTheIntent"), !whole, "{said}");
    }

    let mut tags = straight_rgb();
    tags[3].1 = [
        b"curv\0\0\0\0".as_slice(),
        &((1u32 << 17) + 1).to_be_bytes(),
    ]
    .concat();
    let past = profile(2, *b"mntr", *b"RGB ", &tags);
    let page = read(&under_an_intent("5 0 R", &profile_object("/N 3", &past)));
    let said = format!("{:?}", page.unsupported);
    assert!(
        said.contains("WithoutTheIntent") && said.contains("colour/icc-curve-points"),
        "{said}"
    );
}

/// **Review 3394's C06.** Where a profile is not used, Table 65's `/Alternate` is drawn, and a device
/// space there is what the dictionary in force says it is (§8.6.5.6). The page's `/DefaultRGB` is of
/// gamma 2.2 and the form states none, so the form's grey is the device's.
#[test]
fn an_alternate_is_read_under_the_dictionary_that_names_it() {
    let form = |number: u32| {
        hostile_shapes::stream(
            &format!(
                "/Type /XObject /Subtype /Form /BBox [0 0 10 10] \
                 /Resources << /ColorSpace << /C {number} 0 R >> >>"
            ),
            b"/C cs 0.6 0.6 0.6 sc 0 0 10 10 re f",
        )
    };
    let page = |content: &[u8]| {
        let objects = vec![
            b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
            b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec(),
            b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Resources << /ColorSpace << \
              /C 6 0 R /DefaultRGB [/CalRGB << /WhitePoint [0.9505 1 1.089] /Gamma [5 5 5] >>] >> \
              /XObject << /Fm1 5 0 R >> >> /Contents 4 0 R >>"
                .to_vec(),
            hostile_shapes::stream("", content),
            form(6),
            b"[/ICCBased 7 0 R]".to_vec(),
            hostile_shapes::stream("/N 3 /Alternate /DeviceRGB", b"no profile"),
        ];
        read(&Document::open(hostile_shapes::file(&objects, 1, "")).expect("the table is exact"))
    };
    assert_eq!(middle(&page(b"/Fm1 Do")), GREY_OF_THE_DEVICE);
    let after = page(b"/C cs 0.6 0.6 0.6 sc 0 0 10 10 re f /Fm1 Do");
    assert_eq!(middle(&after), GREY_OF_THE_DEVICE);
    let before = page(b"/Fm1 Do /C cs 0.6 0.6 0.6 sc 0 0 10 10 re f");
    assert_ne!(middle(&before), GREY_OF_THE_DEVICE);
}

/// **Review 3394's C07.** The page's own group and a soft mask's state a `/CS` that no operator
/// names, and the page is told of its profile.
#[test]
fn a_page_groups_and_a_soft_masks_spaces_are_heard() {
    let data = profile(2, [0; 4], *b"RGB ", &straight_rgb());
    let mask = hostile_shapes::stream(
        "/Type /XObject /Subtype /Form /BBox [0 0 10 10] \
         /Group << /S /Transparency /CS [/ICCBased 6 0 R] >>",
        b"1 g 0 0 10 10 re f",
    );
    for (entries, content) in [
        (
            "/Group << /S /Transparency /CS [/ICCBased 6 0 R] >>",
            "0.5 g 0 0 10 10 re f",
        ),
        (
            "/Resources << /ExtGState << /Gs1 << /SMask << /S /Luminosity /G 7 0 R >> >> >> >>",
            "/Gs1 gs 0.5 g 0 0 10 10 re f",
        ),
    ] {
        let document = intended(
            "null",
            entries,
            content,
            &[
                b"null".to_vec(),
                hostile_shapes::stream("/N 3", &data),
                mask.clone(),
            ],
        );
        assert_eq!(
            said(&read(&document)),
            ["colour/icc-device-class"],
            "{entries}"
        );
    }
}

/// The same finding: a shading in a refused `Separation` is drawn by its ink, full ink black and
/// none white (ADR 10474).
#[test]
fn a_shading_in_a_refused_ink_is_drawn_by_it() {
    for (tint, wanted) in [(1, [0; 3]), (0, [255; 3])] {
        let document = intended(
            "null",
            &format!(
                "/Resources << /Shading << /Sh1 << /ShadingType 2 /Coords [0 0 10 0] \
                 /ColorSpace [/Separation /Spot /DeviceRGB {MISFIT}] /Extend [true true] \
                 /Function << /FunctionType 2 /Domain [0 1] /C0 [{tint}] /C1 [{tint}] /N 1 >> \
                 >> >> >>"
            ),
            "/Sh1 sh",
            &[],
        );
        let page = read(&document);
        assert_eq!(middle(&page), wanted);
        assert_eq!(page.unsupported.len(), 1, "{:?}", page.unsupported);
    }
}

/// **Review 3171's G05.** §8.6.8 reserves four names of those `cs` takes, and §8.9.7's `G`, `RGB` and
/// `CMYK` are an inline image's. A resource a producer named so is that resource; one that is not
/// there is drawn as the family its name abbreviates, and said (ADR 10526).
#[test]
fn a_resource_named_as_an_inline_images_space_is_the_resource() {
    let green = "[/Separation /Spot /DeviceRGB \
                 << /FunctionType 2 /Domain [0 1] /C0 [1 1 1] /C1 [0 1 0] /N 1 >>]";
    let class = "colour/family-named-in-short";
    for name in ["G", "RGB", "CMYK", "CalGray", "CalRGB"] {
        let entries = format!("/Resources << /ColorSpace << /{name} {green} >> >>");
        let content = format!("/{name} cs 1 scn 0 0 10 10 re f");
        let page = read(&intended("null", &entries, &content, &[]));
        assert!(page.is_complete(), "{:?}", page.unsupported);
        assert_eq!(middle(&page), [0, 255, 0], "{name}");
        assert!(page.repaired.is_empty(), "{:?}", page.repaired);
    }
    for (content, wanted) in [
        ("/RGB cs 1 0 0 sc 0 0 10 10 re f", [255, 0, 0]),
        ("/G cs 0.6 sc 0 0 10 10 re f", GREY_OF_THE_DEVICE),
    ] {
        let page = read(&intended("null", "", content, &[]));
        assert!(page.is_complete(), "{:?}", page.unsupported);
        assert_eq!(middle(&page), wanted);
        assert_eq!(said(&page), [class]);
    }
    // In an inline image the short name is the device family, whatever the resources hold.
    let page = read(&intended(
        "null",
        &format!("/Resources << /ColorSpace << /G {green} >> >>"),
        "q 10 0 0 10 0 0 cm BI /W 1 /H 1 /BPC 8 /CS /G ID \x7F EI Q",
        &[],
    ));
    assert!(page.repaired.is_empty(), "{:?}", page.repaired);
    assert_eq!(middle(&page), [127; 3]);
}
