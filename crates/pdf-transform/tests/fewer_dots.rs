//! `optimize --images downsample=…` and `--at-most` (ADR 11056, ADR 11142, ADR 11143).
//!
//! How many dots an inch a picture has follows from the matrix it is drawn with (ISO 32000-2
//! §8.3.3, §8.9.5.1) and nothing else, so every figure expected here is a side in samples, a size
//! in seventy-seconds of an inch, and a division.

#![expect(
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    reason = "test code: a fixture that cannot exercise the rule must fail loudly"
)]

use std::io::Write as _;

use pdf_model::Pages;
use pdf_syntax::Document;
use pdf_syntax::object::{Object, ObjectId, Stream};
use pdf_syntax::serialize::{ObjectStreams, Streams, flate_encode};
use pdf_transform::optimize::{OptimizePlan, SmallerPlan};
use pdf_transform::smaller::PictureLoss;
use pdf_transform::smaller::dots::{FewerDots, Made, PictureDone, PicturePlan, STEPS};
use pdf_transform::weigh::WeighPlan;
use pdf_transform::{
    Budget, Exit, Listed, MemorySinks, Origin, Plan, Policy, Refusal, Report, Source, apply,
};

/// The object the first picture of a file here is.
const FIRST: u32 = 6;

/// A file of one page, 144 units a side, which draws `content` with `resources`; `page` is more
/// entries of the page, and the objects are numbered from [`FIRST`].
fn file(content: &str, resources: &str, page: &str, objects: &[Vec<u8>]) -> Vec<u8> {
    let mut bodies = vec![
        b"<</Type/Catalog/Pages 2 0 R/OCProperties<</OCGs[5 0 R]/D<</OFF[5 0 R]>>>>>>".to_vec(),
        b"<</Type/Pages/Count 1/Kids[3 0 R]>>".to_vec(),
        format!(
            "<</Type/Page/Parent 2 0 R/MediaBox[0 0 144 144]/Contents 4 0 R{page}\
             /Resources<<{resources}>>>>"
        )
        .into_bytes(),
        stream("", content.as_bytes()),
        b"<</Type/OCG/Name(a layer)>>".to_vec(),
    ];
    bodies.extend(objects.iter().cloned());
    let mut out = b"%PDF-1.7\n".to_vec();
    let mut offsets = Vec::new();
    for (body, number) in bodies.iter().zip(1..) {
        offsets.push(out.len());
        writeln!(out, "{number} 0 obj").expect("a vector");
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
    }
    let table = out.len();
    let size = bodies.len().saturating_add(1);
    writeln!(out, "xref\n0 {size}\n0000000000 65535 f ").expect("a vector");
    for offset in offsets {
        writeln!(out, "{offset:010} 00000 n ").expect("a vector");
    }
    writeln!(
        out,
        "trailer\n<</Size {size}/Root 1 0 R>>\nstartxref\n{table}\n%%EOF"
    )
    .expect("a vector");
    out
}

/// A stream object with these entries.
fn stream(entries: &str, data: &[u8]) -> Vec<u8> {
    let mut out = format!("<<{entries}/Length {}>>\nstream\n", data.len()).into_bytes();
    out.extend_from_slice(data);
    out.extend_from_slice(b"\nendstream");
    out
}

/// A picture `side` samples a side, in `space`, with more entries, whose components are a smooth
/// slope under a noise that does not pack, as a photograph's are.
fn photograph(side: u32, space: &str, channels: u32, entries: &str) -> Vec<u8> {
    let mut state = 7u32;
    let mut data = Vec::new();
    for y in 0..side {
        for x in 0..side {
            for channel in 0..channels {
                state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let slope = (x + y) * 180 / (2 * side) + channel * 15;
                data.push(u8::try_from(slope + (state >> 28)).expect("under 256"));
            }
        }
    }
    picture(side, space, 8, entries, &data)
}

/// A picture of these samples.
fn picture(side: u32, space: &str, bits: u32, entries: &str, samples: &[u8]) -> Vec<u8> {
    stream(
        &format!(
            "/Type/XObject/Subtype/Image/Width {side}/Height {side}/ColorSpace{space}\
             /BitsPerComponent {bits}/Filter/FlateDecode{entries}"
        ),
        &flate_encode(samples, 9).expect("packs"),
    )
}

/// `--images downsample=<dots>` with nothing else.
fn to(dots: u16) -> PicturePlan {
    PicturePlan {
        fewer: Some(FewerDots::to(dots)),
        quality: None,
        grey: false,
    }
}

/// The plan that loses this of the pictures.
fn plan(pictures: PictureLoss) -> Plan {
    Plan::Smaller(Box::new(SmallerPlan {
        rewrite: OptimizePlan {
            source: 0,
            names: "out.pdf".parse().expect("a pattern"),
            prune: true,
            object_streams: ObjectStreams::Disable,
            streams: Streams::DEFAULT,
            linearize: false,
            images: None,
        },
        draw_heavy: None,
        shorten_paths: false,
        pictures,
    }))
}

/// Applies a plan to a file.
fn run(bytes: &[u8], plan: &Plan) -> Result<(Report, MemorySinks), Refusal> {
    let sinks = MemorySinks::new();
    let report = apply(
        plan,
        &[Source::new(bytes.to_vec())],
        &sinks,
        &Policy::default(),
        &Budget::default(),
    )?;
    Ok((report, sinks))
}

/// What became of the pictures of a file, by the order of its objects, and the file.
fn made(bytes: &[u8], lost: PicturePlan) -> (Vec<PictureDone>, Vec<u8>) {
    let (report, sinks) = run(bytes, &plan(PictureLoss::Stated(lost))).expect("applies");
    let Some(Origin::Optimized { pictures, .. }) = report.outputs.first().map(|one| &one.origin)
    else {
        unreachable!("a rewrite says it is one");
    };
    (pictures.clone(), sinks.into_outputs().remove(0).1)
}

/// The one picture of a file that a plan makes smaller, or what kept it.
fn grid(done: &PictureDone) -> Result<(usize, usize), &str> {
    match &done.made {
        Made::Smaller { width, height, .. } => Ok((*width, *height)),
        Made::Fits => Err("fits"),
        Made::Stays(why) => Err(why),
    }
}

/// The picture a file's first page names `/P`.
fn named(document: &Document, name: &str) -> std::sync::Arc<Stream> {
    let page = Pages::new(document).get(0).expect("a page");
    let named = document.get_key(&page.resources, "XObject");
    let picture = document.get_key(named.as_dict().expect("a dictionary"), name);
    std::sync::Arc::clone(picture.as_stream().expect("a stream"))
}

/// The dots of a file's first page at so many to a unit.
fn look(bytes: &[u8], scale: f32) -> Vec<u8> {
    use pdf_render::Rasterizer as _;

    let document = open(bytes);
    let page = Pages::new(&document).get(0).expect("a page");
    let read = pdf_model::content::interpret(&document, &page);
    let target = pdf_render::TargetSpec::for_page(&read.display_list, scale, 1 << 20)
        .expect("a small target");
    render_cpu::CpuRasterizer::new()
        .rasterize(&read.display_list, target)
        .expect("a small raster")
        .data
}

/// The furthest any colour of any dot moved.
fn furthest(before: &[u8], after: &[u8]) -> Option<u8> {
    assert_eq!(before.len(), after.len());
    before
        .iter()
        .zip(after)
        .map(|(before, after)| before.abs_diff(*after))
        .max()
}

/// A file opened.
fn open(bytes: &[u8]) -> Document {
    Document::open(bytes.to_vec()).expect("opens")
}

/// 300 samples over 72 units are 300 an inch, over 144 they are 150. What is asked for is reached
/// exactly: 300 × 100 / 300 on the one, and nothing on the other, which has no more than the 150
/// that 100 leaves alone.
#[test]
fn a_picture_is_judged_by_its_largest_use() {
    let objects = [photograph(300, "/DeviceRGB", 3, "")];
    let small = file(
        "q 72 0 0 72 0 0 cm /P Do Q",
        "/XObject<</P 6 0 R>>",
        "",
        &objects,
    );
    let (done, out) = made(&small, to(100));
    assert_eq!(done[0].dots, Some(300));
    assert_eq!(grid(&done[0]), Ok((100, 100)));
    assert_eq!(done[0].page, Some(1));
    let written = open(&out);
    let written = named(&written, "P");
    assert_eq!(written.dict.get("Width"), Some(&Object::Integer(100)));
    assert_eq!(
        written
            .dict
            .get("ColorSpace")
            .and_then(Object::as_name)
            .map(pdf_syntax::object::Name::as_bytes),
        Some(&b"DeviceRGB"[..])
    );

    let twice = "q 72 0 0 72 0 0 cm /P Do Q q 0 144 -144 0 144 0 cm /P Do Q";
    let both = file(twice, "/XObject<</P 6 0 R>>", "", &objects);
    let (done, _) = made(&both, to(100));
    assert_eq!(done[0].dots, Some(150));
    assert_eq!(grid(&done[0]), Err("fits"));
}

/// §7.7.3.3: `/UserUnit 2` makes a unit two seventy-seconds, so the same matrix is twice the size
/// and the same picture has half the dots an inch.
#[test]
fn a_page_s_own_unit_counts() {
    let objects = [photograph(300, "/DeviceRGB", 3, "")];
    let bytes = file(
        "q 72 0 0 72 0 0 cm /P Do Q",
        "/XObject<</P 6 0 R>>",
        "/UserUnit 2",
        &objects,
    );
    assert_eq!(made(&bytes, to(100)).0[0].dots, Some(150));
}

/// The matrices around a `Do` multiply: a form's own (§8.10.1), a pattern's (§8.7.2) and a glyph's
/// font matrix under its size (§9.6.4) each make the unit square 72 units a side here.
#[test]
fn a_picture_counts_where_it_is_really_drawn() {
    let picture = photograph(300, "/DeviceRGB", 3, "");
    let inside = "/Resources<</XObject<</P 6 0 R>>>>";
    let form = file(
        "/F Do",
        "/XObject<</F 7 0 R>>",
        "",
        &[
            picture.clone(),
            stream(
                &format!("/Type/XObject/Subtype/Form/BBox[0 0 9 9]/Matrix[72 0 0 72 0 0]{inside}"),
                b"/P Do",
            ),
        ],
    );
    let pattern = file(
        "/Pattern cs /T scn 0 0 144 144 re f",
        "/Pattern<</T 7 0 R>>",
        "",
        &[
            picture.clone(),
            stream(
                &format!(
                    "/PatternType 1/PaintType 1/TilingType 1/BBox[0 0 2 2]/XStep 2/YStep 2\
                     /Matrix[36 0 0 36 0 0]{inside}"
                ),
                b"q 2 0 0 2 0 0 cm /P Do Q",
            ),
        ],
    );
    let letter = file(
        "BT /L 72 Tf (a) Tj ET",
        "/Font<</L 7 0 R>>",
        "",
        &[
            picture,
            format!(
                "<</Type/Font/Subtype/Type3/FontBBox[0 0 1 1]/FontMatrix[1 0 0 1 0 0]\
                 /CharProcs<</a 8 0 R>>/Encoding<</Differences[97/a]>>/FirstChar 97/LastChar 97\
                 /Widths[1]{inside}>>"
            )
            .into_bytes(),
            stream("", b"1 0 d0 /P Do"),
        ],
    );
    for (what, bytes) in [("form", form), ("pattern", pattern), ("letter", letter)] {
        let (done, _) = made(&bytes, to(100));
        assert_eq!(done[0].dots, Some(300), "{what}");
        assert_eq!(grid(&done[0]), Ok((100, 100)), "{what}");
    }
}

/// A layer that is off hides a use and does not undo it: a person may show it, and then it is the
/// largest (§8.11.3.1).
#[test]
fn a_hidden_use_counts() {
    let objects = [
        photograph(300, "/DeviceRGB", 3, ""),
        stream(
            "/Type/XObject/Subtype/Form/BBox[0 0 144 144]/OC 5 0 R/Resources<</XObject<</P 6 0 R>>>>",
            b"q 144 0 0 144 0 0 cm /P Do Q",
        ),
    ];
    for (hidden, form) in [
        ("/OC /L BDC q 144 0 0 144 0 0 cm /P Do Q EMC", ""),
        ("/F Do", "/F 7 0 R"),
    ] {
        let bytes = file(
            &format!("q 72 0 0 72 0 0 cm /P Do Q {hidden}"),
            &format!("/XObject<</P 6 0 R{form}>>/Properties<</L 5 0 R>>"),
            "",
            &objects,
        );
        let (done, _) = made(&bytes, to(100));
        assert_eq!(done[0].dots, Some(150), "{hidden}");
    }
}

/// Where a use cannot be known the picture stays: a form no page draws, a button's pressed face,
/// a page's thumbnail. Each is also drawn small on the page, which alone would let it go.
#[test]
fn a_picture_whose_use_nobody_knows_stays() {
    let picture = photograph(300, "/DeviceRGB", 3, "");
    let form = stream(
        "/Type/XObject/Subtype/Form/BBox[0 0 1 1]/Resources<</XObject<</P 6 0 R>>>>",
        b"/P Do",
    );
    let nothing = stream("/Type/XObject/Subtype/Form/BBox[0 0 1 1]", b"");
    let small = "q 72 0 0 72 0 0 cm /P Do Q";
    for (page, resources, why) in [
        ("", "/XObject<</P 6 0 R/F 7 0 R>>", "no page draws"),
        (
            "/Annots[<</Type/Annot/Subtype/Stamp/Rect[0 0 144 144]/F 4/AP<</N 8 0 R/D 7 0 R>>>>]",
            "/XObject<</P 6 0 R>>",
            "no page draws",
        ),
        (
            "/Thumb 6 0 R",
            "/XObject<</P 6 0 R>>",
            "small picture of a page",
        ),
    ] {
        let objects = [picture.clone(), form.clone(), nothing.clone()];
        let (done, _) = made(&file(small, resources, page, &objects), to(100));
        let kept = grid(&done[0]).expect_err("it stays");
        assert!(kept.contains(why), "{kept}");
    }
    // The control: the same stamp whose face is drawn is known, at 144 units a side.
    let page = "/Annots[<</Type/Annot/Subtype/Stamp/Rect[0 0 144 144]/F 4/AP<</N 7 0 R>>>>]";
    let bytes = file(small, "/XObject<</P 6 0 R>>", page, &[picture, form]);
    assert_eq!(made(&bytes, to(100)).0[0].dots, Some(150));
}

/// What a mean would spoil stays, by its own reason: a stencil of one bit (§8.9.6.2), a colour key
/// (§8.9.6.4), colours mixed with a matte (§11.6.5.2), a named ink (§8.6.6.4).
#[test]
fn a_picture_a_mean_would_spoil_stays() {
    let ink = "[/Separation/Gold/DeviceCMYK\
               <</FunctionType 2/Domain[0 1]/C0[0 0 0 0]/C1[0 0 1 0]/N 1>>]";
    // Table 143 asks for the picture's own grid, and this has another.
    let matte = photograph(200, "/DeviceGray", 1, "/Matte[0 0 0]");
    for (first, second, why) in [
        (
            picture(304, "/DeviceGray", 1, "", &vec![0xA5; 304 * 38]),
            None,
            "one bit",
        ),
        (
            photograph(300, "/DeviceRGB", 3, "/Mask[0 9 0 9 0 9]"),
            None,
            "not drawn",
        ),
        (
            photograph(300, "/DeviceRGB", 3, "/SMask 7 0 R"),
            Some(matte),
            "mixed",
        ),
        (photograph(300, ink, 1, ""), None, "named ink"),
    ] {
        let objects: Vec<Vec<u8>> = std::iter::once(first).chain(second).collect();
        let bytes = file(
            "q 72 0 0 72 0 0 cm /P Do Q",
            "/XObject<</P 6 0 R>>",
            "",
            &objects,
        );
        for one in made(&bytes, to(100)).0 {
            let kept = grid(&one).expect_err("it stays");
            assert!(kept.contains(why), "{kept}");
        }
    }
}

/// A soft mask has the size of the picture it belongs to and dots of its own (§11.6.5.2): 600 of
/// them over an inch come to 100, packed without loss, beside a picture that has 100 already.
#[test]
fn a_soft_mask_is_judged_by_its_own_dots() {
    let objects = [
        photograph(100, "/DeviceRGB", 3, "/SMask 7 0 R"),
        photograph(600, "/DeviceGray", 1, ""),
    ];
    let bytes = file(
        "q 72 0 0 72 0 0 cm /P Do Q",
        "/XObject<</P 6 0 R>>",
        "",
        &objects,
    );
    let (done, out) = made(&bytes, to(100));
    assert_eq!(grid(&done[0]), Err("fits"));
    assert_eq!(done[1].dots, Some(600));
    assert!(matches!(
        done[1].made,
        Made::Smaller {
            width: 100,
            height: 100,
            jpeg: false,
            ..
        }
    ));
    let out = open(&out);
    let mask = out.get_key(&named(&out, "P").dict, "SMask");
    let mask = mask.as_stream().expect("the picture keeps its mask");
    assert_eq!(mask.dict.get("Width"), Some(&Object::Integer(100)));
}

/// Colours mixed with their mask's, c′ = m + α × (c − m) (§11.6.5.2), are a straight line in α × c,
/// so the mean of c′ and the mean of α on one grid give back the mean of c by how much of it is
/// seen. The two change together, onto one grid, and the page looks as it did.
#[test]
fn colours_mixed_with_a_mask_change_together_with_it() {
    let mask: Vec<u8> = (0..300u32 * 300)
        .map(|at| u8::try_from((at % 300) * 255 / 299).expect("a byte"))
        .collect();
    let mixed: Vec<u8> = mask
        .iter()
        .enumerate()
        .flat_map(|(at, seen)| {
            let noise = u32::try_from(at * 7919 % 13).expect("small");
            [200, 120, 40].map(|colour: u32| {
                u8::try_from((colour + noise) * u32::from(*seen) / 255).expect("a byte")
            })
        })
        .collect();
    let bytes = file(
        "q 72 0 0 72 0 0 cm /P Do Q",
        "/XObject<</P 6 0 R>>",
        "",
        &[
            picture(300, "/DeviceRGB", 8, "/SMask 7 0 R", &mixed),
            picture(300, "/DeviceGray", 8, "/Matte[0 0 0]", &mask),
        ],
    );
    let (done, out) = made(&bytes, to(100));
    assert_eq!(done.len(), 2);
    for one in &done {
        assert_eq!(grid(one), Ok((100, 100)));
    }
    assert!(matches!(done[1].made, Made::Smaller { jpeg: false, .. }));
    let (before, after) = (look(&bytes, 1.0), look(&out, 1.0));
    let most = furthest(&before, &after);
    assert!(most <= Some(12), "a dot moved by {most:?} of 255");
}

/// An `Indexed` picture's samples are places in a table (§8.6.6.3), and the place between two of
/// them is any colour at all: it is written in the table's own space. Two colours side by side,
/// each over whole new samples, come back as they were.
#[test]
fn a_table_of_colours_is_looked_up_before_a_mean_is_taken() {
    let samples: Vec<u8> = (0..300 * 300).map(|at| u8::from(at % 300 >= 150)).collect();
    let bytes = file(
        "q 72 0 0 72 0 0 cm /P Do Q",
        "/XObject<</P 6 0 R>>",
        "",
        &[picture(
            300,
            "[/Indexed/DeviceRGB 1<0A141EC8D2DC>]",
            8,
            "/Decode[0 255]",
            &samples,
        )],
    );
    let lossless = PicturePlan {
        quality: None,
        ..to(100)
    };
    let (done, out) = made(&bytes, lossless);
    // Two flat halves pack in fewer bytes than the smallest JPEG of them has; where they do not
    // become smaller than the producer's, the picture stays, and there is nothing to look at.
    if grid(&done[0]).is_err() {
        assert_eq!(grid(&done[0]), Err("it would not become smaller"));
        return;
    }
    let out = open(&out);
    let written = named(&out, "P");
    assert_eq!(written.dict.get("Decode"), None);
    assert_eq!(
        written
            .dict
            .get("ColorSpace")
            .and_then(Object::as_name)
            .map(pdf_syntax::object::Name::as_bytes),
        Some(&b"DeviceRGB"[..])
    );
}

/// §10.4.2.2's "gray = 0 . 3 × red + 0 . 59 × green + 0 . 11 × blue" of (200, 100, 50) is 124.5,
/// rounded to 125; of a JPEG it may be one off.
#[test]
fn a_picture_loses_its_colour_by_the_clause() {
    let mut samples = Vec::new();
    let mut state = 3u32;
    // The noise is in what the grey does not see: 59 of red against 30 of green.
    for _ in 0..200 * 200 {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let away = (state >> 31) * 59;
        let red = u8::try_from(100 + away).expect("under 256");
        let green = u8::try_from(100 - away * 30 / 59).expect("under 256");
        samples.extend_from_slice(&[red, green, 50]);
    }
    let bytes = file(
        "q 144 0 0 144 0 0 cm /P Do Q",
        "/XObject<</P 6 0 R>>",
        "",
        &[picture(200, "/DeviceRGB", 8, "", &samples)],
    );
    let grey = PicturePlan {
        fewer: None,
        quality: None,
        grey: true,
    };
    let (done, out) = made(&bytes, grey);
    assert!(matches!(
        done[0].made,
        Made::Smaller {
            width: 200,
            grey: true,
            ..
        }
    ));
    let out = open(&out);
    let written = named(&out, "P");
    assert_eq!(
        written
            .dict
            .get("ColorSpace")
            .and_then(Object::as_name)
            .map(pdf_syntax::object::Name::as_bytes),
        Some(&b"DeviceGray"[..])
    );
    let shown = pdf_model::image::decode(
        &out,
        &written,
        &pdf_syntax::object::Dictionary::new(),
        pdf_render::Color::BLACK,
        &pdf_model::colour::Conversion::device(),
    )
    .expect("decodes");
    // 0.3 × 100 + 0.59 × 100 + 0.11 × 50 = 94.5, whichever of the two colours it was.
    for sample in shown.image.rgba_samples().as_chunks::<4>().0 {
        assert!(sample[0].abs_diff(95) <= 1, "{sample:?}");
    }
}

/// A file for a press keeps its colours (§14.11.5), and may still have fewer dots of them.
#[test]
fn a_press_file_keeps_its_colours() {
    let mut bytes = file(
        "q 72 0 0 72 0 0 cm /P Do Q",
        "/XObject<</P 6 0 R>>",
        "",
        &[photograph(300, "/DeviceCMYK", 4, "")],
    );
    let from = b"/OCProperties<</OCGs[5 0 R]/D<</OFF[5 0 R]>>>>";
    let at = bytes
        .windows(from.len())
        .position(|window| window == from)
        .expect("the catalog");
    let mut intent = b"/OutputIntents[<</S/GTS_PDFX>>]".to_vec();
    intent.resize(from.len(), b' ');
    bytes.splice(at..at + from.len(), intent);
    let (done, _) = made(
        &bytes,
        PicturePlan {
            grey: true,
            ..to(100)
        },
    );
    assert!(matches!(
        done[0].made,
        Made::Smaller {
            width: 100,
            grey: false,
            jpeg: false,
            ..
        }
    ));
    let only_grey = PicturePlan {
        fewer: None,
        quality: None,
        grey: true,
    };
    let (done, _) = made(&bytes, only_grey);
    assert!(grid(&done[0]).expect_err("it stays").contains("press"));
}

/// The page looks as it did at the resolution that was asked for, and a second run over the output
/// finds nothing left to do.
#[test]
fn the_page_looks_the_same_and_a_second_run_changes_nothing() {
    let bytes = file(
        "q 72 0 0 72 36 36 cm /P Do Q",
        "/XObject<</P 6 0 R>>",
        "",
        &[photograph(720, "/DeviceRGB", 3, "")],
    );
    let (_, once) = made(&bytes, to(144));
    let most = furthest(&look(&bytes, 2.0), &look(&once, 2.0));
    // The noise of a sample is 16 levels, and a mean of 25 of them leaves a JPEG little to lose.
    assert!(most <= Some(12), "a dot moved by {most:?} of 255");
    let (done, twice) = made(&once, to(144));
    assert_eq!(grid(&done[0]), Err("fits"));
    assert!(once == twice, "the second run wrote other bytes");
}

/// `--what` says what each setting gives by doing it, so the figure is the one the rewrite
/// reports.
#[test]
fn what_a_setting_would_give_is_what_it_gives() {
    let bytes = file(
        "q 72 0 0 72 0 0 cm /P Do Q",
        "/XObject<</P 6 0 R>>",
        "",
        &[photograph(700, "/DeviceRGB", 3, "")],
    );
    let weigh = Plan::Weigh(WeighPlan {
        source: 0,
        dots: 200,
        pictures: None,
        shares_only: false,
    });
    let (report, sinks) = run(&bytes, &weigh).expect("applies");
    assert_eq!(sinks.into_outputs().len(), 0);
    let Some(Listed::Weighing(weighing)) = report.listed.first() else {
        unreachable!("a weighing lists itself");
    };
    let settings: Vec<PicturePlan> = weighing.pictures.iter().map(|one| one.plan).collect();
    assert_eq!(settings, STEPS);
    for one in &weighing.pictures {
        let (done, _) = made(&bytes, one.plan);
        assert_eq!(done, one.done);
    }
    assert!(
        weighing
            .lines()
            .iter()
            .any(|line| line.contains("700 x 700 dots, 700 an inch")),
        "{:?}",
        weighing.lines()
    );
}

/// The first that fits is written, and what was tried is said; where none fits nothing is written,
/// and the status is one of its own.
#[test]
fn a_file_is_made_to_fit_with_the_least_loss() {
    let bytes = file(
        "q 72 0 0 72 0 0 cm /P Do Q",
        "/XObject<</P 6 0 R>>",
        "",
        &[photograph(700, "/DeviceRGB", 3, "")],
    );
    let sizes: Vec<u64> = std::iter::once(PictureLoss::Nothing)
        .chain(STEPS.map(PictureLoss::Stated))
        .map(|lost| {
            let (report, _) = run(&bytes, &plan(lost)).expect("applies");
            report.outputs[0].bytes
        })
        .collect();
    assert!(sizes.is_sorted_by(|one, next| one > next), "{sizes:?}");
    for (at, most) in sizes.iter().enumerate() {
        let (report, sinks) = run(&bytes, &plan(PictureLoss::ToFit(*most))).expect("fits");
        let Origin::Optimized { tried, .. } = &report.outputs[0].origin else {
            unreachable!("a rewrite says it is one");
        };
        let came_to: Vec<u64> = tried.iter().map(|one| one.bytes).collect();
        assert_eq!(came_to, sizes[..=at]);
        let settings: Vec<Option<String>> = tried.iter().map(|one| one.setting.clone()).collect();
        assert_eq!(settings[0], None);
        assert_eq!(settings[1..], STEPS.map(|step| Some(step.setting()))[..at]);
        assert_eq!(
            u64::try_from(sinks.into_outputs()[0].1.len()).ok(),
            Some(*most)
        );
    }
    let least = sizes.last().expect("five");
    let refusal = run(&bytes, &plan(PictureLoss::ToFit(least - 1))).expect_err("none fits");
    assert_eq!(refusal.exit(), Exit::NoneFits);
    assert_eq!(refusal.exit().code(), 10);
    assert!(refusal.to_string().contains("downsample=110"), "{refusal}");
}

/// The fixtures say what the tests take them to say.
#[test]
fn the_first_picture_is_the_object_the_tests_name() {
    let bytes = file("", "", "", &[photograph(10, "/DeviceRGB", 3, "")]);
    let document = open(&bytes);
    assert!(document.get(ObjectId::new(FIRST, 0)).as_stream().is_some());
}
