//! A transfer function written into the colours it decides (ADR 11618): the page keeps its content, and a
//! window shows what it showed.

use super::a_folder_of_files::{shipped, sized};
use super::the_picture_is_always_had::drawn_at;
use super::*;

/// An inversion, a power and one that leaves red alone.
const FUNCTIONS: &str = "/ExtGState << /Inverse << /TR 6 0 R >> /Apart << /TR2 [7 0 R \
     << /FunctionType 2 /Domain [0 1] /C0 [0] /C1 [1] /N 1 >> 6 0 R 7 0 R] >> \
     /None << /TR /Identity >> >>";

/// The profile that stops at any loss: what it converts has lost nothing.
const STRICT: &str = "refuse-any-loss";

fn page(target: Target, resources: &str, objects: Vec<Vec<u8>>, content: &str) -> Vec<u8> {
    let base = if target == Target::Two(Level::B) {
        Conforming::part_two()
    } else {
        Conforming::default()
    };
    Conforming {
        resources: format!("{FUNCTIONS} {resources}"),
        objects: vec![
            "<< /FunctionType 2 /Domain [0 1] /C0 [1] /C1 [0] /N 1 >>".to_owned(),
            "<< /FunctionType 2 /Domain [0 1] /C0 [0] /C1 [1] /N 2 >>".to_owned(),
        ],
        binary_objects: objects,
        contents: Some((String::new(), content.as_bytes().to_vec())),
        ..base
    }
    .build()
}

/// The sample furthest from its counterpart in the two drawings.
fn apart(left: &[u8], right: &[u8]) -> u8 {
    let (left, right) = (drawn_at(left, 72.0).data, drawn_at(right, 72.0).data);
    assert_eq!(left.len(), right.len());
    let (most, at) = left
        .iter()
        .zip(&right)
        .enumerate()
        .map(|(at, (left, right))| (left.abs_diff(*right), at))
        .max()
        .expect("a page");
    eprintln!("the furthest sample is {at}, {most} steps");
    most
}

/// Converts `source` and holds the output to the target, to the source's drawing and to having no picture.
fn carried(name: &str, target: Target, source: &[u8]) -> Document {
    for_verapdf(&format!("source-{name}.pdf"), source);
    let (report, output) = convert_with_plan(source, &shipped(STRICT, target));
    let output = output.unwrap_or_else(|| panic!("{name}: {}", conversion(&report).render()));
    let held = holds(&output, target);
    assert_eq!(held.verdict(), Verdict::Conforms, "{}", held.render());
    for_verapdf(
        &format!(
            "carried-{name}-{}.pdf",
            target.to_string().replace('/', "-")
        ),
        &output,
    );
    let said = conversion(&report).carried_transfers.clone().expect("said");
    assert!(said.contains("/FunctionType 2"), "{said}");
    let without = Document::open(output.clone()).expect("it opens");
    assert!(the_packet_of(&without).contains("carried in the colours"));
    // One step of 256 is the rounding of an operand. Every edge is on a pixel's: this viewer applies a function
    // after it has mixed a pixel an edge crosses, where the carried colour is mixed itself.
    let most = apart(&output, source);
    assert!(most <= 1, "{name}: {most} steps of 256 from the source");
    without
}

#[test]
fn colours_set_before_in_and_after_a_function_are_drawn_as_they_were() {
    let content = "0.5 0 0 0.5 0 0 cm 1 0.6 0.4 RG 0.2 g 8 w q /Inverse gs 10 10 80 80 re B \
         0.9 0.1 0.3 rg 100 10 80 80 re f /DeviceRGB cs 0.2 0.3 0.4 sc 100 100 80 80 re f \
         /DeviceGray cs 0.25 sc 10 100 80 80 re f 0.75 sc 20 110 20 20 re f \
         /Apart gs 10 200 80 80 re B /None gs 100 200 80 80 re B 0.5 sc 110 210 10 10 re f Q \
         10 300 80 80 re B 0.1 0.9 0.5 rg /Apart gs 100 300 80 80 re B";
    for target in [Target::Two(Level::B), Target::Four(Flavour::Plain)] {
        let source = page(target, "", Vec::new(), content);
        // The functions show: the file without them is drawn otherwise.
        let plain = page(
            target,
            "",
            Vec::new(),
            &content.replace("/Inverse gs", "").replace("/Apart gs", ""),
        );
        assert!(apart(&source, &plain) > 100);
        carried("colours", target, &source);
    }
}

#[test]
fn images_take_a_table_or_a_decode_and_keep_their_samples() {
    let grey: Vec<u8> = (0..=255).collect();
    let rgb: Vec<u8> = (0..192u8).map(|sample| sample / 4 * 5).collect();
    let image = |space: &str, bits: u32, width: u32, height: u32, more: &str, data: &[u8]| {
        sized(
            &format!(
                "/Type /XObject /Subtype /Image /Width {width} /Height {height} /BitsPerComponent {bits} \
                 /ColorSpace {space} {more}"
            ),
            data,
        )
    };
    let objects = vec![
        image("/DeviceGray", 8, 16, 16, "", &grey),
        image("/DeviceGray", 1, 8, 2, "/Decode [1 0]", &[0xF0, 0xCC]),
        image("/DeviceRGB", 8, 8, 8, "", &rgb),
        image(
            "[/Indexed /DeviceRGB 1 <FF8000004080>]",
            1,
            8,
            2,
            "",
            &[0xF0, 0xCC],
        ),
        sized(
            "/Type /XObject /Subtype /Image /Width 8 /Height 2 /BitsPerComponent 1 /ImageMask true",
            &[0xF0, 0xCC],
        ),
    ];
    let resources = "/XObject << /Grey 8 0 R /Bits 9 0 R /Rgb 10 0 R /Table 11 0 R /Mask 12 0 R >>";
    let mut content = String::from("0.5 0 0 0.5 0 0 cm 0.3 0.6 0.1 rg /Inverse gs ");
    for (index, name) in ["Grey", "Bits", "Rgb", "Table", "Mask"].iter().enumerate() {
        let _ = write!(
            content,
            "q 64 0 0 64 10 {} cm /{name} Do Q ",
            10 + index * 70
        );
    }
    // The same image under another function, and under none.
    content.push_str(
        "/Apart gs q 64 0 0 64 90 10 cm /Grey Do Q /None gs q 64 0 0 64 170 10 cm /Grey Do Q",
    );
    for target in [Target::Two(Level::B), Target::Four(Flavour::Plain)] {
        let source = page(target, resources, objects.clone(), &content);
        let document = carried("images", target, &source);
        let held = pdf_model::Pages::new(&document).get(0).expect("a page");
        let images = document.get_key(&held.resources, "XObject");
        // The grey samples are the producer's bytes, painted through a table.
        let tables = images
            .as_dict()
            .expect("images")
            .iter()
            .filter_map(|(_, image)| document.resolve(image).as_stream().cloned())
            .filter(|image| document.decoded_stream_data(image).as_deref() == Some(&grey[..]))
            .filter(|image| {
                document
                    .get_key(&image.dict, "ColorSpace")
                    .as_array()
                    .is_some()
            })
            .count();
        assert_eq!(tables, 2);
    }
}

#[test]
fn a_form_with_a_function_of_its_own_is_carried() {
    let form = sized(
        &format!("/Type /XObject /Subtype /Form /BBox [0 0 100 100] /Resources << {FUNCTIONS} >>"),
        b"2 w 0.9 0.2 0.1 rg 0.4 G q /Inverse gs 10 10 50 50 re B Q 70 70 20 20 re B",
    );
    let target = Target::Two(Level::B);
    let source = page(target, "/XObject << /Form 8 0 R >>", vec![form], "/Form Do");
    carried("form", target, &source);
}

/// What the function's own colours cannot hold is left to the rows' other answers, and never half done.
#[test]
fn a_mark_the_colours_cannot_hold_leaves_the_file_to_the_other_answers() {
    let target = Target::Two(Level::B);
    for (name, resources, content) in [
        ("cmyk", "", "/Inverse gs 0 0 0 1 k 10 10 80 80 re f"),
        (
            "transparent",
            "/ExtGState << /Inverse << /TR 6 0 R >> /Half << /ca 0.5 >> >>",
            "/Inverse gs /Half gs 1 0 0 rg 10 10 80 80 re f",
        ),
        (
            "default",
            "/ColorSpace << /DefaultRGB [/CalRGB << /WhitePoint [0.9505 1 1.089] >>] >>",
            "/Inverse gs 1 0 0 rg 10 10 80 80 re f",
        ),
        (
            "inline image",
            "",
            "/Inverse gs q 9 0 0 9 9 9 cm BI /W 1 /H 1 /BPC 8 /CS /G ID a EI Q",
        ),
    ] {
        let source = page(target, resources, Vec::new(), content);
        let (report, output) = convert_with_plan(&source, &shipped(STRICT, target));
        assert!(output.is_none(), "{name}");
        assert!(conversion(&report).carried_transfers.is_none(), "{name}");
    }
}
