//! Transparency group `XObject`s: ISO 32000-2 §11.4 and §11.6.6.
//!
//! # Why this file exists
//!
//! A group is the one construction in clause 11 whose effect cannot be seen in a single
//! command. `ca` on an ordinary form reaches every object the form paints; `ca` on a
//! *group* reaches the group's composited result, once — so two overlapping opaque
//! rectangles under `/ca 0.5` are a single translucent shape rather than two, and the
//! difference is a band of doubled colour where they overlap. That band is what these
//! tests look for, at the pixel, because a display list holding the right commands under
//! the wrong nesting is indistinguishable from a correct one until something composites.
//!
//! The other half is §8.10.1's step c), which clips a form to its own `/BBox`, and which
//! this tree did for an annotation's appearance and not for a form invoked by `Do`. §11.6.6
//! needs it — a group's shape is what it painted, clipped by the group's bounding box — and
//! it is a requirement of every form either way.
//!
//! §11.4.6's knockout is drawn rather than reported — with the element's shape stated apart
//! from its alpha where the two differ (ADR 0234) — and the tests below measure it against
//! the clause's own two-stage arithmetic at the pixel. Later tests also exercise non-isolated
//! blending and groups with their own blending colour spaces. Assertions about unsupported
//! combinations are scoped to their fixtures; they do not mean those entire feature families
//! are unimplemented. The diagnostic conditions matter because a report that names a page
//! where the output cannot differ costs that page its place in the oracle's comparison
//! (see `doc/HANDOVER.md`, trap 11).

#![expect(
    clippy::expect_used,
    clippy::panic,
    clippy::arithmetic_side_effects,
    reason = "test code: a malformed fixture should fail loudly, and this page is 100 units \
              square where no arithmetic can overflow. The one `panic!` is `clause_blend_cmyk` \
              refusing a mode Table 135 does not name, which is a caller's typo and has to be \
              louder than a wrong colour"
)]
#![expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    reason = "test code: the ICC fixture's constants are written as the fixed-point values it \
              encodes, and the grid indices below seventeen are exact in f32"
)]

use std::fmt::Write as _;

use pdf_render::{Command, Paint, Rasterizer, TargetSpec};
use pdf_syntax::Document;

/// A one-page fixture drawing a form `XObject` named `/Fm`.
///
/// `group` is the form's `/Group` entry, written whole so a test can leave it out; `bbox`
/// is the form's `/BBox`; `form` is the form's content stream and `page` the page's.
fn fixture(group: &str, bbox: &str, form: &str, page: &str) -> Vec<u8> {
    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] \
         /Resources << /ExtGState << /GS << /ca 0.5 /CA 0.5 >> /GB << /BM /Multiply >> \
         /GN << /BM /Screen >> \
         /GM << /SMask << /S /Luminosity /G 6 0 R >> >> \
         /GA << /AIS true /SMask << /S /Luminosity /G 6 0 R >> >> \
         /GT << /AIS true >> \
         /GBF << /BM /Multiply /AIS false >> /GD << /BM /Darken >> >> \
         /Shading << /Sh 8 0 R >> \
         /XObject << /Fm 5 0 R /In 7 0 R >> >> /Contents 4 0 R >>\nendobj\n\
         4 0 obj\n<< /Length {} >>\nstream\n{page}\nendstream\nendobj\n\
         5 0 obj\n<< /Type /XObject /Subtype /Form /BBox {bbox} {group} /Length {} >>\n\
         stream\n{form}\nendstream\nendobj\n\
         6 0 obj\n<< /Type /XObject /Subtype /Form /BBox [0 0 100 100] \
         /Group << /S /Transparency /CS /DeviceGray >> /Length {} >>\n\
         stream\n{MASK}\nendstream\nendobj\n\
         7 0 obj\n<< /Type /XObject /Subtype /Form /BBox [0 0 100 100] \
         /Group << /S /Transparency /I true >> /Length {} >>\n\
         stream\n{INNER}\nendstream\nendobj\n\
         8 0 obj\n<< /ShadingType 2 /ColorSpace /DeviceRGB /Coords [0 0 100 0] \
         /Extend [true true] /Function << /FunctionType 2 /Domain [0 1] \
         /C0 [0 0 1] /C1 [0 0 1] /N 1 >> >>\nendobj\n",
        page.len() + 1,
        form.len() + 1,
        MASK.len() + 1,
        INNER.len() + 1
    );

    assemble(&body)
}

/// Wraps a body of numbered objects in §7.5's header, cross-reference table and trailer.
fn assemble(body: &str) -> Vec<u8> {
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for object in body.split_inclusive("endobj\n") {
        offsets.push(out.len());
        out.push_str(object);
    }
    let xref_at = out.len();
    let size = offsets.len() + 1;
    let _ = writeln!(out, "xref\n0 {size}");
    out.push_str("0000000000 65535 f \n");
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    out.into_bytes()
}

/// The press every fixture below states: a four-ink multiplicative absorption model.
///
/// Not a real press and not meant to be one — what it has to be is *different* from
/// `pdf_model::colour`'s assumed process inks and *derivable*, so that a test's expected value
/// comes from this function rather than from what the tree happens to draw. Each ink absorbs a
/// different share of each connection-space axis, so a page drawn with the components
/// transposed is a different picture.
///
/// Variant 0 is the press every test here states, to the bit — `0.80 * 1.0` is `0.80`. Every
/// other variant weakens the black ink by a four-thousandth, so that three thousand of them are
/// still distinct to the sixteen bits of the profile's table, and is a *different* press: a
/// different profile, a different identity and a different picture on the same content, which
/// is what makes a test that opens many of them a test about many presses rather than about
/// copies of one.
fn press_xyz_of(variant: usize, inks: [f32; 4]) -> [f32; 3] {
    // D50, which is the connection space's white point.
    let mut xyz = [0.964_2f32, 1.0, 0.824_9];
    let weaker = 1.0 - variant as f32 / 4000.0;
    let absorb = [
        [0.60f32, 0.10, 0.10, 0.80 * weaker],
        [0.10, 0.60, 0.20, 0.80 * weaker],
        [0.10, 0.20, 0.70, 0.80 * weaker],
    ];
    for (axis, row) in absorb.iter().enumerate() {
        for (ink, factor) in inks.iter().zip(row) {
            xyz[axis] *= 1.0 - factor * ink;
        }
    }
    xyz
}

/// A v2 ICC profile whose `A2B1` table is [`press_xyz_of`] at the sixteen corners of the cube.
///
/// Positional, like `pdf_model::icc`'s own fixture: a 128-byte header, a tag count, one 12-byte
/// tag entry, then the `mft2` tag — sizes, matrix, input curves, CLUT, output curves. Two grid
/// points per axis, so the table *is* the sixteen corners and the profile's own interpolation
/// fills in between them.
fn icc_cmyk_profile() -> Vec<u8> {
    icc_cmyk_profile_of(0)
}

/// [`icc_cmyk_profile`] over [`press_xyz_of`]'s variant, so that a test can name several.
fn icc_cmyk_profile_of(variant: usize) -> Vec<u8> {
    cmyk_profile(&[(b"A2B1", &|inks| press_xyz_of(variant, inks))])
}

/// One entry of [`cmyk_profile`]'s table list: an `A2B` tag name and the XYZ at each corner.
type A2bTable<'a> = (&'a [u8; 4], &'a dyn Fn([f32; 4]) -> [f32; 3]);

/// A v2 CMYK profile carrying one `mft2` tag per name, each over its own corners.
///
/// The tag names and their tables are the parameter because ISO 15076-1:2010 gives `A2B0`,
/// `A2B1` and `A2B2` the device-to-connection transform of one rendering intent each (its tag
/// listing, clause 9.2), and §8.6.5.8 says PDF's intent names "have been chosen to correspond to
/// those defined by the International Color Consortium (ICC)". A fixture that answers the same
/// colour under every intent could not tell a selected transform from an unselected one.
fn cmyk_profile(tables: &[A2bTable<'_>]) -> Vec<u8> {
    let mut header = vec![0u8; 128];
    header[8] = 2; // major version
    header[12..16].copy_from_slice(b"prtr");
    header[16..20].copy_from_slice(b"CMYK");
    header[20..24].copy_from_slice(b"XYZ ");
    header[36..40].copy_from_slice(b"acsp");

    let mut out = header;
    out.extend_from_slice(&u32::try_from(tables.len()).expect("small").to_be_bytes());
    // 128 for the header, 4 for the count, 12 for each tag's entry in the table.
    let mut offset = 132 + 12 * tables.len();
    let mut data = Vec::new();
    for (name, xyz) in tables {
        let tag = cmyk_a2b_tag(*xyz);
        out.extend_from_slice(*name);
        out.extend_from_slice(&u32::try_from(offset).expect("small").to_be_bytes());
        out.extend_from_slice(&u32::try_from(tag.len()).expect("small").to_be_bytes());
        offset += tag.len();
        data.extend_from_slice(&tag);
    }
    out.extend_from_slice(&data);
    out
}

/// One `mft2` device-to-connection tag: sizes, matrix, input curves, CLUT, output curves.
///
/// Two grid points per axis, so the table *is* the sixteen corners and the profile's own
/// interpolation fills in between them.
fn cmyk_a2b_tag(xyz_at: &dyn Fn([f32; 4]) -> [f32; 3]) -> Vec<u8> {
    let mut tag = Vec::new();
    tag.extend_from_slice(b"mft2");
    tag.extend_from_slice(&[0; 4]);
    tag.push(4); // four input channels
    tag.push(3); // three output channels
    tag.push(2); // two grid points per axis
    tag.push(0);
    for value in [1.0f32, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0] {
        tag.extend_from_slice(&((value * 65536.0) as i32).to_be_bytes());
    }
    tag.extend_from_slice(&2u16.to_be_bytes()); // input table entries
    tag.extend_from_slice(&2u16.to_be_bytes()); // output table entries
    for _ in 0..4 {
        for value in [0u16, 0xFFFF] {
            tag.extend_from_slice(&value.to_be_bytes());
        }
    }
    // The CLUT, with the *last* input varying fastest, which is ICC's own order.
    for corner in 0..16usize {
        let at = |axis: usize| f32::from(u8::try_from((corner >> (3 - axis)) & 1).expect("a bit"));
        for value in xyz_at([at(0), at(1), at(2), at(3)]) {
            // `u1Fixed15`: 0x8000 is 1.0, which is the encoding XYZ uses in a lookup table.
            let encoded = (value * 32768.0).clamp(0.0, 65535.0) as u16;
            tag.extend_from_slice(&encoded.to_be_bytes());
        }
    }
    for _ in 0..3 {
        for value in [0u16, 0xFFFF] {
            tag.extend_from_slice(&value.to_be_bytes());
        }
    }
    tag
}

/// A press whose inks absorb half as much as [`press_xyz_of`]'s, for a second `A2B` table.
///
/// A lighter press, so that the same four components come back a plainly different colour —
/// which is what makes [`two_intent_cmyk_profile`] able to say which transform was selected.
fn pale_press_xyz(inks: [f32; 4]) -> [f32; 3] {
    let mut xyz = [0.964_2f32, 1.0, 0.824_9];
    let absorb = [
        [0.30f32, 0.05, 0.05, 0.40],
        [0.05, 0.30, 0.10, 0.40],
        [0.05, 0.10, 0.35, 0.40],
    ];
    for (axis, row) in absorb.iter().enumerate() {
        for (ink, factor) in inks.iter().zip(row) {
            xyz[axis] *= 1.0 - factor * ink;
        }
    }
    xyz
}

/// A CMYK profile whose perceptual and colorimetric transforms are two different presses.
///
/// `A2B0` is [`pale_press_xyz`] and `A2B1` is [`press_xyz_of`]'s variant 0, so a group
/// composited in this space answers one colour under `/Perceptual` and another under the
/// intent Table 51 makes the initial value.
fn two_intent_cmyk_profile() -> Vec<u8> {
    cmyk_profile(&[
        (b"A2B0", &pale_press_xyz),
        (b"A2B1", &|inks| press_xyz_of(0, inks)),
    ])
}

/// A page drawing one isolated group whose `/CS` is [`two_intent_cmyk_profile`].
///
/// `before` is whatever the page states before the `Do` — which is where §11.7.5.3's second
/// bullet puts the parameters that select the conversion *out* of the group's space.
fn two_intent_group_fixture(before: &str) -> Vec<u8> {
    let mut hex = String::new();
    for byte in two_intent_cmyk_profile() {
        let _ = write!(hex, "{byte:02X}");
    }
    hex.push('>');
    let page = format!("{before} /Fm Do");
    let form = "0 0 0 0 k 10 10 80 80 re f /GS gs 1 1 1 1 k 20 20 60 60 re f";
    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] \
         /Resources << /ExtGState << /GS << /ca 0.5 /CA 0.5 >> >> \
         /XObject << /Fm 5 0 R >> >> /Contents 4 0 R >>\nendobj\n\
         4 0 obj\n<< /Length {} >>\nstream\n{page}\nendstream\nendobj\n\
         5 0 obj\n<< /Type /XObject /Subtype /Form /BBox [0 0 100 100] \
         /Group << /S /Transparency /I true /CS [/ICCBased 6 0 R] >> /Length {} >>\n\
         stream\n{form}\nendstream\nendobj\n\
         6 0 obj\n<< /N 4 /Filter /ASCIIHexDecode /Length {} >>\nstream\n{hex}\nendstream\n\
         endobj\n",
        page.len() + 1,
        form.len() + 1,
        hex.len() + 1
    );
    assemble(&body)
}

/// [`icc_cmyk_profile`] as the `ASCIIHexDecode` text a fixture can hold.
fn profile_stream() -> String {
    profile_stream_of(0)
}

/// [`icc_cmyk_profile_of`] as the `ASCIIHexDecode` text a fixture can hold.
fn profile_stream_of(variant: usize) -> String {
    let mut hex = String::new();
    for byte in icc_cmyk_profile_of(variant) {
        let _ = write!(hex, "{byte:02X}");
    }
    hex.push('>');
    hex
}

/// A one-page fixture whose page composites in the press [`icc_cmyk_profile`] describes.
///
/// `group` is the page's `/Group`, `resources` any extra page resource entries and `intents`
/// the catalog's `/OutputIntents` — the three routes Annex P puts in order, each written whole
/// so that one test can state one of them.
fn press_fixture(group: &str, resources: &str, intents: &str, content: &str) -> Vec<u8> {
    let hex = profile_stream();
    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R {intents} >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] {group} \
         /Resources << /ExtGState << /GS << /ca 0.5 /CA 0.5 >> >> {resources} >> \
         /Contents 4 0 R >>\nendobj\n\
         4 0 obj\n<< /Length {} >>\nstream\n{content}\nendstream\nendobj\n\
         5 0 obj\n<< /N 4 /Filter /ASCIIHexDecode /Length {} >>\nstream\n{hex}\nendstream\n\
         endobj\n",
        content.len() + 1,
        hex.len() + 1
    );
    assemble(&body)
}

/// A `/DeviceCMYK` page group on a page whose resources say what its `DeviceCMYK` *is*.
///
/// §8.6.5.6's `/DefaultCMYK`, naming a four-component `DeviceN` over an identity tint
/// transform. Four components and not [`ColourSpace::Cmyk`], which is the condition.
fn named_press_fixture(content: &str) -> Vec<u8> {
    let transform = "{ }";
    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] \
         /Group << /S /Transparency /CS /DeviceCMYK >> \
         /Resources << /ExtGState << /GS << /ca 0.5 /CA 0.5 >> >> \
         /ColorSpace << /DefaultCMYK [/DeviceN [/C /M /Y /K] /DeviceCMYK 5 0 R] >> >> \
         /Contents 4 0 R >>\nendobj\n\
         4 0 obj\n<< /Length {} >>\nstream\n{content}\nendstream\nendobj\n\
         5 0 obj\n<< /FunctionType 4 /Domain [0 1 0 1 0 1 0 1] /Range [0 1 0 1 0 1 0 1] \
         /Length {} >>\nstream\n{transform}\nendstream\nendobj\n",
        content.len() + 1,
        transform.len() + 1
    );
    assemble(&body)
}

/// Interprets a fixture, returning its display list and what it could not draw.
fn interpret(bytes: Vec<u8>) -> pdf_model::Interpretation {
    let document = Document::open(bytes).expect("the fixture is a valid PDF");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    pdf_model::interpret(&document, &page)
}

/// The RGBA pixel at `(x, y)` of the fixture rendered at one pixel per unit.
///
/// The page is 100 units square and the raster is 100 pixels square, with PDF's y-up
/// origin flipped by the target transform, so a caller states device coordinates.
fn pixel(interpretation: &pdf_model::Interpretation, x: u32, y: u32) -> [u8; 4] {
    let list = &interpretation.display_list;
    let target = TargetSpec::for_page(list, 1.0, 1 << 20).expect("a 100x100 target");
    let raster = render_cpu::CpuRasterizer::new()
        .rasterize(list, target)
        .expect("the fixture rasterises");
    let at = ((y * raster.width + x) * 4) as usize;
    let bytes = &raster.data[at..at + 4];
    [bytes[0], bytes[1], bytes[2], bytes[3]]
}

/// The luminosity group object 6 holds, for the `/GM` graphics state's soft mask.
///
/// A grey wedge rather than a constant, so that a mask applied where none was intended
/// changes the picture: §11.6.5.1 makes the mask value the group's luminosity.
const MASK: &str = "0.5 g 0 0 100 100 re f";

/// The isolated transparency group object 7 holds, drawn by the `/In` name.
///
/// One opaque blue square, so that a group used as an *element* of a knockout group has a
/// shape — the union of its elements' — that is plainly not the alpha it is painted at.
const INNER: &str = "0 0 1 rg 30 30 50 50 re f";

/// Two overlapping opaque red squares, drawn inside the form.
///
/// Opaque and the same colour, so that any difference between the models is *only* about
/// how the two are combined: under the group model the pair is one shape painted at half
/// alpha, and under the per-object one the overlap is painted twice.
const TWO_SQUARES: &str = "1 0 0 rg 10 10 50 50 re f 30 30 50 50 re f";

/// §11.4.1: a group is composited to one colour and opacity, then painted once.
///
/// > A transparency group is a sequence of consecutive objects in a transparency stack that
/// > shall be collected together and composited to produce a single colour, shape, and
/// > opacity at each point.
///
/// The measurement is the overlap. Two opaque red squares under `/ca 0.5` cover white: as
/// one object the whole union is `0.5` red over white, and as two objects the band they
/// share is painted twice — `0.75` — which is a visibly darker rectangle in the middle of
/// the shape. Nothing short of a pixel can tell the two apart, which is why this test
/// rasterises rather than reading the display list.
#[test]
fn a_group_is_composited_once_rather_than_object_by_object() {
    let grouped = interpret(fixture(
        "/Group << /S /Transparency /I true >>",
        "[0 0 100 100]",
        TWO_SQUARES,
        "/GS gs /Fm Do",
    ));
    assert!(grouped.is_complete(), "{:?}", grouped.unsupported);

    // Device y = 55 is page y = 45, inside the lower square only; y = 35 is page y = 65,
    // inside the upper square only; y = 45 is page y = 55, inside both.
    let alone = pixel(&grouped, 20, 55);
    let overlap = pixel(&grouped, 40, 45);
    assert_eq!(
        alone, overlap,
        "the overlap of two objects of one group is painted once, not twice"
    );
    assert_eq!(
        alone,
        [255, 127, 127, 255],
        "half of an opaque red over white is a light red"
    );

    // The same content with no `/Group` is an ordinary form, and there the constant does
    // reach each object: this is the behaviour the group changes, stated as a control so
    // that a fixture drawing nothing at all cannot pass the assertion above.
    let plain = interpret(fixture("", "[0 0 100 100]", TWO_SQUARES, "/GS gs /Fm Do"));
    assert_ne!(
        pixel(&plain, 20, 55),
        pixel(&plain, 40, 45),
        "without a group each object carries the constant separately"
    );
}

/// §11.6.6: the transparency parameters are reset for the group's own content.
///
/// > Before execution of the transparency group XObject's content stream, the current blend
/// > mode in the graphics state shall be initialised to Normal , the current stroking and
/// > nonstroking alpha constants to 1.0, and the current soft mask to None .
///
/// Its NOTE 1 says why: those parameters belong to the group as a whole, and leaving them in
/// force would apply them twice. So the elements inside come out opaque and Normal however
/// the caller had set them, and the `Command::Group` carries the caller's values instead.
#[test]
fn a_group_resets_the_alpha_constants_and_the_blend_mode_for_its_elements() {
    let interpretation = interpret(fixture(
        "/Group << /S /Transparency /I true >>",
        "[0 0 100 100]",
        TWO_SQUARES,
        "/GS gs /GB gs /Fm Do",
    ));

    let [
        Command::Group {
            commands,
            alpha,
            blend,
            ..
        },
    ] = interpretation.display_list.commands()
    else {
        panic!(
            "expected one group command, got {:?}",
            interpretation.display_list.commands()
        );
    };

    assert!(
        (alpha - 0.5).abs() < 1e-6,
        "the group carries `ca` from `Do`"
    );
    assert_eq!(
        *blend,
        pdf_render::BlendMode::Multiply,
        "and the blend mode from `Do`"
    );
    assert_eq!(commands.len(), 2, "both squares are elements of the group");
    for command in commands {
        let Command::Fill { paint, blend, .. } = command else {
            panic!("expected fills inside the group, got {command:?}");
        };
        assert_eq!(
            *blend,
            pdf_render::BlendMode::Normal,
            "an element's blend mode is reset"
        );
        let Paint::Solid(colour) = paint else {
            panic!("expected a solid paint");
        };
        assert!(
            (colour.a - 1.0).abs() < 1e-6,
            "an element's alpha constant is reset to 1.0, was {}",
            colour.a
        );
    }
}

/// §11.6.6: only a `/Group` whose subtype is `/Transparency` groups anything.
///
/// > An ordinary form XObject -one having no Group entry -or having a Group entry with a
/// > subtype other than Transparency -shall not be subject to any grouping behaviour for
/// > transparency purposes.
///
/// The second half is the one an implementation drops, because `/S` is the only entry that
/// distinguishes the two and no corpus document writes another subtype — **measured** (ADR
/// 0490), zero over the curated 1251 and zero over
/// the `SafeDocs` crawl's 65 944 (`examples/absence_audit --crawl`), with a hand-built
/// `/Group << /S /Softness >>` put through the same block first so that the zero was a
/// measurement. A negative on a population sixty-eight times the size is why this test is the
/// only witness the requirement has.
#[test]
fn a_form_becomes_a_group_only_for_the_transparency_subtype() {
    let groups = |group: &str| {
        interpret(fixture(group, "[0 0 100 100]", TWO_SQUARES, "/Fm Do"))
            .display_list
            .commands()
            .iter()
            .filter(|command| matches!(command, Command::Group { .. }))
            .count()
    };

    assert_eq!(groups("/Group << /S /Transparency /I true >>"), 1);
    assert_eq!(groups("/Group << /S /Fictional >>"), 0);
    assert_eq!(groups("/Group << /I true >>"), 0, "no subtype, no group");
    assert_eq!(groups(""), 0, "an ordinary form is not a group");
    // §11.4.4's NOTE 5: a *non-isolated* group composited with Normal, alpha 1.0 and no
    // mask is "the same as … compositing them separately (without grouping)", so there is
    // no group in the list — which is a different reason for zero from the three above and
    // is why the positive case now states `/I true`.
    assert_eq!(
        groups("/Group << /S /Transparency >>"),
        0,
        "a non-isolated group with a trivial composite is flattened"
    );
}

/// §8.10.1 lists what `Do` performs on a form `XObject`, and step c) is:
///
/// > Clips according to the form dictionary's BBox entry
///
/// §8.10.2's Table 93 says the same of the entry itself:
///
/// > These boundaries shall be used to clip the form XObject and to determine its size for
/// > caching.
///
/// This tree honoured it for an annotation's appearance only, where §12.5.5's placement
/// algorithm made it unavoidable. A form invoked by `Do` drew outside its own box, which is
/// a page marked where the producer said nothing would be.
#[test]
fn a_forms_bounding_box_clips_what_it_draws() {
    let clipped = interpret(fixture(
        "",
        "[0 0 50 50]",
        "1 0 0 rg 0 0 100 100 re f",
        "/Fm Do",
    ));
    assert!(clipped.is_complete(), "{:?}", clipped.unsupported);

    // Device (10, 90) is page (10, 10) — inside the box — and (60, 40) is page (60, 60),
    // outside it but inside the rectangle the form fills.
    assert_eq!(
        pixel(&clipped, 10, 90),
        [255, 0, 0, 255],
        "inside the box the form paints"
    );
    assert_eq!(
        pixel(&clipped, 60, 40),
        [255, 255, 255, 255],
        "outside the box it does not"
    );
}

/// §11.4.6's knockout is *drawn*: only the topmost element contributes.
///
/// > In a knockout group, each individual element shall be composited with the group's
/// > initial backdrop rather than with the stack of preceding elements in the group. …
/// > At any given point, only the topmost object enclosing the point shall contribute to
/// > the result colour and opacity of the group as a whole.
///
/// The measurement is the overlap of a half-transparent blue over an opaque red, drawn onto
/// a white page. Under knockout the red is not there for the blue to composite with, so the
/// overlap is half blue over *white*; under the ordinary model it is half blue over red.
/// The two are as far apart as a red channel can be, and nothing but a pixel distinguishes
/// them — the display list holds the same four commands either way.
#[test]
fn a_knockout_group_paints_only_its_topmost_element() {
    let form = "1 0 0 rg 10 10 50 50 re f /GS gs 0 0 1 rg 30 30 50 50 re f";
    let knocked = interpret(fixture(
        "/Group << /S /Transparency /I true /K true >>",
        "[0 0 100 100]",
        form,
        "/Fm Do",
    ));
    assert!(knocked.is_complete(), "{:?}", knocked.unsupported);
    let ordinary = interpret(fixture(
        "/Group << /S /Transparency /I true >>",
        "[0 0 100 100]",
        form,
        "/Fm Do",
    ));

    // Device (40, 50) is page (40, 50): inside both squares.
    assert_eq!(
        pixel(&knocked, 40, 50),
        [127, 127, 255, 255],
        "half blue over the page, because the red under it was knocked out"
    );
    // §11.3.6's weighted average of two opaque byte colours at α = 0.5 is 127.5 in *both*
    // moving channels — `0.5 · 0 + 0.5 · 255` for the red and `0.5 · 255 + 0.5 · 0` for the
    // blue — so they round alike. `[127, 0, 128]` would be `tiny-skia`'s low-precision
    // pipeline rather than the clause (ADR 0418): identical arithmetic in two channels cannot
    // land a level apart.
    assert_eq!(
        pixel(&ordinary, 40, 50),
        [128, 0, 128, 255],
        "and half blue over the red, when it is not"
    );
    // Where only the lower element is, both models paint it.
    assert_eq!(pixel(&knocked, 15, 85), [255, 0, 0, 255]);
    assert_eq!(pixel(&ordinary, 15, 85), [255, 0, 0, 255]);
}

/// §11.4.6's knockout is drawn in the group's own four-component space.
///
/// > In a knockout group, each individual element shall be composited with the group's
/// > initial backdrop rather than with the stack of preceding elements in the group. …
/// > At any given point, only the topmost object enclosing the point shall contribute to
/// > the result colour and opacity of the group as a whole.
///
/// §11.6.6 and §11.7.2 ask for the elements to composite in the group's own `/CS`, and this
/// tree draws a four-component group as a *pair* of element lists — the chromatic half and the
/// black half, `pdf_render::GroupBlending::FourComponents` — resolved against one another per
/// pixel. §11.4.6's construction rewrites the element list, and a knockout group was refused
/// the pair outright rather than having the rewrite applied to both halves (ADR 1103).
///
/// The backdrop needs no conversion of its own, which is what makes the two constructions
/// independent: this group is isolated, and §11.4.6 says what such a group composites against —
/// "[a]n isolated knockout group composites the element with a transparent backdrop."
///
/// The measurement is the clause's own sentence rather than a number. At the overlap the
/// knockout group must show what the topmost element alone shows, so the assertion is an
/// equality with a second fixture holding that element by itself, in the same space, at the
/// same alpha; the third fixture is the ordinary group, which is where the red channel of the
/// cyan below shows through. No corpus document states the combination — a `/K true` group
/// naming a four-component `/CS` — so the fixture is hand-built (trap 8).
#[test]
fn a_knockout_group_in_a_press_paints_only_its_topmost_element() {
    let press = "/Group << /S /Transparency /I true /K true /CS /DeviceCMYK >>";
    let ordinary = "/Group << /S /Transparency /I true /CS /DeviceCMYK >>";
    // A black square, then a half-opaque cyan one over it. The `k` operators put the colours
    // in the group's own space, and `/GS` is what makes something composite inside the group —
    // §11.3.4's per-component question cannot change a pixel where nothing does. The two
    // colours differ in the black component as well as in the chromatic ones, so a rewrite
    // that reached one half of the pair and not the other would show here.
    let top = "/GS gs 1 0 0 0 k 30 30 50 50 re f";
    let both = format!("0 0 0 1 k 10 10 50 50 re f {top}");

    let knocked = interpret(fixture(press, "[0 0 100 100]", &both, "/Fm Do"));
    assert!(knocked.is_complete(), "{:?}", knocked.unsupported);
    let [
        Command::Group {
            knockout: is_knockout,
            blending: Some(blending),
            ..
        },
    ] = knocked.display_list.commands()
    else {
        panic!(
            "expected one group, got {:?}",
            knocked.display_list.commands()
        );
    };
    assert!(*is_knockout, "the fixture states /K true");
    assert!(
        matches!(
            blending.as_ref(),
            pdf_render::GroupBlending::FourComponents { .. }
        ),
        "the group composites in the four components its /CS names"
    );

    let topmost = interpret(fixture(ordinary, "[0 0 100 100]", top, "/Fm Do"));
    let stacked = interpret(fixture(ordinary, "[0 0 100 100]", &both, "/Fm Do"));
    // Device (40, 50) is page (40, 50): inside both squares.
    assert_eq!(
        pixel(&knocked, 40, 50),
        pixel(&topmost, 40, 50),
        "at the overlap only the topmost element contributes"
    );
    assert_ne!(
        pixel(&knocked, 40, 50),
        pixel(&stacked, 40, 50),
        "which is not what the same two elements composite to"
    );
    // Where only the lower element is, every model paints it.
    assert_eq!(pixel(&knocked, 15, 85), pixel(&stacked, 15, 85));

    // And the rewrite reaches both halves. §11.6.4.4 separates shape from opacity for an
    // element painted through a soft mask of its own, so its shape is no longer the coverage a
    // rasteriser draws it with and §11.4.6's weighting factor has to be stated beside it —
    // `Command::Shaped`. The two halves of a press pair are resolved against one another per
    // pixel, so a rewrite that reached one and not the other would leave the backend converting
    // a colour against a shape that never drew it; the assertion is that the same construction
    // is in both lists.
    let masked = "0 0 0 1 k 10 10 50 50 re f /GS gs /GM gs 1 0 0 0 k 30 30 50 50 re f";
    let shaped = interpret(fixture(press, "[0 0 100 100]", masked, "/Fm Do"));
    assert!(shaped.is_complete(), "{:?}", shaped.unsupported);
    let [
        Command::Group {
            commands,
            blending: Some(blending),
            ..
        },
    ] = shaped.display_list.commands()
    else {
        panic!(
            "expected one group, got {:?}",
            shaped.display_list.commands()
        );
    };
    let pdf_render::GroupBlending::FourComponents { black, .. } = blending.as_ref() else {
        panic!("expected the four-component pair, got {blending:?}");
    };
    let stated = |elements: &[Command]| {
        elements
            .iter()
            .map(|element| matches!(element, Command::Shaped { .. }))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        stated(commands),
        vec![false, true],
        "the masked element states its shape and the bare one does not"
    );
    assert_eq!(
        stated(black),
        stated(commands),
        "and the black half of the pair is the same construction"
    );
}

/// A `B` whose fill and stroke differ only in black keeps a press's pair, and knocks out.
///
/// §11.7.4.4 makes the two portions of one operator a knockout group, and §11.4.6 says what
/// that group shows:
///
/// > At any given point, only the topmost object enclosing the point shall contribute to the
/// > result colour and opacity of the group as a whole.
///
/// A group naming `/DeviceCMYK` is drawn as a pair of runs, one per plane (§11.4.7, ADR 0272).
/// Under `/BM /Darken`, which is not affine in its source, the construction that moves the mode
/// to the group's `Do` is exact only where the portions are one colour in the group's space,
/// and each run compares only its own plane's components: `0 0 0 0.3 k` and `0 0 0 0.7 K` are
/// one colour on the chromatic plane and two on the black one. The two runs took different
/// constructions, the pair was given up and the group drawn outside its space with a report
/// (ADR 1657). So the assertions are the clause's: the pair is kept, nothing is reported, and on
/// the stroke's inner half — where it lies over the fill — the page shows what the stroke alone
/// shows, at the fill's centre what the fill alone shows. No corpus document states the
/// combination; the fixture is hand-built (trap 8).
#[test]
fn a_b_whose_portions_differ_only_in_black_keeps_its_press_pair() {
    let press = "/Group << /S /Transparency /I true /CS /DeviceCMYK >>";
    let backdrop = "0.5 0.2 0 0 k 0 0 100 100 re f /GD gs 8 w";
    let both = format!("{backdrop} 0 0 0 0.3 k 0 0 0 0.7 K 30 30 40 40 re B");
    let stroke = format!("{backdrop} 0 0 0 0.7 K 30 30 40 40 re S");
    let fill = format!("{backdrop} 0 0 0 0.3 k 30 30 40 40 re f");

    let drawn = interpret(fixture(press, "[0 0 100 100]", &both, "/Fm Do"));
    assert!(drawn.is_complete(), "{:?}", drawn.unsupported);
    let [
        Command::Group {
            commands,
            blending: Some(blending),
            ..
        },
    ] = drawn.display_list.commands()
    else {
        panic!(
            "expected one group, got {:?}",
            drawn.display_list.commands()
        );
    };
    let pdf_render::GroupBlending::FourComponents { black, .. } = blending.as_ref() else {
        panic!("expected the four-component pair, got {blending:?}");
    };
    let blends = |elements: &[Command]| {
        elements
            .iter()
            .map(|element| match element {
                Command::Group {
                    blend, isolated, ..
                } => Some((*blend, *isolated)),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(
        blends(black),
        blends(commands),
        "both halves of the pair take the same construction of the `B`"
    );

    let alone = |content: &str| interpret(fixture(press, "[0 0 100 100]", content, "/Fm Do"));
    let (stroke, fill) = (alone(&stroke), alone(&fill));
    // Device (32, 50) is page (32, 50): inside the stroke's inner half, over the fill.
    assert_eq!(
        pixel(&drawn, 32, 50),
        pixel(&stroke, 32, 50),
        "where the stroke covers the fill only the stroke contributes"
    );
    assert_eq!(
        pixel(&drawn, 50, 50),
        pixel(&fill, 50, 50),
        "inside the stroke only the fill does"
    );
    assert_ne!(
        pixel(&stroke, 32, 50),
        pixel(&fill, 32, 50),
        "and the two portions are told apart there, by their black alone"
    );
}

/// §11.6.2: a path filled *and* stroked by one operator composites once.
///
/// > Single graphics objects … shall be treated as elementary objects for transparency
/// > compositing purposes … Portions of an object shall not be composited with one another,
/// > even if they are described in a way that would seem to cause overlaps (such as a
/// > self-intersecting path, combined fill and stroke of a path, or a shading pattern
/// > containing an overlap or fold-over).
///
/// `B` fills and then strokes, and a stroke straddles its path — so the inner half of the
/// stroke covers the fill. At half alpha that band came out at 0.75 where the clause asks
/// for 0.5, which is the whole difference and is invisible to everything but a pixel.
///
/// The construction is §11.4.6's, and it is the clause's own: "[a]t any given point, only
/// the topmost object enclosing the point shall contribute", the topmost portion here being
/// the stroke, because `B` strokes second.
#[test]
fn a_filled_and_stroked_path_is_one_object() {
    let painted = interpret(fixture(
        "",
        "[0 0 100 100]",
        "",
        "/GS gs 1 0 0 rg 1 0 0 RG 10 w 30 30 40 40 re B",
    ));
    assert!(painted.is_complete(), "{:?}", painted.unsupported);

    // Device (35, 65) is page (35, 35): inside the stroke's inner half, which the fill also
    // covers. Once at 0.5 over white is (255, 127, 127); twice would be (255, 63, 63).
    assert_eq!(
        pixel(&painted, 35, 65),
        [255, 127, 127, 255],
        "the band the two portions share is painted once"
    );
    // The fill's interior, which only one portion covers, is the same colour.
    assert_eq!(pixel(&painted, 50, 50), [255, 127, 127, 255]);
}

/// §11.4.6's knockout is reported where this renderer cannot *state* an element's shape.
///
/// The clause states the reason itself:
///
/// > The existence of the knockout feature is the main reason for maintaining a separate
/// > shape value rather than only a single alpha that combines shape and opacity.
///
/// A raster of premultiplied samples has one alpha and no shape, so knockout used to reach
/// the display list only where the two coincide. Since ADR 0234 it also reaches it where the
/// shape can be stated *beside* the object — a soft mask and a constant alpha are
/// §11.6.4.3's and §11.6.4.4's opacity, so the shape is the mark without them, and a group's
/// is the union of its elements'. An image's samples may be §8.9.6.2's stencil or
/// §11.6.5.2's `/SMask`, and a shading's colours carry §11.6.4.4's constant — both were
/// reported until ADR 1017, which decides which of the two an image's alpha is and states a
/// shading's shape as where it paints (`Shading::opaque`); ADR 1022 made the first of those a
/// field of the raster (`pdf_render::Image::sample_alpha`), so §11.7.4.4's and §9.3.8's
/// implicit groups read it too. `content/transparency.rs`'s own tests hold each to the pixel,
/// and a stencil under an `/SMask` of its own states its shape apart from the mask's opacity
/// (ADRs 1218, 1279).
///
/// The second half of the condition is older and still stands: where the upper of two
/// elements is opaque and blends Normal it overwrites the lower one under either model, and
/// where two elements do not overlap there is nothing to knock out. A report on `/K true`
/// alone would name every knockout group in the corpus for a difference most of them cannot
/// show, which is the mistake §9.3.8's first draft made.
#[test]
fn a_knockout_group_reports_only_where_the_two_models_differ() {
    let reported = |group: &str, form: &str| {
        format!(
            "{:?}",
            interpret(fixture(group, "[0 0 100 100]", form, "/Fm Do")).unsupported
        )
    };
    let knockout = "/Group << /S /Transparency /I true /K true >>";

    assert!(
        !reported(
            knockout,
            "/GS gs 1 0 0 rg 10 10 50 50 re f 30 30 50 50 re f"
        )
        .contains("knockout"),
        "two fills have a shape a rasteriser draws, so the clause's rule is drawn"
    );
    assert!(
        !reported(knockout, TWO_SQUARES).contains("knockout"),
        "an opaque element under the Normal blend mode overwrites either way"
    );
    assert!(
        !reported(
            knockout,
            "/GS gs 1 0 0 rg 10 10 20 20 re f 60 60 20 20 re f"
        )
        .contains("knockout"),
        "elements that do not overlap have nothing to knock out"
    );
    assert!(
        !reported(
            "/Group << /S /Transparency /I true >>",
            "/GS gs 1 0 0 rg 10 10 50 50 re f 30 30 50 50 re f"
        )
        .contains("knockout"),
        "a group that is not a knockout group is drawn as it asks to be"
    );
    assert!(
        !reported(
            knockout,
            "1 0 0 rg 10 10 50 50 re f /GM gs 0 0 1 rg 30 30 50 50 re f"
        )
        .contains("knockout"),
        "a soft mask is opacity, so the element's shape is its path and is stated"
    );
    assert!(
        !reported(knockout, "1 0 0 rg 10 10 50 50 re f /GS gs /In Do").contains("knockout"),
        "a nested group's shape is the union of its elements' and is stated"
    );
    // A shading painted under `/GS gs` carries the constant alpha in its own colours
    // (`Shading::with_alpha`); where it paints is not in its colours, so its shape is the
    // shading made opaque (`Shading::opaque`, ADR 1017) and is stated.
    assert!(
        !reported(
            knockout,
            "1 0 0 rg 10 10 50 50 re f /GS gs q 30 30 50 50 re W n /Sh sh Q"
        )
        .contains("knockout"),
        "a translucent shading's shape is where it paints, and is stated"
    );
}

/// §11.6.4.3's `/AIS` inverts what a knockout element's shape is, and both readings are drawn.
///
/// > This is a boolean flag, set with the AIS ("alpha is shape") entry in a graphics state
/// > parameter dictionary (8.4.5, "Graphics state parameter dictionaries"): true if the soft
/// > mask contains shape values, false for opacity.
///
/// and §11.6.4.4 says the same of the two alpha constants. Under `false` — the default — the
/// mask and the constants are opacity, so an element's shape is its mark without them. Under
/// `true` they are shape, and §11.6.4.2 has already given the object itself an intrinsic
/// opacity of 1.0 everywhere, so **all three of §11.3.7.2's opacity inputs are 1.0 and the
/// alpha a rasteriser draws the element with is its shape**. This is the one place in this
/// renderer where the flag can change a pixel at all, because §11.3.7.1 makes alpha the
/// product `f × q` everywhere else.
///
/// # What is measured
///
/// One fixture, two readings, 127 of 255 apart. An opaque red square and a blue one over it
/// under a `/Luminosity` mask of a 0.5 grey. Under `/AIS false` the mask is opacity: the
/// blue's shape is its whole path, it knocks the red out entirely, and the group holds blue
/// at alpha ½ — `(127, 127, 255)` over the white page. Under `/AIS true` the mask is shape:
/// `f = 0.5`, `q = 1`, so §11.4.6's weighted average keeps half the red and adds half the
/// blue — `(127, 0, 127)`, a purple band where the other reading draws a pale blue one.
///
/// **Nine of the corpus's 974 documents state `/AIS true`** and none of their knockout groups
/// reaches this at all, which is why the witness is built by hand.
#[test]
fn alpha_is_shape_makes_the_drawn_alpha_the_knockout_shape() {
    let knockout = "/Group << /S /Transparency /I true /K true >>";
    let masked = "1 0 0 rg 10 10 50 50 re f /GM gs 0 0 1 rg 30 30 50 50 re f";
    // Page (40, 40) is inside both squares; device row 100 − 40 = 60.
    let opacity = interpret(fixture(knockout, "[0 0 100 100]", masked, "/Fm Do"));
    assert!(opacity.is_complete(), "{:?}", opacity.unsupported);
    assert_eq!(pixel(&opacity, 40, 60), [127, 127, 255, 255]);

    let shape = interpret(fixture(knockout, "[0 0 100 100]", masked, "/GT gs /Fm Do"));
    assert!(
        shape.is_complete(),
        "the reading is drawn rather than refused: {:?}",
        shape.unsupported
    );
    // Within one level of the closed form on each channel: §11.4.6's pair is two eight-bit
    // draws — `DestinationOut` with the shape and then `Plus` with the object — so each
    // carries its own rounding where the closed form rounds once.
    let drawn = pixel(&shape, 40, 60);
    for (channel, expected) in drawn.iter().zip([127_u8, 0, 127, 255]) {
        assert!(
            channel.abs_diff(expected) <= 1,
            "the mask is shape, so §11.4.6 keeps half of what it knocks out: {drawn:?}"
        );
    }
    // Outside the blue square the red is untouched under either reading, which is what says
    // the knockout is confined to a shape rather than applied to the group.
    assert_eq!(pixel(&shape, 20, 80), [255, 0, 0, 255]);
}

/// §11.4.6's knockout keeps §11.3.7.1's equality, so a knockout group carries Table 139's shape.
///
/// # What is pinned, and why the flag rather than a pixel
///
/// `Command::Group::alpha_is_shape` says that the group's accumulated alpha *is* its shape, which
/// is what lets §8.5.4's clip at the blit be taken as §10.7.4's intersection of sets. `pdf-model`
/// refused it to every knockout group until ADR 0554, on a reason — an element arriving as a
/// `Command::Shaped` pair — that `element_alpha_is_shape` already enforces element by element.
///
/// §11.4.6 states a *replacement* recurrence where §11.3.7.3 states a union, and applies each to
/// shape and to alpha alike; §11.6.4.2 gives both the same base case, "[a]ll elementary objects
/// shall have an intrinsic opacity q j of 1.0 everywhere". So with every opacity input inside the
/// group equal to 1.0, `α = f` through a knockout stage exactly as through a union.
///
/// The flag is asserted rather than a pixel because the flag is what changed: what it *buys* at
/// the pixel is `render-cpu`'s `group_clip_intersection.rs`, on a group with a clip. The
/// translucent case beside it is the control — `/GS` is `ca 0.5` read as opacity, so the paints
/// are not opaque and the equality genuinely fails.
#[test]
fn a_knockout_group_of_opaque_marks_carries_its_shape() {
    let knockout = "/Group << /S /Transparency /I true /K true >>";
    let opaque = "1 0 0 rg 10 10 50 50 re f 0 0 1 rg 30 30 50 50 re f";
    let drawn = interpret(fixture(knockout, "[0 0 100 100]", opaque, "/Fm Do"));
    let [
        Command::Group {
            alpha_is_shape,
            knockout: is_knockout,
            isolated,
            ..
        },
    ] = drawn.display_list.commands()
    else {
        panic!(
            "expected one group, got {:?}",
            drawn.display_list.commands()
        );
    };
    assert!(
        *is_knockout && *isolated,
        "the fixture states /K true and /I true"
    );
    assert!(
        *alpha_is_shape,
        "every opacity input inside is 1.0, so the group's alpha is its shape (ADR 0554)"
    );

    // The control: §11.6.4.4's constant read as opacity puts `q < 1` on both marks, and the
    // equality fails for the reason the clause gives rather than for the group's kind.
    let translucent = interpret(fixture(
        knockout,
        "[0 0 100 100]",
        "/GS gs 1 0 0 rg 10 10 50 50 re f 0 0 1 rg 30 30 50 50 re f",
        "/Fm Do",
    ));
    let [Command::Group { alpha_is_shape, .. }] = translucent.display_list.commands() else {
        panic!(
            "expected one group, got {:?}",
            translucent.display_list.commands()
        );
    };
    assert!(
        !*alpha_is_shape,
        "a half-opaque paint is §11.6.4.4's constant as opacity, and `α = f × q` parts"
    );
}

/// §11.6.4.4's constant read as *opacity* at the pixel, for a bare knockout element.
///
/// # The gap this closes
///
/// `a_knockout_group_of_opaque_marks_carries_its_shape` builds exactly this display list —
/// two translucent solid fills in an isolated knockout group — but asserts only the flag.
/// The elements go to the backend **bare** rather than as a `Command::Shaped`, because
/// `element_shape_is_coverage` holds a translucent solid's shape to be its coverage: its
/// alpha is §11.6.4.4's constant, which the clause makes opacity, so the one number a
/// rasteriser draws it with (`coverage × ca`) already separates as `shape × opacity`. Under
/// `Compose::Knockout` that draw is Porter-Duff **Source**, which weights the backdrop by
/// `1 − coverage` — the shape — and not by `1 − coverage × ca`. Every calibrated knockout
/// pixel until now took its opacity from a `/Luminosity` soft mask or a nested group's
/// constant, both of which arrive stated; the bare constant had no pixel of its own.
///
/// # The arithmetic, from the clause
///
/// `/GS` sets `ca 0.5`, so each fill is a solid at opacity ½ with shape 1 inside its path.
/// In an isolated knockout group every element composites with the transparent initial
/// backdrop (§11.4.6), so the red buffer is premultiplied `(0.5, 0, 0; 0.5)` and the blue,
/// where it covers, **replaces** it — a shape of 1 knocks the red out whole (NOTE 5) —
/// leaving `(0, 0, 0.5; 0.5)`. Over the white page each adds `1 − 0.5` of white:
///
/// ```text
/// red only     (1.0, 0.5, 0.5)  = (255, 128, 128)
/// overlap/blue (0.5, 0.5, 1.0)  = (128, 128, 255)
/// ```
///
/// Reading the constant as **shape** instead — the bare draw as source-over — would
/// composite the blue *over* the red in the overlap: `(0,0,0.5;0.5)` over `(0.5,0,0;0.5)` is
/// `(0.25, 0, 0.5; 0.75)`, which over white is `(128, 64, 191)` — a band 64 of 255 away on
/// two channels. Changing `Compose::Knockout`'s mode from `Source` to `SourceOver` is what
/// makes the overlap assertion fail with that value.
#[test]
fn a_bare_translucent_knockout_element_reads_its_constant_as_opacity() {
    let knockout = "/Group << /S /Transparency /I true /K true >>";
    let drawn = interpret(fixture(
        knockout,
        "[0 0 100 100]",
        "/GS gs 1 0 0 rg 10 10 50 50 re f 0 0 1 rg 30 30 50 50 re f",
        "/Fm Do",
    ));
    assert!(drawn.is_complete(), "{:?}", drawn.unsupported);
    // Page (20, 20) is red only (blue starts at 30); device row 100 − 20 = 80.
    let red_only = pixel(&drawn, 20, 80);
    for (channel, expected) in red_only.iter().zip([255_u8, 128, 128, 255]) {
        assert!(
            channel.abs_diff(expected) <= 1,
            "half-opaque red over white is (255, 128, 128), not {red_only:?}"
        );
    }
    // Page (40, 40) is inside both: the blue's shape is 1, so it knocks the red out whole
    // and the constant is its opacity alone. Device row 60.
    let overlap = pixel(&drawn, 40, 60);
    for (channel, expected) in overlap.iter().zip([128_u8, 128, 255, 255]) {
        assert!(
            channel.abs_diff(expected) <= 1,
            "the constant is opacity, so the blue knocks the red out whole: {overlap:?}"
        );
    }
    // Page (70, 70) is blue only, and equal to the overlap: knockout leaves no trace of the
    // red under the topmost element. Device row 30.
    assert_eq!(
        pixel(&drawn, 70, 30),
        pixel(&drawn, 40, 60),
        "the overlap holds the topmost element alone, as blue-only does"
    );
}

/// §11.4.6's `1 − f` backdrop weight for a bare constant, at a **half-covered** edge.
///
/// The companion above knocks out at a shape of 1, where `1 − f` and `1 − f × q` agree. This
/// one puts a half-covered pixel under a half-opaque bare mark, where they do not — the same
/// pixel `the_object_is_added_to_the_backdrop_the_shape_left_behind` measures for a
/// `Command::Shaped`, drawn here through the one-step `Source` path instead.
///
/// The blue rectangle starts at page x = 10.5, so device column 10 has shape `f = ½`; `/GS`
/// makes its opacity `q = ½`. Over the opaque red first element inside the isolated knockout
/// group, §11.4.6 gives premultiplied
///
/// ```text
/// P' = (1 − f) × P + f × q × blue = ½ × (1, 0, 0; 1) + ¼ × (0, 0, 1; 1)
///    = (0.5, 0, 0.25; 0.75)
/// ```
///
/// and over the white page `(0.75, 0.25, 0.5)` = **(191, 64, 128)** — the value the soft-mask
/// fixture reaches by a different route, which is what says the bare constant is the same
/// opacity a mask is. Reading the constant as shape — `Compose::Knockout`'s mode changed from
/// `Source` to `SourceOver` — composites the half-covered blue *over* the opaque red instead
/// of knocking `1 − f` of it out, and gives `(191, 0, 64)`, which is what this fails with.
#[test]
fn a_bare_constants_shape_weights_the_backdrop_at_a_half_covered_edge() {
    let drawn = interpret(fixture(
        "/Group << /S /Transparency /I true /K true >>",
        "[0 0 100 100]",
        "1 0 0 rg 0 0 100 100 re f /GS gs 0 0 1 rg 10.5 10 50 50 re f",
        "/Fm Do",
    ));
    assert!(drawn.is_complete(), "{:?}", drawn.unsupported);
    let edge = pixel(&drawn, 10, 60);
    for (channel, expected) in edge.iter().zip([191_u8, 64, 128, 255]) {
        assert!(
            channel.abs_diff(expected) <= 1,
            "half a shape keeps half the backdrop and adds the half-opaque object: {edge:?}"
        );
    }
    // The columns either side are the ends of the same formula: shape 0 keeps the red whole,
    // shape 1 replaces it with the half-opaque blue over white.
    assert_eq!(pixel(&drawn, 9, 60), [255, 0, 0, 255]);
    let inside = pixel(&drawn, 11, 60);
    for (channel, expected) in inside.iter().zip([127_u8, 127, 255, 255]) {
        assert!(
            channel.abs_diff(expected) <= 1,
            "a shape of 1 holds the blue at half opacity over white: {inside:?}"
        );
    }
}

/// The reading is a graphics state parameter, so what a group's *content* painted under
/// decides it — element by element.
///
/// Three scopes, each a shape a real file has. A statement `Q` has restored before the `Do`
/// reaches no element (ADR 0327's narrowing, whose corpus witness is `issue18032.pdf`); a
/// statement that opens the form's own content reached no mark of the earlier reading either;
/// and a statement in the middle of the content reads the elements after it under the new
/// reading and the ones before it under the old (ADR 1319). There the red square is opaque and
/// maskless, so the flag reinterprets nothing in it, and the blue one is painted under
/// `/GA`'s `/AIS true` and its `/Luminosity` mask of a 0.5 grey — shape ½ at opacity 1. At the
/// overlap §11.4.6 keeps half the red and adds half the blue, `(½, 0, ½)` opaque, which over the
/// white page is `(127, 0, 127)`; read as opacity the mask would knock the red out whole and
/// leave half the blue over white, `(127, 127, 255)`.
#[test]
fn alpha_is_shape_is_scoped_to_what_the_groups_content_painted_under() {
    let knockout = "/Group << /S /Transparency /I true /K true >>";
    let reported = |form: &str, page: &str| {
        format!(
            "{:?}",
            interpret(fixture(knockout, "[0 0 100 100]", form, page)).unsupported
        )
    };
    let squares = "1 0 0 rg 10 10 50 50 re f 0 0 1 rg 30 30 50 50 re f";
    assert!(
        !reported(squares, "q /GT gs Q /Fm Do").contains("/AIS"),
        "a statement `Q` has restored before the `Do` reaches no element of the group"
    );
    assert!(
        !reported(&format!("/GT gs {squares}"), "/Fm Do").contains("/AIS"),
        "a statement in front of the group's first mark is the whole of what it painted under"
    );
    let mixed = interpret(fixture(
        knockout,
        "[0 0 100 100]",
        "1 0 0 rg 10 10 50 50 re f /GA gs 0 0 1 rg 30 30 50 50 re f",
        "/Fm Do",
    ));
    assert!(mixed.is_complete(), "{:?}", mixed.unsupported);
    // Page (40, 40) is inside both squares; device row 100 − 40 = 60.
    let overlap = pixel(&mixed, 40, 60);
    for (channel, expected) in overlap.iter().zip([127_u8, 0, 127, 255]) {
        assert!(
            channel.abs_diff(expected) <= 2,
            "the mask is shape where it was painted under /AIS true: {overlap:?}"
        );
    }
    assert_eq!(pixel(&mixed, 20, 80), [255, 0, 0, 255]);
}

/// §11.4.6's arithmetic, at the pixel, for an element whose shape is not its coverage.
///
/// # What is measured, and against what
///
/// The clause's own two stages. Composite the object with the group's initial backdrop
/// "disregarding the object's shape and using a source shape value of 1.0 everywhere", then
/// take a "weighted average of this result with the object's immediate backdrop, using the
/// source shape as the weighting factor". On the transparent backdrop of §11.4.5's isolated
/// group that is `P' = (1 − f) × P + S` in premultiplied form, `f` the shape and `S` the
/// object's premultiplied colour.
///
/// Both fixtures paint an opaque **red** square and then a **blue** one over it whose shape
/// is 1 and whose opacity is a half — once by a `/Luminosity` soft mask of a 0.5 grey, once
/// by a nested group painted under `ca 0.5`. So in the overlap `f = 1`: the red is knocked
/// out entirely and the group holds blue at alpha ½, which over the white page is
/// `(127, 127, 255)`.
///
/// **The number the old route drew is 127 of 255 away**, and it is the reason the fixture is
/// worth the words: with the shape read off the alpha the blue composites *over* the red at
/// a half, giving `(127, 0, 127)` — a purple band where the clause asks for a pale blue one.
/// Putting the old route back makes both assertions fail on the green channel.
#[test]
fn a_stated_shape_knocks_the_element_under_it_out_entirely() {
    let knockout = "/Group << /S /Transparency /I true /K true >>";
    // Page (40, 40) is inside both squares; device row 100 − 40 = 60.
    let masked = interpret(fixture(
        knockout,
        "[0 0 100 100]",
        "1 0 0 rg 10 10 50 50 re f /GM gs 0 0 1 rg 30 30 50 50 re f",
        "/Fm Do",
    ));
    assert!(masked.is_complete(), "{:?}", masked.unsupported);
    assert_eq!(
        pixel(&masked, 40, 60),
        [127, 127, 255, 255],
        "the mask is opacity, so the shape knocks the red out whole"
    );
    // Outside the blue square the red is untouched, which is what says the knockout is
    // confined to a shape rather than applied to the group.
    assert_eq!(pixel(&masked, 20, 80), [255, 0, 0, 255]);

    let nested = interpret(fixture(
        knockout,
        "[0 0 100 100]",
        "1 0 0 rg 10 10 50 50 re f /GS gs /In Do",
        "/Fm Do",
    ));
    assert!(nested.is_complete(), "{:?}", nested.unsupported);
    assert_eq!(
        pixel(&nested, 40, 60),
        [127, 127, 255, 255],
        "a nested group's shape is where it marks, not the alpha it is painted at"
    );
    assert_eq!(pixel(&nested, 20, 80), [255, 0, 0, 255]);
}

/// §11.6.4.3's flag reinterprets a mask and two constants, so where a group states neither
/// it describes no difference and `/AIS` stated both ways refuses nothing.
///
/// The flag's whole subject is which quantity two inputs are:
///
/// > The mask may serve as a source of either shape ( fm ) or opacity ( qm ) values, depending
/// > on the setting of the alpha source parameter in the graphics state
///
/// and §11.6.4.4 says the same of `CA` and `ca`. §11.6.4.2 fixes the third input outright —
/// "All elementary objects shall have an intrinsic opacity q j of 1.0 everywhere" — so an
/// element that states neither a mask nor a constant has one shape under both readings, and a
/// group of such elements is described by *both* where it used to be described by neither.
///
/// The fixture states the flag both ways while painting two opaque fills, the upper under
/// `/BM /Multiply` so that §11.4.6's rule can change a pixel at all (`knockout_can_show`).
/// The numbers are the clause's. At the overlap the knockout group composites the topmost
/// element with the group's *initial* backdrop, which §11.4.5 makes transparent here, and
/// §11.3.6 says what a mode does against it — "[a]n alpha value of αs = 0.0 or αb = 0.0
/// results in no blend mode effect" — so the blue arrives whole: `(0, 0, 255)`. Without the
/// knockout the blue multiplies against the red under it, `(1 × 0, 0 × 0, 0 × 1)`, which is
/// black.
///
/// **Calibrated by planting** `AlphaSourcesSeen::settled_over` back to `settled`: the group is
/// then refused, the overlap reads `(0, 0, 0)` and the page reports. The second fixture is
/// one the flag does reinterpret: the red fill under `/GS`'s `ca 0.5` is painted under `/AIS
/// true` — shape ½, opacity 1 — and the blue one under `/GBF`'s `false`, still at `ca 0.5` —
/// shape 1, opacity ½. Each is read under its own (ADR 1319): at the overlap the blue's shape
/// of 1 knocks the red out and leaves half the blue over white, `(127, 127, 255)`, where
/// reading the blue's constant as shape would keep half the red, `(191, 64, 191)`.
#[test]
fn ais_stated_both_ways_refuses_nothing_the_flag_reinterprets_nothing_in() {
    let knockout = "/Group << /S /Transparency /I true /K true >>";
    let opaque = interpret(fixture(
        knockout,
        "[0 0 100 100]",
        "/GT gs 1 0 0 rg 10 10 50 50 re f /GBF gs 0 0 1 rg 30 30 50 50 re f",
        "/Fm Do",
    ));
    assert!(opaque.is_complete(), "{:?}", opaque.unsupported);
    // Page (40, 40) is inside both squares; device row 100 − 40 = 60.
    assert_eq!(
        pixel(&opaque, 40, 60),
        [0, 0, 255, 255],
        "the topmost element composites with the group's transparent initial backdrop"
    );
    assert_eq!(pixel(&opaque, 20, 80), [255, 0, 0, 255]);
    assert_eq!(pixel(&opaque, 70, 30), [0, 0, 255, 255]);

    // The same two fills under §11.6.4.4's constant, which is shape under one reading and
    // opacity under the other: each element keeps the reading it was painted under.
    let constant = interpret(fixture(
        knockout,
        "[0 0 100 100]",
        "/GT gs /GS gs 1 0 0 rg 10 10 50 50 re f /GBF gs 0 0 1 rg 30 30 50 50 re f",
        "/Fm Do",
    ));
    assert!(constant.is_complete(), "{:?}", constant.unsupported);
    let overlap = pixel(&constant, 40, 60);
    for (channel, expected) in overlap.iter().zip([127_u8, 127, 255, 255]) {
        assert!(
            channel.abs_diff(expected) <= 2,
            "the blue's constant is opacity, so its shape knocks the red out: {overlap:?}"
        );
    }
    let red = pixel(&constant, 20, 80);
    for (channel, expected) in red.iter().zip([255_u8, 128, 128, 255]) {
        assert!(
            channel.abs_diff(expected) <= 2,
            "the red alone is half its colour over white: {red:?}"
        );
    }
}

/// §11.4.4's NOTE 5: a non-isolated group whose result composites trivially is not built.
///
/// > the effect of compositing objects as a group is the same as that of compositing them
/// > separately (without grouping) if the following conditions hold:
/// >
/// > The group is non-isolated and has the same knockout attribute as its parent group
///
/// > When compositing the group's results with the group backdrop, the Normal blend mode is
/// > used, and the shape and opacity inputs are always 1.0.
///
/// The measurement is the *blend*, because that is the whole of what isolation changes: an
/// element blending Multiply inside a non-isolated group multiplies against the page. The
/// fixture paints a mid-grey page and then a red square inside the group under `/BM
/// /Multiply`; flattened, the red multiplies with the grey and darkens.
#[test]
fn a_non_isolated_group_blends_with_the_page_behind_it() {
    let inside_group = interpret(fixture(
        "/Group << /S /Transparency >>",
        "[0 0 100 100]",
        "/GB gs 1 0 0 rg 10 10 50 50 re f",
        "0.5 g 0 0 100 100 re f /Fm Do",
    ));
    assert!(
        inside_group.is_complete(),
        "nothing is owed: {:?}",
        inside_group.unsupported
    );
    let blended = pixel(&inside_group, 30, 70);

    // The same content with no group at all, which NOTE 5 says must produce the same page.
    let ungrouped = interpret(fixture(
        "",
        "[0 0 100 100]",
        "/GB gs 1 0 0 rg 10 10 50 50 re f",
        "0.5 g 0 0 100 100 re f /Fm Do",
    ));
    assert_eq!(
        blended,
        pixel(&ungrouped, 30, 70),
        "NOTE 5: grouping and not grouping are the same page"
    );

    // And an *isolated* group is the case that genuinely differs: its element multiplies
    // against a transparent backdrop rather than against the grey.
    let isolated = interpret(fixture(
        "/Group << /S /Transparency /I true >>",
        "[0 0 100 100]",
        "/GB gs 1 0 0 rg 10 10 50 50 re f",
        "0.5 g 0 0 100 100 re f /Fm Do",
    ));
    assert_ne!(
        blended,
        pixel(&isolated, 30, 70),
        "isolation is what the flag means, and it shows"
    );
}

/// A one-page fixture nesting a group inside an *isolated* one, so the inner group's
/// backdrop is partly transparent.
///
/// [`fixture`]'s page is opaque, and an opaque backdrop hides half of §11.4.4: the
/// interpolation's two weights are then the only thing acting. Here the outer form fills
/// with `/GS`'s `ca 0.5` before invoking the inner one, so the inner group's backdrop has an
/// alpha of one half and the arithmetic has an `alpha0` to carry.
///
/// `inner` is the inner form's `/Group`; `content` is what it draws; `outer_body` is the
/// outer isolated group's content, which invokes it.
fn nested_fixture(inner: &str, content: &str, outer_body: &str) -> Vec<u8> {
    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] \
         /Resources << /XObject << /Ou 5 0 R >> >> /Contents 4 0 R >>\nendobj\n\
         4 0 obj\n<< /Length 8 >>\nstream\n/Ou Do\nendstream\nendobj\n\
         5 0 obj\n<< /Type /XObject /Subtype /Form /BBox [0 0 100 100] \
         /Group << /S /Transparency /I true >> \
         /Resources << /ExtGState << /GS << /ca 0.5 >> /GB << /BM /Multiply >> >> \
         /XObject << /Fm 6 0 R >> >> /Length {} >>\nstream\n{outer_body}\nendstream\nendobj\n\
         6 0 obj\n<< /Type /XObject /Subtype /Form /BBox [0 0 100 100] {inner} \
         /Resources << /ExtGState << /GB << /BM /Multiply >> >> >> /Length {} >>\n\
         stream\n{content}\nendstream\nendobj\n",
        outer_body.len() + 1,
        content.len() + 1
    );

    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for object in body.split_inclusive("endobj\n") {
        offsets.push(out.len());
        out.push_str(object);
    }
    let xref_at = out.len();
    let size = offsets.len() + 1;
    let _ = writeln!(out, "xref\n0 {size}");
    out.push_str("0000000000 65535 f \n");
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    out.into_bytes()
}

/// §11.4.5 against §11.4.4: what is left to report once §11.4.4's own model is drawn.
///
/// A non-isolated group composites its elements onto the group's backdrop and then removes
/// that backdrop's contribution again (§11.4.4 NOTE 3). Under the Normal blend mode the
/// removal is exact and the two computations agree, which is what §11.6.7's NOTE 1 states
/// for the same computation applied to a pattern cell — so a group whose every element
/// paints Normal is drawn as an isolated one whatever it declares, and says nothing.
///
/// Where an element *does* blend, the display list states the group's own backdrop (ADR
/// 0237), and this pins that every position is drawn: a constant alpha, a soft mask and a
/// blend mode at the `Do`, and a knockout group whose rule can change a pixel — which is
/// where §11.4.6's initial backdrop and §11.4.4's immediate one part company (ADR 0307),
/// under a Normal `Do` and under a mode of its own (ADR 1305).
#[test]
fn a_non_isolated_group_reports_only_where_the_backdrop_cannot_be_stated() {
    let reported = |group: &str, form: &str, page: &str| {
        format!(
            "{:?}",
            interpret(fixture(group, "[0 0 100 100]", form, page)).unsupported
        )
    };
    let non_isolated = "/Group << /S /Transparency >>";
    let blending = "/GB gs 1 0 0 rg 10 10 50 50 re f";

    assert!(
        !reported(non_isolated, blending, "/GS gs /Fm Do").contains("non-isolated"),
        "a constant alpha at the `Do` is the weight §11.4.4's two steps collapse to"
    );
    assert!(
        !reported(non_isolated, blending, "/GM gs /Fm Do").contains("non-isolated"),
        "and so is a soft mask, which is what every corpus witness states"
    );
    assert!(
        !reported(non_isolated, blending, "/GB gs /Fm Do").contains("non-isolated"),
        "a blend mode at the `Do` is where the collapse fails, and §11.4.4's result step is \
         performed for itself instead: the group's own colour, and Table 140's group alpha \
         from NOTE 4's second set of variables (ADR 1107)"
    );
    assert!(
        !reported(non_isolated, TWO_SQUARES, "/GS gs /Fm Do").contains("non-isolated"),
        "with every element Normal the backdrop cancels and the two agree"
    );
    assert!(
        !reported(
            "/Group << /S /Transparency /I true >>",
            blending,
            "/GS gs /Fm Do"
        )
        .contains("non-isolated"),
        "an isolated group is what a rasteriser's layer already is"
    );
    assert!(
        !reported(
            "/Group << /S /Transparency /K true >>",
            blending,
            "/GS gs /Fm Do"
        )
        .contains("non-isolated"),
        "one element has no earlier element to knock out, so §11.4.6's initial backdrop is \
         §11.4.4's immediate one and the group is drawn on it"
    );
    assert!(
        !reported(
            "/Group << /S /Transparency /K true >>",
            "1 0 0 rg 10 10 50 50 re f /GB gs 0 0 1 rg 30 30 50 50 re f",
            "/GS gs /Fm Do"
        )
        .contains("non-isolated"),
        "§11.4.6 composites each element with the group's *initial* backdrop, and the display \
         list states that backdrop: every element arrives shaped and the backends retain the page beside the accumulation \
         (ADR 0327)"
    );
    assert!(
        !reported(
            "/Group << /S /Transparency /K true >>",
            "1 0 0 rg 10 10 50 50 re f /GB gs 0 0 1 rg 30 30 50 50 re f",
            "/GB gs /Fm Do"
        )
        .contains("non-isolated"),
        "and under a blend mode at the `Do` that group's accumulation is taken through \
         §11.4.4's result step, which §11.4.8 states once for every kind of group, and \
         composited as one object under the mode (ADR 1305)"
    );
}

/// §11.4.4's final composite: the group's result, through the blend mode at the `Do`, once.
///
/// > The result of applying the group compositing function shall then be treated as if it
/// > were a single object, which in turn is composited with the group's backdrop according
/// > to the formulas defined in this subclause.
///
/// # The arithmetic, from the clause and not from a renderer
///
/// The page is an opaque 0.5 grey, so `C0 = 0.5` and `α0 = 1`; the group's one element is an
/// opaque 0.5 grey too, and it is `/GB`'s **Multiply** that makes the two kinds of group
/// differ at all (§11.4.4 NOTE 2). §11.3.5.2 gives Multiply as `cb × cs` and Screen as
/// `cb + cs − cb × cs`, and §11.3.6 at `αs = αb = 1` leaves the blend function alone:
/// `Cr = B(Cb, Cs)`.
///
/// - **Non-isolated.** The element composites onto the group's backdrop, so `Cn = 0.5 × 0.5
///   = 0.25` and `αn = αgn = 1`. §11.4.4's result step is `C = Cn + (Cn − C0) × (α0/αgn −
///   α0)`, whose factor is zero here, so `C = 0.25`. At the `Do`: Multiply gives `0.5 × 0.25
///   = 0.125`, Screen gives `0.5 + 0.25 − 0.125 = 0.625`.
/// - **Isolated.** §11.4.5 composites the element onto transparency, where §11.3.6 says "[a]n
///   alpha value of αs = 0.0 or αb = 0.0 results in no blend mode effect", so `C = 0.5`. At
///   the `Do`: Multiply gives `0.25`, Screen gives `0.75`.
///
/// The two columns are what §11.4.8 makes of the same page (ADR 1107); a non-isolated group
/// drawn as the isolated one would make the left column read the right one. That is what the
/// inequality below pins.
///
/// # And a group nothing inside blends, which must read the same either way
///
/// With every element painting Normal the backdrop is composited in and removed again
/// exactly, so §11.4.4's NOTE 3 makes the two models one page whatever Table 145's `/I` says
/// — Multiply at the `Do` gives `0.25` and Screen `0.75` for both. That is the control
/// (trap 13): it shares every line of this construction except the one the clause says
/// decides it, and a removal that did anything at all to a group with nothing to remove
/// would move it.
#[test]
fn a_blend_mode_at_the_do_is_applied_to_the_group_as_one_object() {
    let grey = |group: &str, form: &str, mode: &str| {
        let page = format!("0.5 g 0 0 100 100 re f {mode} gs /Fm Do");
        i32::from(
            pixel(
                &interpret(fixture(group, "[0 0 100 100]", form, &page)),
                50,
                50,
            )[0],
        )
    };
    // A level of 255 is what an eight-bit raster states, and the composite rounds at each of
    // its own steps, so the clause's value is met to within a level rather than to the bit.
    let level = |value: f32| (value * 255.0).round() as i32;
    let close = |got: i32, want: f32, what: &str| {
        assert!(
            (got - level(want)).abs() <= 2,
            "{what}: {got} of 255 where §11.4.4 and §11.3.5.2 give {want} ({})",
            level(want)
        );
    };

    let non_isolated = "/Group << /S /Transparency >>";
    let isolated = "/Group << /S /Transparency /I true >>";
    let blending = "/GB gs 0.5 g 10 10 80 80 re f";
    let flat = "0.5 g 10 10 80 80 re f";

    close(
        grey(non_isolated, blending, "/GB"),
        0.125,
        "non-isolated under Multiply",
    );
    close(
        grey(non_isolated, blending, "/GN"),
        0.625,
        "non-isolated under Screen",
    );
    close(
        grey(isolated, blending, "/GB"),
        0.25,
        "isolated under Multiply",
    );
    close(
        grey(isolated, blending, "/GN"),
        0.75,
        "isolated under Screen",
    );
    assert_ne!(
        grey(non_isolated, blending, "/GN"),
        grey(isolated, blending, "/GN"),
        "§11.4.5's initial backdrop is what the element blends against, and it shows"
    );

    for mode in ["/GB", "/GN"] {
        let expected = if mode == "/GB" { 0.25 } else { 0.75 };
        close(
            grey(non_isolated, flat, mode),
            expected,
            "nothing blends, non-isolated",
        );
        close(
            grey(isolated, flat, mode),
            expected,
            "nothing blends, isolated",
        );
    }
}

/// §11.4.4's own model, drawn: a non-isolated group's element blends with the page.
///
/// # The arithmetic, from the clause and not from a renderer
///
/// §11.4.4 composites the elements onto the group's backdrop and then removes it again
/// (NOTE 3), and §11.3.3 composites the group's result back onto that same backdrop. The
/// removal divides by Table 140's group alpha and the re-compositing multiplies by it, so
/// with the Normal blend function at the `Do` the pair collapses to an interpolation
/// between the backdrop `B` and the elements composited onto it, `E(B)`, by the group's
/// constant alpha times its soft mask. See `Command::Group`'s `isolated` and ADR 0237.
///
/// The page is opaque red and the group's one element is an opaque **blue** under `Multiply`.
/// §11.3.5.2's Multiply is the componentwise product, so `E(B)` is `(1,0,0) × (0,0,1)` =
/// black inside the element and the red page outside it. With `w = ½` from `/GS`'s `ca`,
///
/// ```text
/// (1 − ½) × (1, 0, 0) + ½ × (0, 0, 0) = (½, 0, 0)     inside
/// (1 − ½) × (1, 0, 0) + ½ × (1, 0, 0) = (1,  0, 0)    outside
/// ```
///
/// which is **(128, 0, 0)** and **(255, 0, 0)**. Drawing the group on §11.4.5's transparent
/// backdrop instead — what this tree did until ADR 0237, and what it reported — leaves the
/// blue unblended and gives `(128, 0, 128)`: the whole blue channel.
///
/// The second half doubles the weight through a soft mask as well as the constant, because
/// a soft mask at the `Do` is what all four corpus witnesses actually state: `w = ¼` gives
/// `(¾, 0, 0)` = **(191, 0, 0)**.
#[test]
fn a_non_isolated_groups_element_blends_with_the_backdrop_the_group_is_painted_over() {
    let blend_over_red = |page: &str| {
        interpret(fixture(
            "/Group << /S /Transparency >>",
            "[0 0 100 100]",
            "/GB gs 0 0 1 rg 10 10 50 50 re f",
            page,
        ))
    };

    let by_alpha = blend_over_red("1 0 0 rg 0 0 100 100 re f /GS gs /Fm Do");
    assert!(by_alpha.is_complete(), "{:?}", by_alpha.unsupported);
    // Device y = 60 is page y = 40, inside the element; x = 70 is outside it and inside
    // the form's `/BBox`, which is the whole page.
    assert_eq!(
        pixel(&by_alpha, 30, 60),
        [128, 0, 0, 255],
        "Multiply against the page the group does not exclude leaves no blue at all"
    );
    assert_eq!(
        pixel(&by_alpha, 70, 60),
        [255, 0, 0, 255],
        "and where the group marks nothing the weight puts the page back unchanged"
    );

    let by_mask = blend_over_red("1 0 0 rg 0 0 100 100 re f /GS gs /GM gs /Fm Do");
    assert!(by_mask.is_complete(), "{:?}", by_mask.unsupported);
    assert_eq!(
        pixel(&by_mask, 30, 60),
        [191, 0, 0, 255],
        "the soft mask and the constant are one weight, and it is their product"
    );
    assert_eq!(pixel(&by_mask, 70, 60), [255, 0, 0, 255]);
}

/// The second of §11.4.6's two stages is an *addition*, and one pixel says so.
///
/// The clause's stage b) is a "weighted average of this result with the object's immediate
/// backdrop, using the source shape as the weighting factor" — the shape weights the
/// backdrop and the object arrives whole. Drawing the object with ordinary source-over after
/// emptying the shape would weight the backdrop a second time, by `1 − shape × opacity`,
/// which is right only where the object is opaque or its shape is 0 or 1. Every other test
/// here has a shape of 1 in the overlap and cannot see the difference.
///
/// So this one puts a **half-covered** pixel under a **half-opaque** object. The blue
/// rectangle starts at page x = 10.5, so device column 10 has shape `f = ½`; the `/GM` soft
/// mask is a 0.5 grey, so its opacity is `q = ½`. Over an opaque red page inside an isolated
/// knockout group, §11.4.6 gives, premultiplied,
///
/// ```text
/// P' = (1 − f) × P + f × q × blue = ½ × (1, 0, 0; 1) + ¼ × (0, 0, 1; 1)
///    = (0.5, 0, 0.25; 0.75)
/// ```
///
/// and compositing that onto the white page adds `1 − 0.75` of white to each component:
/// `(0.75, 0.25, 0.5)`, which is **(191, 64, 128)**. Source-over in the second stage gives
/// `(191, 96, 160)` instead — 32 of 255 on two channels — and that is what this fails with
/// when `Compose::Add` is changed to over.
#[test]
fn the_object_is_added_to_the_backdrop_the_shape_left_behind() {
    let painted = interpret(fixture(
        "/Group << /S /Transparency /I true /K true >>",
        "[0 0 100 100]",
        "1 0 0 rg 0 0 100 100 re f /GM gs 0 0 1 rg 10.5 10 50 50 re f",
        "/Fm Do",
    ));
    assert!(painted.is_complete(), "{:?}", painted.unsupported);
    assert_eq!(
        pixel(&painted, 10, 60),
        [191, 64, 128, 255],
        "half a shape keeps half the backdrop and the object is added to it"
    );
    // The columns either side, which are the two ends of the same formula: shape 0 keeps the
    // red whole, and shape 1 replaces it with the half-opaque blue.
    assert_eq!(pixel(&painted, 9, 60), [255, 0, 0, 255]);
    assert_eq!(pixel(&painted, 11, 60), [127, 127, 255, 255]);
}

/// §11.4.4 with a backdrop that is not opaque, which is where the interpolation shows.
///
/// # Why the page above cannot ask this
///
/// A page is opaque, and over an opaque backdrop the two weights of
/// `(1 − w) × B + w × E(B)` are the whole of the arithmetic. Nest the group inside an
/// *isolated* one and its backdrop is that group's buffer — half-transparent here — and two
/// further things become visible: the blend function inside the group sees a backdrop alpha,
/// and the region the group does **not** mark has to come back exactly as it was. Ordinary
/// source-over of the buffer would not do the second: it weights the backdrop by
/// `1 − w × alpha_buffer` where §11.4.4 weights it by `1 − w`, and at `alpha_buffer = ½` and
/// `w = ½` that is **(255, 95, 95)** against the backdrop's own (255, 127, 127) — 32 of 255
/// on two channels, the same magnitude ADR 0234 measured for §11.4.6's second stage.
///
/// # The arithmetic
///
/// The outer group fills opaque red at `ca 0.5`, so its buffer holds premultiplied
/// `(128, 0, 0; 128)` — one half of full scale as eight bits carry it. The inner
/// non-isolated group draws opaque blue under `Multiply`, whose §11.3.5.2 value is the
/// componentwise product `(1,0,0) × (0,0,1) = (0,0,0)`, so §11.3.3 gives
///
/// ```text
/// alpha = 1,  C = Cb + ((1 - alpha0) Cs + alpha0 B(Cb, Cs) - Cb) = (0, 0, 1 - 128/255)
/// ```
///
/// premultiplied `(0, 0, 127; 255)`. Interpolating at `w = ½`:
///
/// ```text
/// inside   (64, 0, 63.5; 191.5) -> (64, 0, 64; 192)
/// outside  the buffer is the backdrop, so (128, 0, 0; 128) comes back unchanged
/// ```
///
/// and the outer group over the white page adds `255 - alpha` of white to each component:
/// **(127, 63, 127)** and **(255, 127, 127)**.
///
/// Drawn on §11.4.5's transparent backdrop instead, the blue never meets the red at all and
/// the same pixel is **(127, 63, 191)**.
#[test]
fn a_non_isolated_group_inside_another_keeps_the_backdrop_alpha_it_composites_onto() {
    let content = "/GB gs 0 0 1 rg 10 10 50 50 re f";
    let invoking = "/GS gs 1 0 0 rg 0 0 100 100 re f /Fm Do";
    let backdrop_alone = "/GS gs 1 0 0 rg 0 0 100 100 re f";

    let drawn = interpret(nested_fixture(
        "/Group << /S /Transparency >>",
        content,
        invoking,
    ));
    assert!(drawn.is_complete(), "{:?}", drawn.unsupported);
    assert_eq!(
        pixel(&drawn, 30, 60),
        [127, 63, 127, 255],
        "Multiply against a half-opaque red leaves half the blue, not all of it"
    );

    // The same page with the inner form never invoked. Compared rather than predicted: this
    // is §11.4.4 with the group's own marks taken out, and it is the assertion that fails if
    // the buffer is composited back with source-over instead of interpolated.
    let backdrop = interpret(nested_fixture(
        "/Group << /S /Transparency >>",
        content,
        backdrop_alone,
    ));
    assert_eq!(
        pixel(&drawn, 70, 60),
        pixel(&backdrop, 70, 60),
        "where the group marks nothing, its backdrop comes back exactly as it was"
    );
    assert_eq!(pixel(&backdrop, 70, 60), [255, 127, 127, 255]);

    // And §11.4.5's transparent initial backdrop, the wrong construction for this group
    // (ADR 0237).
    let flattened_wrongly = interpret(nested_fixture(
        "/Group << /S /Transparency /I true >>",
        content,
        invoking,
    ));
    assert_eq!(
        pixel(&flattened_wrongly, 30, 60),
        [127, 63, 191, 255],
        "an isolated group's element multiplies against nothing and keeps its blue"
    );
}

/// A one-page fixture whose *page* states a `/Group`, with one form group inside it.
///
/// §11.4.7 makes the page group the root of §11.6.6's inheritance, and no other fixture in
/// this file states one — so until this existed there was no way to write a test about the
/// space a page composites in at all.
///
/// `page_group` is the page dictionary's `/Group` entry, written whole so a test can leave it
/// out; `form_group` is the form's; `form` is what the form draws and `page` what the page
/// draws around it.
///
/// Its `/ExtGState` dictionary carries three states about Table 57's black generation, because
/// §11.7.5.3's condition is what tells them apart: `/GK` states a function of its own — the
/// nominal one, `f(x) = x` — and `/GD` names the device's, `/BG2 /Default` beside a `/BG`
/// function, which is Table 57's own precedence ("[i]f both BG and BG2 are present in the same
/// graphics state parameter dictionary, BG2 shall take precedence") putting the default back.
/// `/GB` is the pair that *moves* a colour: `BG(x) = 1 − x` and `UCR(x) = x ÷ 2`, neither of
/// which any device default would produce, so a mark drawn under it witnesses §10.4.2.4's
/// formula rather than agreeing with it by coincidence.
fn page_group_fixture(
    page_group: &str,
    form_group: &str,
    form_resources: &str,
    form: &str,
    page: &str,
) -> Vec<u8> {
    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] {page_group} \
         /Resources << /ExtGState << /GS << /ca 0.5 /CA 0.5 >> \
         /GK << /BG2 << /FunctionType 2 /Domain [0 1] /C0 [0] /C1 [1] /N 1 >> >> \
         /GD << /BG2 /Default /BG << /FunctionType 2 /Domain [0 1] /C0 [0] /C1 [1] /N 1 >> >> \
         /GB << /BG << /FunctionType 2 /Domain [0 1] /C0 [1] /C1 [0] /N 1 >> \
         /UCR << /FunctionType 2 /Domain [0 1] /C0 [0] /C1 [0.5] /N 1 >> >> >> \
         /XObject << /Fm 5 0 R >> >> /Contents 4 0 R >>\nendobj\n\
         4 0 obj\n<< /Length {} >>\nstream\n{page}\nendstream\nendobj\n\
         5 0 obj\n<< /Type /XObject /Subtype /Form /BBox [0 0 100 100] {form_group} \
         /Resources << /ExtGState << /GS << /ca 0.5 /CA 0.5 >> >> \
         {form_resources} /XObject << /In 6 0 R >> >> /Length {} >>\n\
         stream\n{form}\nendstream\nendobj\n\
         6 0 obj\n<< /Type /XObject /Subtype /Form /BBox [0 0 100 100] \
         /Group << /S /Transparency /CS /DeviceCMYK >> \
         /Resources << /ExtGState << /GS << /ca 0.5 >> >> >> /Length {} >>\n\
         stream\n{NESTED}\nendstream\nendobj\n",
        page.len() + 1,
        form.len() + 1,
        NESTED.len() + 1
    );

    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for object in body.split_inclusive("endobj\n") {
        offsets.push(out.len());
        out.push_str(object);
    }
    let xref_at = out.len();
    let size = offsets.len() + 1;
    let _ = writeln!(out, "xref\n0 {size}");
    out.push_str("0000000000 65535 f \n");
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    out.into_bytes()
}

/// The nested non-isolated group object 6 holds, which restates `/DeviceCMYK`.
///
/// Two half-opaque fills, so that whatever space is in force is a space something composites
/// in: the report every test below reads is conditioned on that.
const NESTED: &str = "/GS gs 0 0 0 1 k 0 0 60 60 re f 1 1 0 0 k 40 40 60 60 re f";

/// §11.6.6's inheritance and §11.4.7's root of it, which decide *which* space is departed from.
///
/// The entry is not read where the file writes it. §11.6.6 gives a group's `/CS` effect "[f]or
/// isolated groups" and then says of the rest:
///
/// > For non-isolated groups, or if no group colour space is specified, the group colour space
/// > shall be inherited from the parent group or page.
///
/// and §11.7.2 repeats it — "[n]on-isolated groups shall inherit their colour space from the
/// nearest ancestor isolated parent group". So the six cases below are one clause read in one
/// direction (ADR 0251). Reporting the declared entry instead would name a non-isolated
/// `/DeviceCMYK` group on a page that composites in RGB, and would not name a page group of
/// `/DeviceCMYK` — which decides every mark on the page — at all.
#[test]
fn the_blending_space_is_the_one_in_force_rather_than_the_one_declared() {
    let probe = |page_group: &str, form_group: &str, resources: &str, page: &str| {
        let form = "/GS gs 0 1 0 rg 20 20 50 50 re f /In Do";
        let bytes = page_group_fixture(page_group, form_group, resources, form, page);
        format!("{:?}", interpret(bytes).unsupported)
    };
    let reported = |page_group: &str, form_group: &str| {
        probe(
            page_group,
            form_group,
            "",
            "/GS gs 1 0 0 RG 0 0 1 rg 10 10 50 50 re B /Fm Do",
        )
    };
    // The construction on this fixture that keeps a four-component group *undrawable*, and
    // therefore named, is the clause's own subject: the group declares `/DeviceCMYK` and what
    // is in force is §8.6.5.6's `/DefaultCMYK`, whose value "shall be used as the colour space
    // for the operation currently being performed" — here a four-component `DeviceN` this tree
    // has no conversion out of (§11.7.2), so there is no press to composite the elements in.
    // Table 145 and Errata Collection 3's Issue #134 are why the entry sits in the *group*
    // `XObject`'s resources rather than the page's.
    let page_cmyk = "/Group << /S /Transparency /CS /DeviceCMYK >>";
    let group = |entry: &str| format!("/Group << /S /Transparency {entry} >>");
    let unsampled = "/ColorSpace << /DefaultCMYK [/DeviceN [/C /M /Y /K] /DeviceCMYK \
                     << /FunctionType 2 /Domain [0 1] /C0 [0 0 0 0] /C1 [1 1 1 1] /N 1 >>] >>";
    let unsampled_press = |page_group: &str| {
        probe(
            page_group,
            &group("/I true /CS /DeviceCMYK"),
            unsampled,
            "/GS gs 1 0 0 RG 0 0 1 rg 10 10 50 50 re B /Fm Do",
        )
    };

    // A non-isolated group naming `/DeviceCMYK` on a page that states no group at all. The
    // clause hands the space to the parent, and the parent is §11.4.7's page group, whose
    // space "is inherited from the native colour space of the actual, assumed or simulated
    // output device" — this device's three components. Nothing departs.
    let inherited = reported("", &group("/CS /DeviceCMYK"));
    assert!(
        !inherited.contains("blending colour space"),
        "a non-isolated group's own /CS is not the space anything composites in: {inherited}"
    );

    // The same group with `/I true`, which is the first bullet's condition — and such a group is
    // *drawn* in the space it names rather than reported for it: its elements are interpreted
    // twice, once per half of the
    // four components, and the pair resolves at its `Do` (ADR 0327;
    // `a_group_that_introduces_a_press_composites_in_it` holds the pixels).
    let isolated = reported("", &group("/I true /CS /DeviceCMYK"));
    assert!(
        !isolated.contains("blending colour space"),
        "an isolated group's /CS is the space its elements composite in, and it composites \
         in it: {isolated}"
    );
    // With the same entry over a `/DefaultCMYK` this tree cannot sample, no press exists to
    // build the pair in, so the entry keeps the report — which is also what pins that the
    // report names the space the elements composite in, not the entry.
    let isolated_named = unsampled_press("");
    assert!(
        isolated_named.contains("blending colour space /DeviceCMYK"),
        "a knockout group's four components keep the departure named: {isolated_named}"
    );
    // And it is named once, at the point the file introduces it, rather than again at every
    // group that inherits it — the `/In` group inside restates `/DeviceCMYK` and is
    // non-isolated, so it inherits rather than introducing.
    assert_eq!(
        isolated_named.matches("blending colour space").count(),
        1,
        "one departure named where it is introduced: {isolated_named}"
    );

    // §11.4.7's page group, which decides the whole page and which this tree read nothing of
    // before. The instrument here is the display list rather than a report, because a page
    // whose colours convert into its space is *drawn* in it: `DisplayList::blending` is the
    // pair of rasters and the conversion out that §11.4.7 puts at the end of the page.
    let page_blending = |page_group: &str, form_group: &str| {
        interpret(page_group_fixture(
            page_group,
            form_group,
            "",
            "/GS gs 0 1 0 rg 20 20 50 50 re f /In Do",
            "/GS gs 1 0 0 RG 0 0 1 rg 10 10 50 50 re B /Fm Do",
        ))
        .display_list
        .blending()
        .is_some()
    };
    assert!(
        page_blending(page_cmyk, &group("")),
        "a page group's /CS is the default blending space for the page and the page is drawn \
         in it"
    );
    let page_drawn = reported(page_cmyk, &group(""));
    assert!(
        !page_drawn.contains("blending colour space"),
        "a page whose colours convert into its space is drawn in it: {page_drawn}"
    );

    // An isolated group *replaces* the inherited space, which the first bullet says outright:
    // its elements are converted to the group's space, not to the page's. An RGB group inside
    // a `/DeviceCMYK` page is drawn in the device's three components and converted into the
    // page's ink at its `Do` (ADR 1056), so the page keeps its space and nothing departs.
    let replaced = reported(page_cmyk, &group("/I true /CS /DeviceRGB"));
    assert!(
        !replaced.contains("blending colour space"),
        "an isolated RGB group inside a CMYK page is converted into it at its Do: {replaced}"
    );
    assert!(
        page_blending(page_cmyk, &group("/I true /CS /DeviceRGB")),
        "and the page is still drawn in the space its own group states"
    );

    // A page group of `/DeviceRGB` is what this tree already composites in, so it is not a
    // departure — the entry being *present* is not the condition.
    let rgb_page = reported("/Group << /S /Transparency /CS /DeviceRGB >>", &group(""));
    assert!(
        !rgb_page.contains("blending colour space"),
        "a page group naming the device's own components asks for what happens: {rgb_page}"
    );

    // And the page-level report is conditioned on something compositing, for the reason every
    // other report in this file is: an opaque Normal paint carries its colour through
    // unchanged whatever space it is carried through, so a page of them is the same page.
    let opaque = format!(
        "{:?}",
        interpret(page_group_fixture(
            page_cmyk,
            &group(""),
            "",
            "0 1 0 rg 20 20 50 50 re f",
            "0 0 1 rg 10 10 50 50 re f",
        ))
        .unsupported
    );
    assert!(
        !opaque.contains("blending colour space"),
        "nothing composites, so the space cannot change a pixel: {opaque}"
    );
}

/// §11.7.5.3's black generation is not a condition on the page's blending space.
///
/// The clause applies Table 57's `/BG`, `/BG2`, `/UCR` and `/UCR2` "only during conversion from
/// DeviceRGB to DeviceCMYK colour spaces", and names §10.4.2.4 as the conversion they are
/// parameters of — a conversion *into* the page's four components, so a stated pair cannot cost
/// the page the space §11.4.7 requires. Both bullets are carried out (the tests below measure
/// them, ADRs 1207, 1242, 2549), over the output intent's press as over the assumed one, so a
/// page stating one departs from nothing.
///
/// `/BG2`'s second admissible value is Table 57's: "the name Default, denoting the
/// black-generation function that was in effect at the start of the page", which is this
/// device's own.
#[expect(
    clippy::doc_markdown,
    reason = "the comment quotes §11.7.5.3 verbatim, and a quotation is not marked up"
)]
#[test]
fn a_stated_black_generation_keeps_the_page_in_its_space() {
    let page_cmyk = "/Group << /S /Transparency /CS /DeviceCMYK >>";
    let form_group = "/Group << /S /Transparency >>";
    let drawn = |state: &str| {
        let page = format!("/GS gs {state} 1 0 0 RG 0 0 1 rg 10 10 50 50 re B /Fm Do");
        interpret(page_group_fixture(
            page_cmyk,
            form_group,
            "",
            "/GS gs 0 1 0 rg 20 20 50 50 re f /In Do",
            &page,
        ))
    };
    for (state, what) in [
        ("", "a page stating no function"),
        ("/GK gs", "a page stating a function of its own"),
        (
            "/GD gs",
            "a page naming the device's default over a /BG beside it",
        ),
    ] {
        assert!(
            drawn(state).display_list.blending().is_some(),
            "{what} is drawn in its four components"
        );
    }

    // The output intent's press: the pair is carried out there too, so the page is whole.
    let content = "/GB gs 0.5 0.5 0.5 rg 0 0 100 100 re f /GS gs 1 1 1 1 k 0 0 100 100 re f";
    let by_intent = interpret(two_way_intent_fixture(content));
    assert!(
        by_intent.display_list.blending().is_some() && by_intent.is_complete(),
        "a stated pair over the output intent's press departs from nothing: {:?}",
        by_intent.unsupported
    );
}

/// ISO 32000-2 §10.4.2.4's conversion, run with the functions the file states.
///
/// §11.7.5.3's first bullet:
///
/// > When painting an elementary object with a DeviceRGB colour directly into a transparency
/// > group whose colour space is DeviceCMYK , the functions used shall be the current
/// > black-generation and undercolour-removal functions in effect in the graphics state at the
/// > time of the painting operation.
///
/// The colour is §10.4.2.4's own EXAMPLE — "0.2 red , 0.7 green , and 0.4 blue can also be
/// expressed as 1.0 - 0.2 = 0.8 cyan , 1.0 - 0.7 = 0.3 magenta , and 1.0 - 0.4 = 0.6 yellow" —
/// so `k = min(c, m, y) = 0.3`. The fixture's `/GB` states `BG(x) = 1 − x` and `UCR(x) = x ÷ 2`,
/// giving `BG(0.3) = 0.7` and `UCR(0.3) = 0.15`, and the clause's formula then reads
/// `cyan = min(1, max(0, 0.8 − 0.15)) = 0.65`, magenta `0.15`, yellow `0.45` and black `0.7`.
/// Every one of those numbers is the clause worked by hand; none is read off this code.
///
/// **The control is the same page with no `gs`**, which separates through the press's own search
/// (§10.3's branch, ADR 0263) and gives a visibly different ink — so the test cannot pass by the
/// two answers happening to agree. ADR 1207.
#[test]
fn a_device_rgb_colour_in_a_cmyk_group_is_separated_by_the_stated_functions() {
    // The right half composites at ½, which is what puts the page in §11.4.7's four components;
    // the left half is one opaque mark and is the one this reads.
    let drawn = |state: &str| {
        interpret(page_group_fixture(
            "/Group << /S /Transparency /CS /DeviceCMYK >>",
            "/Group << /S /Transparency >>",
            "",
            "",
            &format!(
                "{state} 0.2 0.7 0.4 rg 0 0 50 100 re f \
                 /GS gs 0 0 0 0 k 60 0 40 100 re f"
            ),
        ))
    };
    let space = pdf_model::colour::device_cmyk_blending_space();
    let under = |ink: [f32; 4]| {
        let out = space.convert(ink[0], ink[1], ink[2], ink[3]);
        [
            (out[0] * 255.0 + 0.5) as i32,
            (out[1] * 255.0 + 0.5) as i32,
            (out[2] * 255.0 + 0.5) as i32,
        ]
    };

    let stated = drawn("/GB gs");
    assert!(
        stated.display_list.blending().is_some(),
        "the page composites in its four components: {:?}",
        stated.unsupported
    );
    let painted = pixel(&stated, 25, 50);
    let want = under([0.65, 0.15, 0.45, 0.7]);
    for (axis, want) in want.into_iter().enumerate() {
        assert!(
            (i32::from(painted[axis]) - want).abs() <= 2,
            "§10.4.2.4 with the stated pair: channel {axis} of {painted:?} against {want}"
        );
    }

    // The control: the press's search, a right inverse of the conversion out inside the press's
    // gamut. This colour is outside it — the 0.8 of cyan that red's 51 asks for leaves green at
    // 178.2 only with no yellow, where blue is 233.4 — so the search answers the nearest colour
    // the press reaches (`search_ink`'s fifth step), which the sixteen corners put at (53.2,
    // 172.3, 102.3), from about 0.79 cyan and 0.74 yellow.
    let control = pixel(&drawn(""), 25, 50);
    assert!(
        (i32::from(control[0]) - 53).abs() <= 3
            && (i32::from(control[1]) - 172).abs() <= 3
            && (i32::from(control[2]) - 102).abs() <= 3,
        "with no stated pair the search lands on the press's nearest to 0.2 0.7 0.4: {control:?}"
    );
    assert!(
        control != painted,
        "a stated pair that changed nothing would not witness the clause: {painted:?}"
    );
}

/// ISO 32000-2 §11.7.5.3's first bullet over a `DeviceCMYK` page whose press is sampled from
/// its output intent's bi-directional profile (§14.11.5), and §10.4.2.4's device default where
/// the state states no pair. ADR 2549. The bullet, §11.7.5.3:
///
/// > When painting an elementary object with a DeviceRGB colour directly into a transparency
/// > group whose colour space is DeviceCMYK , the functions used shall be the current
/// > black-generation and undercolour-removal functions in effect in the graphics state at the
/// > time of the painting operation.
///
/// The fixture's `/GB` states `BG(x) = 1 − x` and no undercolour removal, so the nominal one
/// stands. §10.4.2.4's own EXAMPLE colour `0.2 0.7 0.4` is `c = 0.8`, `m = 0.3`, `y = 0.6`, so
/// `k = 0.3`, `BG(0.3) = 0.7`, and removing `0.3` leaves `0.5 0 0.3` — the inks `0.5 0 0.3 0.7`,
/// which a `k` of the same four paints into the same press with no conversion at all
/// (§8.6.5.7). Where nothing is stated the press's own `B2A` table converts the colour in, and
/// the same profile stated as the page group's `ICCBased` space is that table by ADR 2170 —
/// with or without the pair, because converting into an `ICCBased` space is not a "conversion
/// from DeviceRGB to DeviceCMYK".
#[expect(
    clippy::doc_markdown,
    reason = "the comment quotes §11.7.5.3 verbatim, and a quotation is not marked up"
)]
#[test]
fn a_device_rgb_colour_into_the_output_intents_press_is_separated_by_the_stated_functions() {
    let paint = "0.2 0.7 0.4 rg 0 0 100 100 re f";
    let stated = interpret(two_way_intent_fixture(&format!("/GB gs {paint}")));
    assert!(
        stated.is_complete(),
        "nothing departs: {:?}",
        stated.unsupported
    );
    let separated = pixel(&stated, 50, 50);
    let inks = centre_of(two_way_intent_fixture("0.5 0 0.3 0.7 k 0 0 100 100 re f"));
    assert!(
        agrees(separated, inks, 1),
        "§10.4.2.4 with the stated pair is the inks 0.5 0 0.3 0.7: {separated:?} against {inks:?}"
    );

    let by_table = centre_of(two_way_press_fixture(paint));
    let unstated = centre_of(two_way_intent_fixture(paint));
    assert!(
        agrees(unstated, by_table, 1),
        "no pair stated: the profile's own B2A, {unstated:?} against {by_table:?}"
    );
    assert!(
        !agrees(unstated, separated, 8),
        "a pair that changed nothing would not witness the bullet: {separated:?}"
    );
    let icc_stated = centre_of(two_way_press_fixture(&format!("/GB gs {paint}")));
    assert!(
        agrees(icc_stated, by_table, 1),
        "an ICCBased page keeps its table under the pair: {icc_stated:?} against {by_table:?}"
    );

    // The same colour as an image's one sample, `33 B3 66`, which the caches convert through
    // `Conversion` rather than the interpreter's own route: both branches again.
    let image = "q 100 0 0 100 0 0 cm BI /W 1 /H 1 /BPC 8 /CS /RGB /F /AHx ID 33B366> EI Q";
    let sampled = centre_of(two_way_intent_fixture(&format!("/GB gs {image}")));
    assert!(
        agrees(sampled, inks, 1),
        "an image's sample under the pair: {sampled:?} against {inks:?}"
    );
    let icc_sampled = centre_of(two_way_press_fixture(&format!("/GB gs {image}")));
    let icc_table = centre_of(two_way_press_fixture(image));
    assert!(
        agrees(icc_sampled, icc_table, 1) && agrees(icc_table, by_table, 1),
        "an ICCBased page's image keeps its table: {icc_sampled:?} against {icc_table:?}"
    );
}

/// §11.7.5.3's second bullet into the same press: a `DeviceRGB` group painted into the output
/// intent's `DeviceCMYK` page takes the pair in force at its `Do` (ADR 2549).
///
/// > When painting a transparency group whose colour space is DeviceRGB into a parent group
/// > whose colour space is DeviceCMYK , the functions used shall be the ones in effect at the
/// > time the Do operator is applied to the group.
///
/// The group's left half is `0.25 0.75 0.5`: `c = 0.75`, `m = 0.25`, `y = 0.5`, `k = 0.25`,
/// `BG(0.25) = 0.75` and the nominal removal of `0.25`, so the inks `0.5 0 0.25 0.75`. The
/// tolerance is the parent cube's interpolation, which ADR 1242 samples.
#[test]
fn a_device_rgb_group_into_the_output_intents_press_takes_the_pair_at_the_do() {
    let form = "0.25 0.75 0.5 rg 0 0 50 100 re f /GS gs 0 0 1 rg 60 0 40 100 re f";
    let objects = format!(
        "6 0 obj\n<< /Type /XObject /Subtype /Form /BBox [0 0 100 100] \
         /Group << /S /Transparency /CS /DeviceRGB /I true >> \
         /Resources << /ExtGState << /GS << /ca 0.5 /CA 0.5 >> >> >> /Length {} >>\n\
         stream\n{form}\nendstream\nendobj\n",
        form.len() + 1
    );
    let at = |content: &str| {
        let page = interpret(two_way_intent_resources(
            content,
            "/XObject << /Fm 6 0 R >>",
            &objects,
        ));
        assert!(page.is_complete(), "{content}: {:?}", page.unsupported);
        pixel(&page, 25, 50)
    };
    let stated = at("/GB gs /Fm Do");
    let inks = at("0.5 0 0.25 0.75 k 0 0 100 100 re f");
    assert!(
        agrees(stated, inks, 3),
        "§10.4.2.4 with the pair at the Do: {stated:?} against the inks' {inks:?}"
    );
    let unstated = at("/Fm Do");
    assert!(
        !agrees(unstated, stated, 8),
        "a pair that changed nothing at the Do would not witness the bullet: {stated:?}"
    );
}

/// §11.7.5.3's second bullet names a parent whose colour space is `DeviceCMYK`, and an
/// `ICCBased` parent is not one (ADR 2170): the same `DeviceRGB` group, drawn under the moving
/// pair into an isolated `ICCBased` group over the same two-way profile, is the picture drawn
/// with no pair at all. The page itself reports a `TransparencyGroup` departure for this nesting,
/// so completeness is not asserted; removing the filter at the `Do` moves the pixel, which is what
/// makes the comparison a witness.
#[test]
fn a_device_rgb_group_into_an_icc_based_parent_takes_no_pair_at_the_do() {
    let form = "0.25 0.75 0.5 rg 0 0 50 100 re f /GS gs 0 0 1 rg 60 0 40 100 re f";
    let at = |inner: &str| {
        let objects = format!(
            "6 0 obj\n<< /Type /XObject /Subtype /Form /BBox [0 0 100 100] \
             /Group << /S /Transparency /CS /DeviceRGB /I true >> \
             /Resources << /ExtGState << /GS << /ca 0.5 /CA 0.5 >> >> >> /Length {} >>\n\
             stream\n{form}\nendstream\nendobj\n\
             7 0 obj\n<< /Type /XObject /Subtype /Form /BBox [0 0 100 100] \
             /Group << /S /Transparency /CS [/ICCBased 5 0 R] /I true >> /Length {} >>\n\
             stream\n{inner}\nendstream\nendobj\n",
            form.len() + 1,
            inner.len() + 1
        );
        let page = interpret(two_way_intent_resources(
            "/Fp Do",
            "/XObject << /Fm 6 0 R /Fp 7 0 R >>",
            &objects,
        ));
        pixel(&page, 25, 50)
    };
    let stated = at("/GB gs /Fm Do");
    let unstated = at("/Fm Do");
    assert!(
        agrees(stated, unstated, 1),
        "an ICCBased parent is not DeviceCMYK, so the pair is not its: {stated:?} against {unstated:?}"
    );
}

/// What compositing in `/DeviceCMYK` costs, against compositing in the device's components.
///
/// This is the arithmetic behind the report above, and it is why the report is a report rather
/// than a construction. §11.3.3 composites two colours as a weighted average and §11.3.6 says
/// so — "the compositing formula collapses to a simple weighted average of the backdrop and
/// source colours" under `Normal` — so doing it in the blending space and converting once at
/// the end agrees with converting first and compositing in the device's components **exactly
/// when the conversion is affine over the colours involved**, and only then.
///
/// This tree's `DeviceCMYK` conversion is multilinear over the ink cube (ADRs 0009, 0042),
/// which is not affine: the interpolation carries products of the four inks. The two orders of
/// operation therefore differ, and the fixture below is the simplest case there is — a
/// half-opaque registration black over paper, which is 51.5 of 255 apart. That number is what
/// makes §11.6.6's blending space a second raster format rather than a colour conversion, and
/// ADR 0251 has the 300 000-case measurement it is the head of.
#[test]
fn compositing_in_cmyk_is_not_compositing_in_the_device_and_this_is_the_gap() {
    use pdf_model::colour::ColourSpace;

    // §11.3.3 under `Normal`, over an opaque backdrop: `Cr = (1 − as) × Cb + as × Cs`.
    let mix = |backdrop: &[f32], source: &[f32], alpha: f32| -> Vec<f32> {
        backdrop
            .iter()
            .zip(source)
            .map(|(b, s)| (1.0 - alpha) * b + alpha * s)
            .collect()
    };
    let rgb = |values: &[f32]| {
        let colour = ColourSpace::Cmyk.to_rgb(values);
        [colour.r, colour.g, colour.b]
    };

    let paper = [0.0, 0.0, 0.0, 0.0];
    let registration = [1.0, 1.0, 1.0, 1.0];

    // §11.6.6's order: composite in the blending space, convert the result once.
    let in_cmyk = rgb(&mix(&paper, &registration, 0.5));
    // This tree's order: convert each colour, composite on the device's components.
    let in_device = mix(&rgb(&paper), &rgb(&registration), 0.5);

    let gap = in_cmyk
        .iter()
        .zip(&in_device)
        .map(|(a, b)| (a - b).abs())
        .fold(0.0_f32, f32::max);
    assert!(
        gap * 255.0 > 51.0,
        "half of registration black over paper is {in_cmyk:?} in CMYK and {in_device:?} on \
         the device, {:.1} of 255 apart",
        gap * 255.0
    );

    // And the direction is not an accident: compositing in ink makes the half-covered pixel
    // *darker* than mixing the two converted colours, because half the ink of registration
    // black is still most of the way to black.
    assert!(
        in_cmyk[0] < in_device[0] && in_cmyk[1] < in_device[1] && in_cmyk[2] < in_device[2],
        "compositing in ink is darker: {in_cmyk:?} against {in_device:?}"
    );

    // Where the conversion *is* affine the two orders agree, which is the other half of the
    // claim and is what ADR 0220 relied on one clause over: a `DeviceGray` colour taken into
    // CMYK moves along one edge of the cube, and multilinear interpolation is affine on an
    // edge.
    let dark = [0.0, 0.0, 0.0, 0.8];
    let light = [0.0, 0.0, 0.0, 0.2];
    let along_the_edge = rgb(&mix(&dark, &light, 0.5));
    let converted_first = mix(&rgb(&dark), &rgb(&light), 0.5);
    for (a, b) in along_the_edge.iter().zip(&converted_first) {
        assert!(
            (a - b).abs() * 255.0 < 0.5,
            "on one edge of the ink cube the two orders agree: {along_the_edge:?} against \
             {converted_first:?}"
        );
    }
}

/// Paper laid down opaque, then half of registration black over it.
///
/// The backdrop has to be *painted* rather than left to the medium: §11.4.7 makes the page
/// group isolated, so an unpainted pixel is transparent and the medium is composited with the
/// page's result **after** the conversion out of the blending space — where both orders of
/// operation agree. What tells them apart is a composite that happens inside the page, and
/// `0 0 0 0 k` is the paper written as ink.
const INK_OVER_PAPER: &str = "0 0 0 0 k 0 0 100 100 re f\n\
                              /GS gs 1 1 1 1 k 0 0 100 100 re f";

/// §11.4.7's page group, drawn in the space it names rather than on the device's components.
///
/// > All page-level compositing shall be done in the default blending colour space of the
/// > page, and the entire result shall then, if the colour spaces are not equivalent, be
/// > converted to the native colour space of the output device before being composited with
/// > the context-dependent backdrop.
///
/// Half of registration black over paper is the fixture ADR 0251 priced this population with:
/// composited in ink it is `[0.5, 0.5, 0.5, 0.5]`, which is the average of the ink cube's
/// sixteen corners and **74 of 255** in red; composited on the device it is the average of
/// black and white, **127.5**. The old route is put back by the second half of the test, which
/// states no `/CS` at all and gets 127 — so the number this asserts is a difference this round
/// made rather than a number that was already there.
#[test]
fn a_page_group_in_ink_composites_in_ink() {
    let ink = interpret(page_group_fixture(
        "/Group << /S /Transparency /CS /DeviceCMYK >>",
        "",
        "",
        "",
        INK_OVER_PAPER,
    ));
    assert!(
        !format!("{:?}", ink.unsupported).contains("blending colour space"),
        "the page is drawn in the space it states: {:?}",
        ink.unsupported
    );
    let drawn = pixel(&ink, 50, 50);
    assert_eq!(
        drawn[3], 255,
        "the paper underneath is opaque, so the pixel is"
    );
    assert!(
        (73..=75).contains(&drawn[0]),
        "half of registration black over paper is the cube's own average, 74 of 255: {drawn:?}"
    );

    // The old route, stated by a page that names no blending space: the two colours are
    // converted first and averaged on the device's components, which is 127.5.
    let device = interpret(page_group_fixture("", "", "", "", INK_OVER_PAPER));
    let plain = pixel(&device, 50, 50);
    assert!(
        (127..=128).contains(&plain[0]),
        "converting first and averaging gives 127.5 of 255: {plain:?}"
    );
}

/// A colour §11.7.2 has to convert *into* the blending space is converted, and comes back.
///
/// > If the colour space of a graphics object within the group is not equivalent to the
/// > group's blending colour space, then it shall be converted to the group's colour space ,
/// > and all blending and compositing computations shall be done in that space
///
/// §11.7.5.3 puts that conversion on the same branch as the conversion *out*, because it is
/// the same conversion with a different target:
///
/// > Whereas in the opaque imaging model the target space shall always be the native colour
/// > space of the output device, in the transparent model it may instead be the group colour
/// > space of a transparency group into which an object is being painted.
///
/// So a `DeviceRGB` mark on such a page is separated by a right inverse of the ink cube and
/// comes back the colour the file states — which is the claim, and the reason the page no
/// longer reports. ADR 0263. `1 0 0 rg` is the *exception* the same test pins: no mixture of
/// these inks makes `#FF0000`, so it lands on the red corner, which is the gamut this
/// blending space has and not an error.
#[test]
fn a_colour_from_outside_the_blending_space_is_converted_into_it_and_comes_back() {
    let mixed = interpret(page_group_fixture(
        "/Group << /S /Transparency /CS /DeviceCMYK >>",
        "",
        "",
        "",
        "0 0 0 0 k 0 0 100 100 re f\n\
         q /GS gs 1 1 1 1 k 0 0 100 100 re f Q\n\
         0.298 0.686 0.314 rg 0 0 10 10 re f\n\
         1 0 0 rg 20 0 10 10 re f",
    ));
    assert!(
        !format!("{:?}", mixed.unsupported).contains("blending colour space"),
        "the page is drawn in the space it states: {:?}",
        mixed.unsupported
    );

    // The panel green ADR 0262's picture lost: inside the inks' gamut, so it comes back. The
    // tolerance is one level and it is two roundings rather than slack — `0.298 0.686 0.314`
    // is (76.0, 174.9, 80.1) of 255 before anything converts it, and the conversion is exact
    // to half a level by `ColourSpace::to_cmyk`'s own bound.
    let green = pixel(&mixed, 5, 95);
    for (channel, wanted) in green[0..3].iter().zip([76i32, 175, 80]) {
        let gap = i32::from(*channel) - wanted;
        assert!(
            gap.abs() <= 1,
            "a colour the inks can make survives the round trip: {green:?}"
        );
    }

    // And the one that is outside it, on the boundary the corners themselves state.
    let red = pixel(&mixed, 25, 95);
    assert_eq!(
        red[0..3],
        [230, 14, 21],
        "pure red is outside the inks' gamut and lands on the red corner"
    );
}

/// The old route put back: §10.4.2.4 into ink and this tree's cube out is not the identity.
///
/// The numbers this asserts are the ones ADR 0262 refused to ship, and they are asserted here
/// so that the test above is a difference this round made rather than a number that was
/// already there. §10.4.2.4 with the nominal functions sends `0.298 0.686 0.314 rg` to
/// `[0.388, 0, 0.372, 0.314]` and `1 0 0 rg` to `[0, 1, 1, 0]`; taken back through the ink
/// cube those are a grey-green and the red corner.
#[test]
fn the_route_this_round_replaced_moves_a_colour_that_composites_with_nothing() {
    let classic = |red: f32, green: f32, blue: f32| {
        let (c, m, y) = (1.0 - red, 1.0 - green, 1.0 - blue);
        let k = c.min(m).min(y);
        [c - k, m - k, y - k, k]
    };
    let panel = classic(0.298, 0.686, 0.314);
    let drawn = interpret(page_group_fixture(
        "",
        "",
        "",
        "",
        &format!(
            "{} {} {} {} k 0 0 100 100 re f",
            panel[0], panel[1], panel[2], panel[3]
        ),
    ));
    let grey_green = pixel(&drawn, 50, 50);
    assert_eq!(
        grey_green[0..3],
        [112, 153, 118],
        "§10.4.2.4 followed by the cube is not the identity on the panel green"
    );
}

/// Half of registration black over paper, which is the one composite these presses differ on.
///
/// §11.3.4 applies the compositing formula per component, so an opaque `0 0 0 0 k` under a
/// half-opaque `1 1 1 1 k` leaves every one of the four at 0.5 — whatever the press is. What
/// the press decides is the colour those four *are*, which §11.4.7 converts once at the end.
/// A one-page fixture whose page composites in the press [`icc_cmyk_profile_of`] describes.
///
/// [`press_fixture`] over a variant, so that a test can open several documents naming
/// *different* presses in one process — which is what the budget being the interpretation's
/// makes drawable and what it used to make a report. ADR 0417.
fn press_variant_fixture(variant: usize, content: &str) -> Vec<u8> {
    let hex = profile_stream_of(variant);
    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] \
         /Group << /S /Transparency /CS [/ICCBased 5 0 R] >> \
         /Resources << /ExtGState << /GS << /ca 0.5 /CA 0.5 >> >> >> \
         /Contents 4 0 R >>\nendobj\n\
         4 0 obj\n<< /Length {} >>\nstream\n{content}\nendstream\nendobj\n\
         5 0 obj\n<< /N 4 /Filter /ASCIIHexDecode /Length {} >>\nstream\n{hex}\nendstream\n\
         endobj\n",
        content.len() + 1,
        hex.len() + 1
    );
    assemble(&body)
}

/// A one-page fixture whose content states `presses` sibling groups, each naming its own press.
///
/// One page, one `Do` per group, each group isolated and each stating a four-component
/// `ICCBased` `/CS` of its own — so the page names `presses` **distinct** presses and
/// what the page's press charge is a statement about is this file rather than whatever else the
/// process has open. Each group composites, which is the condition §11.6.6's report
/// fires on, so a group drawn in its press says nothing and a group refused one says so.
///
/// `first` is which [`press_xyz_of`] variant the run of presses starts at, so that two of these
/// can name two **disjoint** sets. That is not decoration: two pages naming the same eight
/// presses would be drawn identically by a process-wide table as well as by this one, and the
/// test would pass with the defect put back.
fn many_press_fixture(presses: usize, first: usize) -> Vec<u8> {
    // `/ca 0.5` and two fills, because a group whose commands do not composite is a group the
    // colour space cannot change the picture of — and therefore one that reports nothing
    // either way, which would make the test pass without discriminating.
    let inside = "/GS gs 0 0 0 0 k 0 0 100 100 re f\n1 1 1 1 k 0 0 100 100 re f";
    let mut names = String::new();
    let mut content = String::new();
    let mut body = String::new();
    for index in 0..presses {
        let profile = 5 + 2 * index;
        let form = profile + 1;
        let _ = write!(names, "/F{index} {form} 0 R ");
        let _ = writeln!(content, "q /F{index} Do Q");
    }

    let _ = write!(
        body,
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] \
         /Resources << /XObject << {names}>> >> /Contents 4 0 R >>\nendobj\n\
         4 0 obj\n<< /Length {} >>\nstream\n{content}\nendstream\nendobj\n",
        content.len() + 1
    );
    for index in 0..presses {
        let profile = 5 + 2 * index;
        let form = profile + 1;
        let hex = profile_stream_of(first + index);
        let _ = write!(
            body,
            "{profile} 0 obj\n<< /N 4 /Filter /ASCIIHexDecode /Length {} >>\nstream\n{hex}\n\
             endstream\nendobj\n\
             {form} 0 obj\n<< /Type /XObject /Subtype /Form /BBox [0 0 100 100] \
             /Group << /S /Transparency /I true /CS [/ICCBased {profile} 0 R] >> \
             /Resources << /ExtGState << /GS << /ca 0.5 /CA 0.5 >> >> >> \
             /Length {} >>\nstream\n{inside}\nendstream\nendobj\n",
            hex.len() + 1,
            inside.len() + 1
        );
    }
    assemble(&body)
}

/// Sixteen documents in one process, each naming a press of its own, and every one is drawn in it.
///
/// **A viewer left open across a working day opens many documents, and what one page names must
/// never depend on the pages opened before it** (ADR 0417). The budget is the interpretation's,
/// so the sixteenth document is drawn exactly as the first is, and nothing about the order they
/// were opened in reaches the answer.
///
/// A test could not be written at all while the table of presses was a `static`: filling its slots
/// here would have spent them for every other test in this binary.
#[test]
fn every_document_in_one_process_is_drawn_in_the_press_it_names() {
    for variant in 0..16 {
        let drawn = interpret(press_variant_fixture(variant, HALF_REGISTRATION));
        let reported = format!("{:?}", drawn.unsupported);
        assert!(
            !reported.contains("blending colour space"),
            "document {variant} of a process is drawn in its own press: {reported}"
        );
        assert!(
            drawn.display_list.blending().is_some(),
            "document {variant} of a process carries the pair §11.4.7 asks for"
        );
    }
}

/// A page naming twenty distinct presses is drawn in every one, and what it spends is its own.
///
/// ISO 32000-2 §11.7.2 gives each group its own blending colour space and the standard states no
/// number of distinct profiles a page may name, so the page's need decides: twenty presses are
/// twenty, charged to the page's memory bound (ADR 2532). **And a page that names many takes
/// nothing from the next page**: the second fixture names a disjoint set after the first and is
/// complete, where a process-wide table would have had nothing left to give it.
#[test]
fn a_page_naming_many_presses_is_drawn_in_each_and_spends_no_other_page() {
    const NAMED: usize = 20;
    for first in [0, NAMED] {
        let page = interpret(many_press_fixture(NAMED, first));
        let reported = format!("{:?}", page.unsupported);
        assert!(
            !reported.contains("blending colour space"),
            "a page naming {NAMED} distinct presses is drawn in all of them: {reported}"
        );
        assert_eq!(
            page.presses_named,
            Ok(NAMED),
            "each distinct profile of the page is a press of its own"
        );
        assert!(
            page.list_bytes < pdf_model::MAX_LIST_BYTES,
            "twenty presses are far inside the page's memory bound"
        );
    }
}

/// A hostile page naming profiles to the page's memory bound is drawn in as many presses as the
/// bound admits and refused the next by name; its memory is the bound's.
///
/// `#[ignore]`d because it samples about fifteen hundred presses twice: run it in release as
/// `cargo test --release -p pdf-model --test transparency_suite transparency_groups::a_hostile_page -- --ignored`,
/// beside a measurement of the child's peak resident set (ADR 2532 prints it beside HEAD's).
/// `PRESS_PROBE_ONLY_AT_BOUND=1` skips the over-the-bound half, so that a probe measures one page.
#[test]
// not a gate: a probe of the memory a hostile page may hold, run by hand when the bound or a
// press's size moves; it samples about fifteen hundred presses, which no merge's tier can afford,
// and the twenty-press test beside it holds the same arithmetic in the gate (ADR 2532)
#[ignore = "samples ~1 500 presses twice; a probe of memory, run by hand in release"]
fn a_hostile_page_naming_profiles_to_the_bound_is_refused_by_name_past_it() {
    // The fixture profile is one-way, so a press is charged `PRESS_BYTES` and nothing for a kept
    // profile (`Presses::press_for_profile`'s `press_charge`). The bound holds the page's list
    // too, about a mebibyte of it for this many groups: a press fewer than the presses alone could
    // take leaves the list its room.
    let most = pdf_model::MAX_LIST_BYTES / pdf_model::colour::PRESS_BYTES;
    let at_the_bound = most - 1;
    let drawn = interpret(many_press_fixture(at_the_bound, 0));
    let reported = format!("{:?}", drawn.unsupported);
    assert!(
        !reported.contains("blending colour space") && !reported.contains("ListBytes"),
        "a page whose presses and list fit the bound is drawn in all of it: {reported}"
    );
    assert_eq!(drawn.presses_named, Ok(at_the_bound));
    if std::env::var_os("PRESS_PROBE_ONLY_AT_BOUND").is_some() {
        return;
    }
    drop(drawn);
    // One press more than the presses alone could take is refused by name in one of two voices,
    // whichever the page reaches first: the group painted in its parent's space with the press
    // named as the reason, or the page's list stopped as `ListBytes`, which counts the presses
    // held (`ListBudget::passes`). Never neither, and never more presses than the bound admits.
    let over = interpret(many_press_fixture(most + 1, most + 1));
    let reported = format!("{:?}", over.unsupported);
    assert!(
        reported.contains("blending colour space") || reported.contains("ListBytes"),
        "the page that does not fit is refused by name, never given a fallback silently: {reported}"
    );
    let named = over.presses_named.expect("the page's presses are counted");
    assert!(
        named <= most,
        "a refused press is not held: {named} named, {most} admitted"
    );
}

const HALF_REGISTRATION: &str = "0 0 0 0 k 0 0 100 100 re f\n\
                                 /GS gs 1 1 1 1 k 0 0 100 100 re f";

/// The three routes a document names its press by all reach that press, and it is drawn.
///
/// §11.4.7 gives the page group's `/CS` the whole page, and Annex P — informative, and the
/// standard's own algorithm for this question — puts the three routes in order: a device
/// blending space "first appl[ies] the default colour space mechanism" (§8.6.5.6's
/// `/DefaultCMYK`, whose value "shall be used as the colour space for the operation currently
/// being performed"); a page group otherwise inherits "from the output device, or from the
/// output intent" (§14.11.5); and a `/CS` that is itself a four-component `ICCBased` space is
/// §11.7.2's own case:
///
/// > If an isolated transparency group or page has an ICCBased 'CMYK' colour space ,
/// > DeviceCMYK shall be redefined within the transparency group to be the same as the
/// > blending colour space
///
/// Half of registration black is `[0.5, 0.5, 0.5, 0.5]` by §11.3.4. The expected pixel is
/// independently derived from the fixture's sixteen quantized CLUT corners, black point
/// compensation and the selected sRGB display transform. It pins this renderer's output
/// policy, not a device-independent pixel required by ISO. ADR 0272.
#[test]
fn the_three_routes_to_a_press_all_composite_in_it() {
    // At the midpoint, average the sixteen u1Fixed15 XYZ corners, compensate the all-ink
    // black point, then apply the D50-adapted sRGB matrix and transfer curve. Rounded
    // encoded channels are [169, 149, 147]; no production ICC helper supplies the oracle.
    let expected = [169, 149, 147];

    let routes = [
        (
            "the page group's own /CS (§11.7.2)",
            press_fixture(
                "/Group << /S /Transparency /CS [/ICCBased 5 0 R] >>",
                "",
                "",
                HALF_REGISTRATION,
            ),
        ),
        (
            "§8.6.5.6's /DefaultCMYK",
            press_fixture(
                "/Group << /S /Transparency /CS /DeviceCMYK >>",
                "/ColorSpace << /DefaultCMYK [/ICCBased 5 0 R] >>",
                "",
                HALF_REGISTRATION,
            ),
        ),
        (
            "§14.11.5's output intent",
            press_fixture(
                "/Group << /S /Transparency /CS /DeviceCMYK >>",
                "",
                "/OutputIntents [<< /Type /OutputIntent /S /GTS_PDFX \
                 /OutputConditionIdentifier (fixture) /DestOutputProfile 5 0 R >>]",
                HALF_REGISTRATION,
            ),
        ),
    ];
    for (route, fixture) in routes {
        let drawn = interpret(fixture);
        let reported = format!("{:?}", drawn.unsupported);
        assert!(
            !reported.contains("blending colour space"),
            "a press reached by {route} is drawn rather than reported: {reported}"
        );
        let painted = pixel(&drawn, 50, 50);
        assert_eq!(painted[3], 255, "{route}: the paper is opaque");
        for (axis, (got, want)) in painted.iter().zip(expected).enumerate() {
            assert!(
                (i32::from(*got) - want).abs() <= 2,
                "{route}: channel {axis} is {got} where the press says {want} \
                 (the whole pixel is {painted:?} against {expected:?})"
            );
        }
    }

    // And the same content on a page that names no press is the *assumed* inks' answer, which
    // is the cube's mean, 74 of 255 in red. That is what makes the block above a press rather
    // than a constant: put the assumed cube back and every channel moves.
    let assumed = pixel(
        &interpret(page_group_fixture(
            "/Group << /S /Transparency /CS /DeviceCMYK >>",
            "",
            "",
            "",
            HALF_REGISTRATION,
        )),
        50,
        50,
    );
    assert!(
        (74..=75).contains(&assumed[0]),
        "the assumed press still answers 74 of 255 in red: {assumed:?}"
    );
    assert!(
        (i32::from(assumed[0]) - expected[0]).abs() > 8,
        "and the two presses are plainly different pictures: {assumed:?} against {expected:?}"
    );
}

/// A colour already in the press's own space is passed through rather than round-tripped.
///
/// §8.6.5.7 is what asks for that, and says why: an implicit conversion "avoids any unwanted
/// computational error and in the case of 4 component colour spaces avoids the conversion from
/// 4 components to 3 and back to 4, a process that loses critical colour information".
///
/// The two fills below state the same four components, one through `k` — which §11.7.2
/// redefines to be the blending space — and one through `scn` in the `ICCBased` space itself.
/// A round trip through sRGB and back would answer a *different* separation for at least one
/// of them, and the composite of the two would show it.
#[test]
fn a_colour_in_the_presss_own_space_is_not_converted_into_it() {
    let drawn = interpret(press_fixture(
        "/Group << /S /Transparency /CS [/ICCBased 5 0 R] >>",
        "/ColorSpace << /Press [/ICCBased 5 0 R] >>",
        "",
        "0.8 0.2 0.1 0.4 k 0 0 100 100 re f\n\
         /Press cs 0.8 0.2 0.1 0.4 scn /GS gs 0 0 100 100 re f",
    ));
    let painted = pixel(&drawn, 50, 50);
    let profile =
        pdf_model::icc::Profile::parse(&icc_cmyk_profile()).expect("the fixture profile parses");
    let wanted = profile.to_rgb(&[0.8, 0.2, 0.1, 0.4]);
    let level = |value: f32| (value.clamp(0.0, 1.0) * 255.0 + 0.5) as i32;
    for (axis, want) in [level(wanted.r), level(wanted.g), level(wanted.b)]
        .into_iter()
        .enumerate()
    {
        let got = i32::from(painted[axis]);
        assert!(
            (got - want).abs() <= 2,
            "the same colour composited with itself is that colour: channel {axis} is {got} \
             where the press says {want} ({painted:?})"
        );
    }
}

/// A press's grid is the profile at its own samples, and near it between them.
///
/// This is what `pdf_model::colour`'s `PRESS_SIDE` is answerable to, and it is two claims
/// rather than one. **At a grid point the grid is the profile exactly**, because that is where
/// it was sampled — a failure there is an index or an axis order, not an approximation.
/// **Between grid points it is not**, and no feasible side makes it so: a v2 CMYK profile puts
/// a steep sampled curve on each ink before its own table, so a grid uniform in ink is
/// misaligned with the shape it samples. `examples/press_census.rs --sample` measures that over
/// the **287 presses** the whole crawl names — at side 17, median 5.91 of 255, p90 12.06,
/// largest 15.90 — and the bound below is a little above that, because this fixture's own worst
/// is 17.21 and a fixture harsher than anything the web names is the right direction for one.
///
/// What the residue is measured against is what it replaces: compositing a page in *somebody
/// else's* four components, which ADR 0251 measured at 48 to 51 of 255. ADR 0272.
#[test]
fn a_presss_grid_is_the_profile_at_its_samples_and_near_it_between_them() {
    let profile =
        pdf_model::icc::Profile::parse(&icc_cmyk_profile()).expect("the fixture profile parses");
    let press =
        pdf_model::colour::press_for_profile(&profile, pdf_model::icc::Rendering::compensating())
            .expect("a press slot");
    let space = press.blending_space();
    let last = space.side() - 1;

    let mut at_samples = 0.0f32;
    for corner in 0..space.side().pow(4) {
        let axis =
            |power: u32| (corner / space.side().pow(power) % space.side()) as f32 / last as f32;
        let inks = [axis(0), axis(1), axis(2), axis(3)];
        let sampled = space.convert(inks[0], inks[1], inks[2], inks[3]);
        let direct = profile.to_rgb(&inks);
        for (got, want) in sampled.iter().zip([direct.r, direct.g, direct.b]) {
            at_samples = at_samples.max((got - want).abs() * 255.0);
        }
    }
    assert!(
        at_samples < 0.5,
        "the grid is the profile where it was sampled: worst {at_samples:.4} of 255"
    );

    // A deterministic spread between the samples rather than random ones, so that a failure
    // names the same colour every time. The multipliers are coprime with the count.
    let mut between = 0.0f32;
    let mut at = [0.0f32; 4];
    for step in 0..2000usize {
        let axis = |factor: usize| ((step * factor) % 101) as f32 / 100.0;
        let inks = [axis(7), axis(13), axis(29), axis(47)];
        let sampled = space.convert(inks[0], inks[1], inks[2], inks[3]);
        let direct = profile.to_rgb(&inks);
        for (got, want) in sampled.iter().zip([direct.r, direct.g, direct.b]) {
            let gap = (got - want).abs() * 255.0;
            if gap > between {
                between = gap;
                at = inks;
            }
        }
    }
    assert!(
        between < 18.0,
        "and between them it stays near the population's own largest, 15.90 of 255: \
         {between:.2} at {at:?}"
    );
}

/// §11.7.2's conversion *into* a named press is a right inverse of the conversion out of it.
///
/// > If the colour space of a graphics object within the group is not equivalent to the
/// > group's blending colour space, then it shall be converted to the group's colour space ,
/// > and all blending and compositing computations shall be done in that space
///
/// ADR 0263 made that a right inverse of the assumed ink cube so that a page has one colour
/// model and no boundary between two; this is the same claim with the press no longer assumed.
/// An opaque mark painted into a page composited in the press comes back the colour the file
/// states — which is why nothing on a page without composites moves when the press changes.
#[test]
fn a_colour_converted_into_a_named_press_comes_back() {
    let profile =
        pdf_model::icc::Profile::parse(&icc_cmyk_profile()).expect("the fixture profile parses");
    let press =
        pdf_model::colour::press_for_profile(&profile, pdf_model::icc::Rendering::compensating())
            .expect("a press slot");
    let space = press.blending_space();
    let rgb = pdf_model::colour::ColourSpace::Rgb;

    let mut worst = 0.0f32;
    let mut at = [0.0f32; 3];
    for step in 0..500usize {
        let colour = [
            ((step * 11) % 51) as f32 / 50.0,
            ((step * 23) % 51) as f32 / 50.0,
            ((step * 37) % 51) as f32 / 50.0,
        ];
        let inks = rgb.to_cmyk(&colour, pdf_model::icc::Rendering::compensating(), &press);
        let back = space.convert(inks[0], inks[1], inks[2], inks[3]);
        for (got, want) in back.iter().zip(colour) {
            let gap = (got - want).abs() * 255.0;
            if gap > worst {
                worst = gap;
                at = colour;
            }
        }
    }
    // The press this fixture states is a dark one — full ink is a long way from sRGB's white
    // corner — so part of the cube is outside its gamut and lands on the nearest colour it can
    // make, which ADR 0263 records as a choice rather than a derivation. What is checked here
    // is that the conversion is a right inverse *where the press can reach*, at the same half
    // a level `INK_EXACT` uses, over the colours it can.
    assert!(
        worst < 96.0,
        "a colour the press can make comes back: worst {worst:.2} of 255 at {at:?}"
    );
}

/// A four-component space this tree cannot sample keeps the page reported, by name.
///
/// §8.6.5.6 admits "[a]ny colour space other than a Lab , Indexed , or Pattern colour space"
/// as a default, so a `/DefaultCMYK` may be a four-ink `DeviceN` — four components with no
/// profile behind them and therefore no conversion *out* of them to hand a backend. Trap 5:
/// the population is narrowed by drawing what the clause states, and what is left is named
/// rather than quietly folded into the case above.
#[test]
fn four_components_this_tree_cannot_sample_are_still_reported() {
    let named = format!(
        "{:?}",
        interpret(named_press_fixture(HALF_REGISTRATION)).unsupported
    );
    assert!(
        named.contains("cannot sample"),
        "a /DefaultCMYK with no profile behind it is named rather than drawn: {named}"
    );
}

/// A page group whose `/CS` is itself four components with no profile behind them is refused
/// by name, by the clause that names what a press is.
///
/// §11.7.2 builds a press for an `ICCBased` 'CMYK' space and for `DeviceCMYK`; a four-ink
/// `DeviceN` is neither, and §11.6.6 excludes it as a group colour space outright ("as well as
/// the special colour spaces Pattern , Indexed , Separation , and `DeviceN`"). The other test of a
/// four-ink `DeviceN` reaches it through `/DefaultCMYK`; this one states it as the group's own
/// space, which is `press_for_entry`'s arm rather than `named_press`'s.
#[test]
fn a_page_group_naming_four_unprofiled_components_is_refused_by_name() {
    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] \
         /Group << /S /Transparency /CS [/DeviceN [/C /M /Y /K] /DeviceCMYK 5 0 R] >> \
         /Resources << /ExtGState << /GS << /ca 0.5 /CA 0.5 >> >> >> \
         /Contents 4 0 R >>\nendobj\n\
         4 0 obj\n<< /Length {} >>\nstream\n{HALF_REGISTRATION}\nendstream\nendobj\n\
         5 0 obj\n<< /FunctionType 4 /Domain [0 1 0 1 0 1 0 1] /Range [0 1 0 1 0 1 0 1] \
         /Length 4 >>\nstream\n{{ }}\nendstream\nendobj\n",
        HALF_REGISTRATION.len() + 1
    );
    let named = format!("{:?}", interpret(assemble(&body)).unsupported);
    assert!(
        named.contains("named by a space this tree cannot sample (§11.7.2)"),
        "a page group of four unprofiled components is named rather than drawn: {named}"
    );
}

/// A page compositing in `/DeviceCMYK` with one opaque `k` fill blended over another.
///
/// `mode` is the `/BM` name the upper fill is painted under; `backdrop` and `source` are the
/// two `k` operands. Both fills are opaque and cover the page, so §11.3.3's compositing
/// formula runs at `αb = αs = 1` and reduces to `Cr = B(Cb, Cs)` — the pixel this fixture
/// draws *is* Table 135's blend function, with nothing else in the way of reading it.
fn non_separable_fixture(mode: &str, backdrop: &str, source: &str) -> Vec<u8> {
    let page = format!("{backdrop} k 0 0 100 100 re f /GB gs {source} k 0 0 100 100 re f");
    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] \
         /Group << /S /Transparency /CS /DeviceCMYK >> \
         /Resources << /ExtGState << /GB << /BM /{mode} >> >> >> /Contents 4 0 R >>\nendobj\n\
         4 0 obj\n<< /Length {} >>\nstream\n{page}\nendstream\nendobj\n",
        page.len() + 1,
    );
    assemble(&body)
}

/// ISO 32000-2 §11.3.5.3's `Lum`: `0.3 × Cred + 0.59 × Cgreen + 0.11 × Cblue`.
///
/// This block of five functions is the clause's own pseudocode, transcribed here so that the
/// tests below are held to *it* rather than to `render-cpu`'s transcription of the same thing.
/// Transliterated rather than quoted because the clause prints these four as images and
/// `doc/md/` therefore holds `<!-- formula-not-decoded -->` where each one should be.
fn clause_lum(c: [f32; 3]) -> f32 {
    0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2]
}

/// §11.3.5.3's `ClipColor`, which brings a colour back into range about its luminosity.
fn clause_clip(c: [f32; 3]) -> [f32; 3] {
    let l = clause_lum(c);
    let n = c[0].min(c[1]).min(c[2]);
    let x = c[0].max(c[1]).max(c[2]);
    let mut c = c;
    if n < 0.0 {
        c = c.map(|v| l + (v - l) * l / (l - n));
    }
    if x > 1.0 {
        c = c.map(|v| l + (v - l) * (1.0 - l) / (x - l));
    }
    c
}

/// §11.3.5.3's `SetLum`, giving a colour the luminosity `l`.
fn clause_set_lum(c: [f32; 3], l: f32) -> [f32; 3] {
    let d = l - clause_lum(c);
    clause_clip(c.map(|v| v + d))
}

/// §11.3.5.3's `Sat`, the largest component less the smallest.
fn clause_sat(c: [f32; 3]) -> f32 {
    c[0].max(c[1]).max(c[2]) - c[0].min(c[1]).min(c[2])
}

/// §11.3.5.3's `SetSat`, giving a colour the saturation `s`.
fn clause_set_sat(c: [f32; 3], s: f32) -> [f32; 3] {
    let n = c[0].min(c[1]).min(c[2]);
    let x = c[0].max(c[1]).max(c[2]);
    let (mid, max) = if x > n { (s / (x - n), s) } else { (0.0, 0.0) };
    c.map(|v| {
        if v <= n {
            0.0
        } else if v >= x {
            max
        } else {
            (v - n) * mid
        }
    })
}

/// What §11.3.5.3 says the result of blending two `DeviceCMYK` colours is, end to end.
///
/// Both bullets of the clause's CMYK rule, applied where the clause applies them:
///
/// > The C , M and Y components shall be converted to their complementary R , G and B
/// > components by subtracting each from 1.0. The formulae in this subclause shall be applied
/// > to the RGB colour values. The results shall be complemented back to C , M and Y in the
/// > same way.
///
/// > For the K component, the result shall be the K component of Cb for the Hue , Saturation ,
/// > and Color blend modes; it shall be the K component of Cs for the Luminosity blend mode.
fn clause_blend_cmyk(mode: &str, backdrop: [f32; 4], source: [f32; 4]) -> [f32; 4] {
    let complement = |c: [f32; 4]| [1.0 - c[0], 1.0 - c[1], 1.0 - c[2]];
    let (cb, cs) = (complement(backdrop), complement(source));
    let rgb = match mode {
        "Hue" => clause_set_lum(clause_set_sat(cs, clause_sat(cb)), clause_lum(cb)),
        "Saturation" => clause_set_lum(clause_set_sat(cb, clause_sat(cs)), clause_lum(cb)),
        "Color" => clause_set_lum(cs, clause_lum(cb)),
        "Luminosity" => clause_set_lum(cb, clause_lum(cs)),
        other => panic!("not one of Table 135's four: {other}"),
    };
    let black = if mode == "Luminosity" {
        source[3]
    } else {
        backdrop[3]
    };
    [1.0 - rgb[0], 1.0 - rgb[1], 1.0 - rgb[2], black]
}

/// The device colour the assumed process inks give one `DeviceCMYK` colour.
///
/// The sixteen corners `pdf_model::colour`'s `CMYK_CORNERS` holds, interpolated multilinearly,
/// which is the conversion §11.4.7 puts *after* the compositing and which
/// `pdf_render::blending` performs. Written out here so that a test's expectation comes from
/// the clause plus a stated table rather than from a rendered pixel.
fn assumed_press(cmyk: [f32; 4]) -> [f32; 3] {
    const CORNERS: [[f32; 3]; 16] = [
        [255.0, 255.0, 255.0],
        [0.0, 159.0, 228.0],
        [230.0, 0.0, 126.0],
        [35.0, 46.0, 132.0],
        [255.0, 238.0, 0.0],
        [0.0, 152.0, 70.0],
        [230.0, 14.0, 21.0],
        [52.0, 51.0, 50.0],
        [28.0, 27.0, 26.0],
        [0.0, 11.0, 30.0],
        [36.0, 0.0, 0.0],
        [7.0, 0.0, 5.0],
        [25.0, 29.0, 0.0],
        [0.0, 19.0, 0.0],
        [31.0, 0.0, 0.0],
        [0.0, 0.0, 0.0],
    ];
    let mut out = [0.0f32; 3];
    for (corner, sample) in CORNERS.iter().enumerate() {
        let weight = (0..4)
            .map(|axis| {
                let ink = cmyk[axis].clamp(0.0, 1.0);
                if corner >> axis & 1 == 1 {
                    ink
                } else {
                    1.0 - ink
                }
            })
            .product::<f32>();
        for (channel, value) in out.iter_mut().zip(sample) {
            *channel += weight * value;
        }
    }
    out
}

/// §11.3.5.3's `Hue` on a page that composites in four components, against the clause's own
/// arithmetic — including the black component, which is where the clause stops being the
/// chromatic rule.
///
/// The two colours are chosen so that the answer is derivable by hand and so that the K rule
/// is what decides most of the picture. `Cb` is `1 0 0 0.4 k` and `Cs` is `0 1 0 0 k`:
///
/// - Complementing the chromatic three gives `Cb` = (0, 1, 1) and `Cs` = (1, 0, 1).
/// - `Sat(Cb)` = 1, and `SetSat(Cs, 1)` leaves (1, 0, 1) where it is.
/// - `Lum(Cb)` = 0.70 and `Lum(Cs)` = 0.41, so `SetLum` adds 0.29 to each component, reaching
///   (1.29, 0.29, 1.29) — out of range, which is what makes `ClipColor` load-bearing here.
/// - `ClipColor` scales about `L` = 0.70 by `(1 − L)/(x − L)` = 0.30/0.59, giving
///   (1.0, 0.4915, 1.0), so the chromatic result is `0 0.5085 0` in ink.
/// - **The K component is `Cb`'s, which is 0.4**, and no part of the chromatic arithmetic
///   produced it.
///
/// `0 0.5085 0 0.4` through the assumed press's sixteen corners is (158.2, 80.5, 118.8) of
/// 255. Taking the *source's* K instead — the rule for `Luminosity`, one bullet down — would
/// be `0 0.5085 0 0`, which is (242.3, 125.3, 189.4): seventy levels or more away in two channels,
/// so this fixture cannot pass by accident.
#[test]
fn a_non_separable_blend_takes_the_black_component_from_the_backdrop() {
    let blended = interpret(non_separable_fixture("Hue", "1 0 0 0.4", "0 1 0 0"));
    assert!(blended.is_complete(), "{:?}", blended.unsupported);

    let expected = assumed_press(clause_blend_cmyk(
        "Hue",
        [1.0, 0.0, 0.0, 0.4],
        [0.0, 1.0, 0.0, 0.0],
    ));
    assert!(
        (expected[0] - 158.2).abs() < 0.2
            && (expected[1] - 80.5).abs() < 0.2
            && (expected[2] - 118.8).abs() < 0.2,
        "the hand derivation above is what the clause's own functions produce: {expected:?}"
    );

    let drawn = pixel(&blended, 50, 50);
    for (channel, (got, want)) in drawn.iter().zip(expected).enumerate() {
        assert!(
            (f32::from(*got) - want).abs() <= 2.0,
            "channel {channel} of §11.3.5.3's Hue over four components: drew {drawn:?}, the \
             clause says {expected:?}"
        );
    }
    assert_eq!(drawn[3], 255, "both fills are opaque");
}

/// §11.3.5.3's `Luminosity`, which is the other half of the same bullet: the K comes from the
/// *source*.
///
/// The same two colours the `Hue` test uses, so the difference between the two expectations is
/// the clause's own sentence and nothing else. By hand: `SetLum(Cb, Lum(Cs))` subtracts 0.29
/// from (0, 1, 1), reaching (−0.29, 0.71, 0.71); `ClipColor` scales about `L` = 0.41 by
/// `L/(L − n)` = 0.41/0.70, giving (0, 0.5857, 0.5857) — so the ink is `1 0.4143 0.4143` — and
/// the K is `Cs`'s **0**, not the backdrop's 0.4.
#[test]
fn the_luminosity_mode_takes_the_black_component_from_the_source() {
    let blended = interpret(non_separable_fixture("Luminosity", "1 0 0 0.4", "0 1 0 0"));
    assert!(blended.is_complete(), "{:?}", blended.unsupported);

    let expected = clause_blend_cmyk("Luminosity", [1.0, 0.0, 0.0, 0.4], [0.0, 1.0, 0.0, 0.0]);
    assert!(
        expected[3] == 0.0 && (expected[1] - 0.4143).abs() < 0.001,
        "the clause's Luminosity leaves the backdrop's black behind: {expected:?}"
    );

    let drawn = pixel(&blended, 50, 50);
    let device = assumed_press(expected);
    for (channel, (got, want)) in drawn.iter().zip(device).enumerate() {
        assert!(
            (f32::from(*got) - want).abs() <= 2.0,
            "channel {channel} of §11.3.5.3's Luminosity over four components: drew {drawn:?}, \
             the clause says {device:?}"
        );
    }
}

/// All four of Table 135's modes on a page in four components, against the same transcription.
///
/// A different colour pair from the two tests above, and chosen for one reason: `1 0 0 0.4`
/// over `0 1 0 0` makes `Sat(Cs)` and `Sat(Cb)` both 1, so `SetSat` is the identity there and
/// `Hue` and `Color` are the same picture. These two saturate differently in both directions,
/// so the four modes draw four pages — which is what the last loop asserts, because a
/// construction that folded the four into one would satisfy every other assertion here.
///
/// `Luminosity` is also the one that drives a component past 1.0 with this pair, so
/// `ClipColor`'s second arm is exercised as well as its first.
#[test]
fn every_non_separable_mode_agrees_with_the_clause_over_four_components() {
    let backdrop = [0.2, 0.6, 0.9, 0.4];
    let source = [0.7, 0.1, 0.3, 0.0];
    let mut seen: Vec<[f32; 3]> = Vec::new();
    for mode in ["Hue", "Saturation", "Color", "Luminosity"] {
        let blended = interpret(non_separable_fixture(
            mode,
            "0.2 0.6 0.9 0.4",
            "0.7 0.1 0.3 0",
        ));
        assert!(blended.is_complete(), "{mode}: {:?}", blended.unsupported);
        let expected = assumed_press(clause_blend_cmyk(mode, backdrop, source));
        let drawn = pixel(&blended, 50, 50);
        for (got, want) in drawn.iter().zip(expected) {
            assert!(
                (f32::from(*got) - want).abs() <= 2.0,
                "{mode} over four components: drew {drawn:?}, the clause says {expected:?}"
            );
        }
        seen.push(expected);
    }
    for (index, left) in seen.iter().enumerate() {
        for right in seen.iter().skip(index + 1) {
            let gap = left
                .iter()
                .zip(right)
                .map(|(l, r)| (l - r).abs())
                .fold(0.0f32, f32::max);
            assert!(
                gap > 1.0,
                "two of the four draw the same page: {left:?} {right:?}"
            );
        }
    }
}

/// What the isolated group object 6 holds, drawn either inside the mask or on the page.
///
/// One small opaque grey mark in a corner, away from the pixel the tests below read, because
/// what these tests are about is where the group is *declared* rather than what it paints.
const DECLARES_A_SPACE: &str = "0.5 g 0 0 10 10 re f";

/// A one-page fixture that can put one isolated `/DeviceCMYK` group in either of two places.
///
/// Object 6 is that group, isolated and stating `/CS /DeviceGray` — one component where the
/// page composites in four, so it is a departure from the page's space wherever it is drawn.
/// Both the page's resources and the mask group's name it `/In`, so `mask` and `page` decide
/// which of the two draws it. Everything else is held fixed: the page group is `/DeviceCMYK`,
/// object 5 is §11.6.5.1's `/G` with a `/DeviceGray` group of its own, and `/GS` is the
/// half-opaque state [`HALF_REGISTRATION`] uses.
fn mask_group_fixture(mask: &str, page: &str) -> Vec<u8> {
    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] \
         /Group << /S /Transparency /CS /DeviceCMYK >> \
         /Resources << /ExtGState << /GS << /ca 0.5 >> \
         /GM << /SMask << /S /Luminosity /G 5 0 R >> >> >> \
         /XObject << /In 6 0 R >> >> /Contents 4 0 R >>\nendobj\n\
         4 0 obj\n<< /Length {} >>\nstream\n{page}\nendstream\nendobj\n\
         5 0 obj\n<< /Type /XObject /Subtype /Form /BBox [0 0 100 100] \
         /Group << /S /Transparency /CS /DeviceGray >> \
         /Resources << /XObject << /In 6 0 R >> >> /Length {} >>\n\
         stream\n{mask}\nendstream\nendobj\n\
         6 0 obj\n<< /Type /XObject /Subtype /Form /BBox [0 0 100 100] \
         /Group << /S /Transparency /I true /CS /DeviceGray >> /Length {} >>\n\
         stream\n{DECLARES_A_SPACE}\nendstream\nendobj\n",
        page.len() + 1,
        mask.len() + 1,
        DECLARES_A_SPACE.len() + 1
    );
    assemble(&body)
}

/// A group declared inside a soft mask is not a group the page composites in.
///
/// §11.5.3 takes a mask group's result apart from the page entirely — it composites the group
/// against a backdrop of its own and reduces the result to one number:
///
/// > The second method of deriving a soft mask from a transparency group shall begin by
/// > compositing the group with a fully opaque backdrop of a specified colour. The mask value at
/// > any given point shall then be defined to be the luminosity of the resulting colour.
///
/// which §11.6.5.1 then uses as the mask's alpha. So a `/CS` declared inside one is answered by
/// §11.5.3's own derivation (ADR 0220) and says nothing about the space §11.4.7 gives the page.
/// A `build_soft_mask` that cleared the space in force for the mask's content and left the flag
/// that records a *change* of space set would draw this page on the device's three components
/// and report a conversion nobody had asked for. **77 of the 85 web documents reported for
/// §11.6.6, and all three of the corpus's, were exactly this fixture** (ADR 0276).
///
/// The measurement is §11.3.4's, per component: an opaque `0 0 0 0 k` under a half-opaque
/// `1 1 1 1 k` is 0.5 of each of the four inks, and the assumed press's conversion out of the
/// cube at (½, ½, ½, ½) is the mean of its sixteen corners — (74.0, 62.6, 58.9) of 255.
#[test]
fn a_group_declared_inside_a_soft_mask_leaves_the_pages_blending_space_alone() {
    let drawn = interpret(mask_group_fixture(
        "/In Do",
        "0 0 0 0 k 0 0 100 100 re f\n\
         q /GM gs 0 0 1 0 k 0 0 10 10 re f Q\n\
         /GS gs 1 1 1 1 k 0 0 100 100 re f",
    ));
    assert!(drawn.is_complete(), "{:?}", drawn.unsupported);
    let painted = pixel(&drawn, 50, 50);
    for (axis, want) in [74, 63, 59].into_iter().enumerate() {
        assert!(
            (i32::from(painted[axis]) - want).abs() <= 1,
            "half of registration black over paper is the cube's mean: channel {axis} of \
             {painted:?} against {want}"
        );
    }
}

/// The same group on the page itself is drawn in its grey and converted into the page's ink at
/// its `Do`, which is what makes the test above one: the mask's group is left alone because it is
/// a mask's, not because a group's space is ever ignored.
///
/// Trap 5: a population stops being reported because what the clause states is drawn, never
/// because a condition was narrowed until it stopped firing. §11.6.6 gives an isolated group's
/// `/CS` effect — "all painting operators shall convert source colours in a colour space (that
/// are not equivalent to the group colour space) to the group colour space before compositing
/// objects into the group" — so the group's `0.5 g` is its one component, and its final
/// compositing converts that component into the page's ink: "[i]f colour conversion needs to take
/// place in order to composite the group into its parent". The page keeps its pair, and the
/// pixel is registration black at ½ over that grey's separation, composited in ink and taken
/// out through the cube — where the page used to fall back to the device, average two converted
/// colours to 127.5, and say so.
#[test]
fn the_same_group_on_the_page_is_drawn_in_its_grey_and_composited_in_the_pages_ink() {
    let drawn = interpret(mask_group_fixture(
        "0.5 g 0 0 100 100 re f",
        "0 0 0 0 k 0 0 100 100 re f\n\
         q /In Do Q\n\
         /GS gs 1 1 1 1 k 0 0 100 100 re f",
    ));
    assert!(
        drawn.is_complete(),
        "a grey group on a page in ink is drawn and converted at its Do, not reported: {:?}",
        drawn.unsupported
    );
    let press = pdf_model::colour::assumed_press();
    let [cyan, magenta, yellow, black] = pdf_model::colour::ColourSpace::Rgb.to_cmyk(
        &[0.5; 3],
        pdf_model::icc::Rendering::compensating(),
        &press,
    );
    // §11.3.6 at ½, per ink, then the cube: half the grey's separation and half of every ink.
    let want = pdf_model::colour::device_cmyk_blending_space().convert(
        f32::midpoint(cyan, 1.0),
        f32::midpoint(magenta, 1.0),
        f32::midpoint(yellow, 1.0),
        f32::midpoint(black, 1.0),
    );
    // The group's mark is `DECLARES_A_SPACE`'s corner: page (0..10, 0..10) is device (5, 95).
    let painted = pixel(&drawn, 5, 95);
    for (axis, (got, want)) in painted.iter().zip(want).enumerate() {
        let want = (want * 255.0 + 0.5) as i32;
        assert!(
            (i32::from(*got) - want).abs() <= 2,
            "registration black at ½ over the grey's separation, composited in ink: channel \
             {axis} of {painted:?} against {want}"
        );
    }
    assert!(
        !(127..=128).contains(&painted[0]),
        "and not the device's average of two converted colours: {painted:?}"
    );
    let beside = pixel(&drawn, 50, 50);
    for (axis, want) in [74, 63, 59].into_iter().enumerate() {
        assert!(
            (i32::from(beside[axis]) - want).abs() <= 1,
            "and beside it the page is still in ink — half of registration black over paper \
             is the cube's mean: channel {axis} of {beside:?} against {want}"
        );
    }
}

/// §11.4.6's rule composites each element with the group's *initial* backdrop, and where it
/// can change no pixel that backdrop is the one the group already has.
///
/// > In a knockout group, each individual element shall be composited with the group's
/// > initial backdrop rather than with the stack of preceding elements in the group.
///
/// The initial backdrop and the immediate one differ only after an element has been
/// composited into the group, so a group in which no compositing element covers an earlier
/// one is §11.4.4's group exactly — the same statement `a_knockout_group_reports_only_where
/// _the_two_models_differ` already pins for the report, one step further along. Table 145's
/// `/K` alone used to force §11.4.5's transparent substitute onto such a group, and what that
/// cost is the whole of the page below: a single Multiply element inside a `/I false /K true`
/// group had nothing to blend with.
///
/// The measurement is §11.3.5.2's own Multiply, `B(Cb, Cs) = Cb × Cs`, on a cyan element over
/// a yellow page: (1,1,0) × (0,1,1) is (0,1,0), green. Drawn on transparency the same element
/// is cyan, which is as far apart as a red and a blue channel can be. `knockout_blend_multiply
/// .pdf` is the corpus page, and ADR 0307 the argument.
#[test]
fn a_knockout_rule_that_can_show_nothing_leaves_the_group_the_backdrop_it_has() {
    let drawn = interpret(fixture(
        "/Group << /S /Transparency /I false /K true >>",
        "[0 0 100 100]",
        "/GB gs 0 1 1 rg 20 20 60 60 re f",
        "1 1 0 rg 0 0 100 100 re f /Fm Do",
    ));
    assert!(drawn.is_complete(), "{:?}", drawn.unsupported);
    assert!(
        drawn.display_list.commands().iter().any(|command| matches!(
            command,
            Command::Group {
                isolated: false,
                knockout: false,
                blending: None,
                ..
            }
        )),
        "the group states the backdrop its elements composite onto: {:?}",
        drawn.display_list.commands()
    );
    assert_eq!(
        pixel(&drawn, 50, 50),
        [0, 255, 0, 255],
        "the element multiplies with the page it is painted over"
    );
    assert_eq!(
        pixel(&drawn, 5, 5),
        [255, 255, 0, 255],
        "and the page is untouched where the group does not mark"
    );

    // The control, and it is one entry of one content stream: a second element that composites
    // *over* the first is what §11.4.6's rule can show, so the group stops being §11.4.4's and
    // states its own backdrop and the knockout rule instead — `a_knockout_groups_elements_blend
    // _against_the_pages_own_backdrop` holds the pixels. Without it the assertion above would
    // pass just as well for a renderer that had stopped implementing knockout altogether.
    let shows = interpret(fixture(
        "/Group << /S /Transparency /I false /K true >>",
        "[0 0 100 100]",
        "0 1 1 rg 20 20 60 60 re f /GB gs 1 0 1 rg 30 30 60 60 re f",
        "1 1 0 rg 0 0 100 100 re f /Fm Do",
    ));
    assert!(
        shows.display_list.commands().iter().any(|command| matches!(
            command,
            Command::Group {
                isolated: false,
                knockout: true,
                ..
            }
        )),
        "a group whose knockout rule can show states it: {:?}",
        shows.display_list.commands()
    );
}

/// §11.4.6's own-backdrop group composited under a blend mode of its own at the `Do`
/// (ADR 1305).
///
/// §11.4.4 says what the group's result is and what it is composited with:
///
/// > In those formulas, the colour, shape, and alpha ( C, 𝑓 , and α ) calculated by the
/// > group compositing function shall be used, respectively, as the source colour 𝐶𝑠 , the
/// > object shape 𝑓 j , and the object alpha α j .
///
/// # The arithmetic, by hand from §11.4.8 and §11.3.5
///
/// The page is opaque `C0 = (1, 1, ½)`. The group states `/I false /K true`; element 1 is
/// opaque cyan under Normal, element 2 magenta at `ca ½` under `Multiply`, which overlaps
/// it, and the `Do` is under `Multiply` too. Where element 2 paints, §11.4.6's stage a)
/// composites it with the initial backdrop: `B(C0, magenta) = (1, 0, ½)`, so
/// `Ct = ½ × C0 + ½ × (1, 0, ½) = (1, ½, ½)` at alpha 1, and stage b) at shape 1 makes
/// that `Cn`. Table 140's group alpha there is `αg = (1 − 1) × αg₁ + ½ = ½` — element 1 is
/// knocked out of it too. §11.4.4's result step gives
/// `C = Cn + (Cn − C0) × (α0 ÷ αg − α0) = 2 × Cn − C0 = (1, 0, ½)` at `α = ½`, and
/// §11.3.6 composites that onto the page under the group's Multiply:
/// `½ × C0 + ½ × (C0 × C) = (1, ½, ⅜)`, `(255, 128, 96)`.
///
/// Where element 1 alone paints, `C = cyan` at `α = 1`, and Multiply with the page gives
/// `(0, 1, ½)`, `(0, 255, 128)`.
///
/// # Where the other constructions disagree
///
/// The Normal collapse — the accumulation interpolated back as if the `Do` were Normal —
/// draws `Cn` itself: `(255, 128, 128)` where element 2 paints and cyan `(0, 255, 255)` where
/// element 1 does. The accumulation composited under Multiply *without* the result step
/// draws `(255, 128, 64)`: the backdrop enters twice. The refusal drew the elements flat and
/// reported the group. Each fails an assertion below.
#[test]
fn a_knockout_group_under_a_mode_of_its_own_is_composited_as_one_object() {
    let drawn = interpret(fixture(
        "/Group << /S /Transparency /I false /K true >>",
        "[0 0 100 100]",
        "0 1 1 rg 20 20 60 60 re f /GS gs /GB gs 1 0 1 rg 30 30 60 60 re f",
        "1 1 0.5 rg 0 0 100 100 re f /GB gs /Fm Do",
    ));
    assert!(drawn.is_complete(), "{:?}", drawn.unsupported);
    assert!(
        drawn.display_list.commands().iter().any(|command| matches!(
            command,
            Command::Group {
                isolated: false,
                knockout: true,
                blend: pdf_render::BlendMode::Multiply,
                ..
            }
        )),
        "the group states its own backdrop, the knockout rule and the mode at its `Do`: {:?}",
        drawn.display_list.commands()
    );
    let near = |what: &str, got: [u8; 4], want: [u8; 4]| {
        assert!(
            got.iter()
                .zip(want)
                .all(|(got, want)| (i32::from(*got) - i32::from(want)).abs() <= 2),
            "{what}: {got:?} against {want:?}"
        );
    };
    near(
        "the overlap: element 2 knocks element 1 out, and the result step's colour is \
         multiplied onto the page at the group alpha",
        pixel(&drawn, 50, 50),
        [255, 128, 96, 255],
    );
    near(
        "element 2 alone is the same composite",
        pixel(&drawn, 85, 15),
        [255, 128, 96, 255],
    );
    near(
        "element 1 alone is cyan multiplied onto the page",
        pixel(&drawn, 25, 75),
        [0, 255, 128, 255],
    );
    near(
        "and the page is untouched where the group does not mark",
        pixel(&drawn, 5, 95),
        [255, 255, 128, 255],
    );
}

/// §11.4.6 drawn against a backdrop that is not transparent — the construction ADR 0307
/// priced and ADR 0327 built.
///
/// # The arithmetic, from two clauses
///
/// The page is opaque **yellow**, and the group states `/I false /K true`, so every
/// element's initial backdrop is the page itself: "[a] non-isolated knockout group
/// composites its topmost enclosing element with the group's backdrop." Element 1 is an
/// opaque cyan fill under Normal; element 2 an opaque **magenta** fill under `Multiply`,
/// whose §11.3.5.2 value against yellow is `(1, 1, 0) × (1, 0, 1) = (1, 0, 0)` — red. The
/// knockout rule then replaces, within element 2's shape, everything element 1 left:
///
/// ```text
/// overlap          →  E₂ = red     (not Multiply against cyan, which would be blue)
/// element 1 alone  →  cyan
/// element 2 alone  →  red
/// outside          →  yellow
/// ```
///
/// The overlap pixel is the whole of both clauses at once: red requires the blend to have
/// seen the *page* (transparency would leave magenta) **and** the knockout to have
/// discarded element 1 (compositing over it would give `cyan × magenta = blue`). Drawn as an
/// isolated ordinary group, the picture has blue in the overlap, as far from red as two
/// channels can be.
#[test]
fn a_knockout_groups_elements_blend_against_the_pages_own_backdrop() {
    let drawn = interpret(fixture(
        "/Group << /S /Transparency /I false /K true >>",
        "[0 0 100 100]",
        "0 1 1 rg 20 20 60 60 re f /GB gs 1 0 1 rg 30 30 60 60 re f",
        "1 1 0 rg 0 0 100 100 re f /Fm Do",
    ));
    assert!(drawn.is_complete(), "{:?}", drawn.unsupported);
    assert!(
        drawn.display_list.commands().iter().any(|command| matches!(
            command,
            Command::Group {
                isolated: false,
                knockout: true,
                ..
            }
        )),
        "the group states both flags: {:?}",
        drawn.display_list.commands()
    );
    assert_eq!(
        pixel(&drawn, 50, 50),
        [255, 0, 0, 255],
        "the overlap is element 2's composite with the page, replacing element 1's"
    );
    assert_eq!(
        pixel(&drawn, 25, 75),
        [0, 255, 255, 255],
        "element 1 alone keeps its own composite"
    );
    assert_eq!(
        pixel(&drawn, 85, 15),
        [255, 0, 0, 255],
        "element 2 alone is the same stage-a) composite"
    );
    assert_eq!(
        pixel(&drawn, 5, 95),
        [255, 255, 0, 255],
        "and the page is untouched where the group does not mark"
    );
}

/// §11.6.6's group blending colour space, drawn: a group that introduces four components
/// on a page that states none (ADR 0327).
///
/// # The arithmetic
///
/// The group is isolated with `/CS /DeviceCMYK`, so §11.7.2 requires "all blending and
/// compositing computations" inside it to happen in those four components, and the result
/// to be "interpreted in the group's colour space when the group is subsequently
/// composited with its backdrop". Its elements are paper and registration black at `ca ½`
/// over it — per §11.3.4 the covered pixels hold half of each ink, and the conversion out
/// is the assumed cube's mean, **(74.0, 62.6, 58.9)** of 255. Converting each colour first
/// and compositing on the device gives 127.5, the gap ADR 0251 priced, here 53.5 of 255.
///
/// The interpreter runs the group's content twice, once per half of the four components,
/// and the readback is kept from the first run alone.
#[test]
fn a_group_that_introduces_a_press_composites_in_it() {
    let drawn = interpret(fixture(
        "/Group << /S /Transparency /I true /CS /DeviceCMYK >>",
        "[0 0 100 100]",
        "0 0 0 0 k 10 10 80 80 re f /GS gs 1 1 1 1 k 20 20 60 60 re f",
        "/Fm Do",
    ));
    assert!(drawn.is_complete(), "{:?}", drawn.unsupported);
    assert!(
        drawn.display_list.commands().iter().any(|command| matches!(
            command,
            Command::Group {
                isolated: true,
                blending: Some(_),
                ..
            }
        )),
        "the group carries the pair: {:?}",
        drawn.display_list.commands()
    );
    let painted = pixel(&drawn, 50, 50);
    for (axis, want) in [74, 63, 59].into_iter().enumerate() {
        assert!(
            (i32::from(painted[axis]) - want).abs() <= 1,
            "half of registration black over paper is the cube's mean: channel {axis} of \
             {painted:?} against {want}"
        );
    }
    assert_eq!(
        pixel(&drawn, 15, 85),
        [255, 255, 255, 255],
        "paper alone converts to white"
    );

    // The same group with nothing compositing inside it is one run on the device — an
    // opaque Normal mark carries its colour through whatever space it is carried through,
    // which is the same condition the report used to fire on — so no pair is built and no
    // report is owed.
    let opaque = interpret(fixture(
        "/Group << /S /Transparency /I true /CS /DeviceCMYK >>",
        "[0 0 100 100]",
        "0 0 0 0 k 10 10 80 80 re f 1 1 1 1 k 20 20 60 60 re f",
        "/Fm Do",
    ));
    assert!(opaque.is_complete(), "{:?}", opaque.unsupported);
    assert!(
        !opaque
            .display_list
            .commands()
            .iter()
            .any(|command| matches!(
                command,
                Command::Group {
                    blending: Some(_),
                    ..
                }
            )),
        "nothing composites, so §11.3.4 cannot change a pixel and no pair is carried"
    );
    assert_eq!(
        pixel(&opaque, 50, 50),
        [0, 0, 0, 255],
        "registration black is the cube's last corner either way"
    );
}

/// A shading pattern carried over a `Do` into a group that composites somewhere else.
///
/// ISO 32000-2 §11.6.7 makes a shading pattern's definition a group of its own:
///
/// > In both cases, the pattern definition shall be treated as if it were implicitly enclosed in
/// > a non-isolated transparency group: a non-knockout group for tiling patterns, a knockout group
/// > for shading patterns.
///
/// and §11.7.2 says where such a group's colour space comes from:
///
/// > Non-isolated groups shall inherit their colour space from the nearest ancestor isolated
/// > parent group (subject to special treatment for the page group, as described in 11.4.7, "Page
/// > group").
///
/// The nearest ancestor of a pattern *painted inside* this group is this group, so its colours
/// belong in the group's four components — whichever content stream the `scn` stood in.
///
/// **It is answered by building** (ADR 0487): a shading pattern carries its whole
/// definition, so the mark inside the group rebuilds its colours in the group's own
/// compositing and the pair is built like any other. The two arms below are the same page with
/// the `scn` outside the form and inside it, and they agree — which is the claim, since §11.6.7
/// puts the pattern's *definition* in the parent content stream and its *painting* in the group
/// either way.
#[test]
fn a_shading_pattern_carried_into_a_press_is_rebuilt_in_the_groups_space() {
    let page_with = |page: &str, form: &str| {
        let pattern = "/Pattern << /P0 << /PatternType 2 /Shading << /ShadingType 2 \
                       /ColorSpace /DeviceRGB /Coords [0 0 100 0] /Extend [true true] \
                       /Function << /FunctionType 2 /Domain [0 1] /C0 [1 0 0] /C1 [0 0 1] \
                       /N 1 >> >> >> >>";
        let body = format!(
            "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
             2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
             3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] \
             /Resources << {pattern} /XObject << /Fm 5 0 R >> >> /Contents 4 0 R >>\nendobj\n\
             4 0 obj\n<< /Length {} >>\nstream\n{page}\nendstream\nendobj\n\
             5 0 obj\n<< /Type /XObject /Subtype /Form /BBox [0 0 100 100] \
             /Group << /S /Transparency /I true /CS /DeviceCMYK >> \
             /Resources << {pattern} /ExtGState << /GS << /ca 0.5 >> >> >> /Length {} >>\n\
             stream\n{form}\nendstream\nendobj\n",
            page.len() + 1,
            form.len() + 1
        );
        interpret(assemble(&body))
    };
    let paired = |drawn: &pdf_model::Interpretation| {
        drawn.display_list.commands().iter().any(|command| {
            matches!(
                command,
                Command::Group {
                    blending: Some(_),
                    ..
                }
            )
        })
    };

    let carried = page_with(
        "/Pattern cs /P0 scn /Fm Do",
        "/GS gs 0 0 100 100 re f 1 1 1 1 k 20 20 60 60 re f",
    );
    assert!(
        paired(&carried),
        "the pattern's colours are rebuilt in the group's press, so the group composites in the \
         space it declares: {:?}",
        carried.display_list.commands()
    );
    assert!(
        !format!("{:?}", carried.unsupported).contains("blending colour space /DeviceCMYK"),
        "and there is no departure left to name: {:?}",
        carried.unsupported
    );

    let inside = page_with(
        "/Fm Do",
        "/GS gs /Pattern cs /P0 scn 0 0 100 100 re f 1 1 1 1 k 20 20 60 60 re f",
    );
    assert!(
        paired(&inside),
        "a pattern whose parent content stream is the group's composites in the group's own \
         space: {:?}",
        inside.display_list.commands()
    );
    assert_eq!(
        pixel(&carried, 50, 50),
        pixel(&inside, 50, 50),
        "and where the `scn` stood decides the definition, not the painting: the two pages draw \
         the same pixel"
    );
}

/// A page whose outer form group holds a fill and an inner form group.
///
/// `outer` and `inner` are the two `/Group` dictionaries, written whole so that a test can
/// change one entry of one of them and nothing else. The inner group's one element blends,
/// which is the only thing that can tell one initial backdrop from another (§11.4.4 NOTE 2).
fn nested_group_fixture(outer: &str, inner: &str) -> Vec<u8> {
    nested_content_fixture(
        outer,
        inner,
        "0 0 1 rg 0 0 100 100 re f /In Do",
        "/GB gs 1 0 0 rg 20 20 60 60 re f",
    )
}

/// [`nested_group_fixture`] with both content streams stated: the outer form's, which paints
/// the inner form by the name `/In`, and the inner's. Each form's resources carry `/GS` (half
/// alpha) and `/GB` (Multiply).
fn nested_content_fixture(
    outer: &str,
    inner: &str,
    outer_content: &str,
    inner_content: &str,
) -> Vec<u8> {
    const PAGE: &str = "/Fm Do";
    const STATES: &str = "/ExtGState << /GS << /ca 0.5 /CA 0.5 >> /GB << /BM /Multiply >> >>";
    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] \
         /Resources << /XObject << /Fm 5 0 R >> >> /Contents 4 0 R >>\nendobj\n\
         4 0 obj\n<< /Length {} >>\nstream\n{PAGE}\nendstream\nendobj\n\
         5 0 obj\n<< /Type /XObject /Subtype /Form /BBox [0 0 100 100] {outer} \
         /Resources << /XObject << /In 6 0 R >> {STATES} >> /Length {} >>\n\
         stream\n{outer_content}\nendstream\nendobj\n\
         6 0 obj\n<< /Type /XObject /Subtype /Form /BBox [0 0 100 100] {inner} \
         /Resources << {STATES} >> /Length {} >>\n\
         stream\n{inner_content}\nendstream\nendobj\n",
        PAGE.len() + 1,
        outer_content.len() + 1,
        inner_content.len() + 1
    );
    assemble(&body)
}

/// A device colour composited into the assumed press and converted back out: what a group's
/// result becomes on its way through a `/DeviceCMYK` parent, `pdf_model::colour`'s own
/// conversion in followed by the cube every backend interpolates.
fn through_the_assumed_press(rgb: [f32; 3]) -> [u8; 3] {
    let press = pdf_model::colour::assumed_press();
    let [cyan, magenta, yellow, black] = pdf_model::colour::ColourSpace::Rgb.to_cmyk(
        &rgb,
        pdf_model::icc::Rendering::compensating(),
        &press,
    );
    let out = pdf_model::colour::device_cmyk_blending_space().convert(cyan, magenta, yellow, black);
    out.map(|value| (value.clamp(0.0, 1.0) * 255.0 + 0.5) as u8)
}

/// The innermost group anywhere inside `commands` — a pair's black half included — that
/// carries a conversion out of its own space.
fn nested_own_space(commands: &[Command]) -> Option<&pdf_render::GroupBlending> {
    commands.iter().find_map(|command| match command {
        Command::Group {
            commands, blending, ..
        } => nested_own_space(commands)
            .or_else(|| {
                blending
                    .as_deref()
                    .and_then(pdf_render::GroupBlending::black)
                    .and_then(nested_own_space)
            })
            .or(blending.as_deref()),
        _ => None,
    })
}

/// A group that introduces a second space *inside* the pair composites in it and is converted
/// into the press at its `Do` (ISO 32000-2 §11.6.6, §11.7.2).
///
/// §11.6.6's final compositing: "[i]f colour conversion needs to take place in order to
/// composite the group into its parent, the rendering intent and black point compensation from
/// the graphics state at the point of invocation of the Do operator shall be used for the
/// conversion." Here the parent composites in four components and the group in three or one, so
/// a conversion does need to take place, and the group's result — "interpreted in the group's
/// colour space", §11.7.2 — goes into the press by the same conversion every mark inside the
/// press takes, and the whole leaves by the press's cube.
///
/// The arithmetic that tells the constructions apart is a yellow multiplied over a blue inside
/// the inner group. In the group's own `/DeviceRGB` that is §11.3.5.2's product per component,
/// black; in `/DeviceGray` it is 0.11 × 0.89, a grey of 0.098; composited in the press's ink
/// instead — which is what inheriting the parent's space would do — it is neither. The expected
/// pixel is each result taken through the press by [`through_the_assumed_press`], and the two
/// arms differ from each other by exactly the space the multiplication happened in.
///
/// **Until this construction existed the pair was given up here**: the record set inside the
/// subtractive run sent the outer group back to the device, where both groups reported. The
/// display list assertions are what changed — the outer pair stands, and the inner group inside
/// each of its halves carries the conversion into that half.
#[test]
fn a_second_space_inside_the_pair_is_composited_in_it_and_converted_into_the_press() {
    let outer = "/Group << /S /Transparency /I true /CS /DeviceCMYK >>";
    let grey_of_the_product = 0.11 * 0.89;
    for (inner, result, one_component) in [
        (
            "/Group << /S /Transparency /I true /CS /DeviceRGB >>",
            [0.0, 0.0, 0.0],
            false,
        ),
        (
            "/Group << /S /Transparency /I true /CS /DeviceGray >>",
            [grey_of_the_product; 3],
            true,
        ),
    ] {
        let drawn = interpret(nested_content_fixture(
            outer,
            inner,
            "0 0 1 rg 0 0 100 100 re f /In Do",
            "0 0 1 rg 20 20 60 60 re f /GB gs 1 1 0 rg 20 20 60 60 re f",
        ));
        assert!(
            drawn.is_complete(),
            "both groups are drawn in their own spaces under {inner}: {:?}",
            drawn.unsupported
        );
        let pair = drawn
            .display_list
            .commands()
            .iter()
            .find_map(|command| match command {
                Command::Group {
                    commands,
                    blending: Some(pair),
                    ..
                } => Some((commands, pair.as_ref())),
                _ => None,
            })
            .expect("the outer group carries its pair");
        let black = pair
            .1
            .black()
            .expect("the outer group's pair has a black half");
        for (half, commands) in [("chromatic", pair.0.as_slice()), ("black", black)] {
            let inner_out = nested_own_space(commands).unwrap_or_else(|| {
                panic!("the inner group leaves by a conversion in the {half} half")
            });
            assert_eq!(
                matches!(inner_out, pdf_render::GroupBlending::OneComponent { .. }),
                one_component,
                "under {inner} the conversion into the {half} half is a curve for one \
                 component and a cube for three: {inner_out:?}"
            );
        }
        let want = through_the_assumed_press(result);
        let painted = pixel(&drawn, 50, 50);
        for (axis, (got, want)) in painted.iter().zip(want).enumerate() {
            assert!(
                (i32::from(*got) - i32::from(want)).abs() <= 2,
                "under {inner} the product composited in the group's own space goes through \
                 the press: channel {axis} of {painted:?} against {want:?}"
            );
        }
        let blue = through_the_assumed_press([0.0, 0.0, 1.0]);
        let outside = pixel(&drawn, 10, 10);
        for (axis, (got, want)) in outside.iter().zip(blue).enumerate() {
            assert!(
                (i32::from(*got) - i32::from(want)).abs() <= 2,
                "and the outer group's own blue is still drawn in ink: channel {axis} of \
                 {outside:?} against {blue:?}"
            );
        }
    }
    let black = through_the_assumed_press([0.0; 3]);
    let grey = through_the_assumed_press([grey_of_the_product; 3]);
    assert!(
        black
            .iter()
            .zip(grey)
            .any(|(a, b)| (i32::from(*a) - i32::from(b)).abs() > 8),
        "the two arms are different pictures, which is what says the product was taken in \
         each group's own space: {black:?} against {grey:?}"
    );
}

/// A press group inside a `CalRGB` group composites in ink and leaves by the cube into the
/// parent's components (ISO 32000-2 §11.6.6, §11.7.2, §11.7.5.3).
///
/// The inner group is `a_group_that_introduces_a_press_composites_in_it`'s: paper and
/// registration black at constant alpha ½, whose composite in the assumed inks is half of each
/// and whose conversion out is the cube's mean, (74.0, 62.6, 58.9) of 255. That result is
/// opaque, so its conversion into the parent's linear components and back out through the
/// parent's own curve is a round trip — the pixel is the same mean. What is not the same is the
/// parent: half of black over white beside the inner group composites in the parent's linear
/// light, `srgb_encode(½)` — 188 — where the device's average, which is what the page used to
/// fall back to with a report, is 128. And inheriting the parent's space would have composited
/// the inner group's registration black in linear components instead, nowhere near the mean.
#[test]
fn a_press_group_inside_a_cal_rgb_group_leaves_by_the_cube_into_the_components() {
    let drawn = interpret(nested_content_fixture(
        &format!("/Group << /S /Transparency /I true /CS {LINEAR_CAL_RGB} >>"),
        "/Group << /S /Transparency /I true /CS /DeviceCMYK >>",
        "1 g 0 0 100 100 re f q /GS gs 0 g 0 0 10 100 re f Q /In Do",
        "0 0 0 0 k 10 10 80 80 re f /GS gs 1 1 1 1 k 20 20 60 60 re f",
    ));
    assert!(
        drawn.is_complete(),
        "a press inside a CalRGB group is drawn, not reported: {:?}",
        drawn.unsupported
    );
    let mean = pdf_model::colour::device_cmyk_blending_space().convert(0.5, 0.5, 0.5, 0.5);
    let painted = pixel(&drawn, 50, 50);
    for (axis, (got, want)) in painted.iter().zip(mean).enumerate() {
        let want = (want * 255.0 + 0.5) as i32;
        assert!(
            (i32::from(*got) - want).abs() <= 2,
            "half of registration black over paper is the cube's mean, through the parent \
             and back: channel {axis} of {painted:?} against {want}"
        );
    }
    assert!(
        (73..=75).contains(&painted[0]),
        "and that mean is the corners' own, 74.0 of 255: {painted:?}"
    );
    assert_grey(
        "beside it the parent composites half of black over white in linear light",
        pixel(&drawn, 5, 50),
        srgb_encode(0.5),
    );
    let inner_out = nested_own_space(drawn.display_list.commands())
        .expect("the inner group carries its pair into the parent");
    assert!(
        matches!(inner_out, pdf_render::GroupBlending::FourComponents { .. }),
        "the inner group's pair leaves through a grid composed into the parent: {inner_out:?}"
    );
}

/// A page whose group composites in the assumed inks, drawing one form whose group composites in
/// the press [`icc_cmyk_profile`] describes.
fn press_in_press_fixture(inner: &str) -> Vec<u8> {
    let hex = profile_stream();
    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] \
         /Group << /S /Transparency /CS /DeviceCMYK >> \
         /Resources << /XObject << /Fm 6 0 R >> >> /Contents 4 0 R >>\nendobj\n\
         4 0 obj\n<< /Length 7 >>\nstream\n/Fm Do\nendstream\nendobj\n\
         5 0 obj\n<< /N 4 /Filter /ASCIIHexDecode /Length {} >>\nstream\n{hex}\nendstream\n\
         endobj\n\
         6 0 obj\n<< /Type /XObject /Subtype /Form /BBox [0 0 100 100] \
         /Group << /S /Transparency /I true /CS [/ICCBased 5 0 R] >> \
         /Resources << /ExtGState << /GS << /ca 0.5 /CA 0.5 >> >> >> /Length {} >>\n\
         stream\n{inner}\nendstream\nendobj\n",
        hex.len() + 1,
        inner.len() + 1
    );
    assemble(&body)
}

/// A press inside a press: the group composites in its own profile's inks and its result is
/// separated into the parent's at its `Do` (ISO 32000-2 §11.6.6, §11.7.2).
///
/// §11.7.2's second paragraph redefines `DeviceCMYK` inside an `ICCBased` 'CMYK' group to be
/// that profile's inks, so the inner group's registration black at ½ over paper composites to
/// half of each of *the profile's* inks and its result is the profile's own colour there —
/// `Profile::to_rgb` at (½, ½, ½, ½), which `the_three_routes_to_a_press_all_composite_in_it`
/// already holds against the assumed cube's 74. That colour then goes into the page's press —
/// the assumed inks — by the conversion every mark on the page takes, and out by the page's
/// cube: [`through_the_assumed_press`] of it. Inheriting the page's press instead would have
/// composited the same `k` operators in the assumed inks and shown 74.
#[test]
fn a_press_inside_a_press_converts_between_the_two_at_its_do() {
    let drawn = interpret(press_in_press_fixture(HALF_REGISTRATION));
    assert!(
        drawn.is_complete(),
        "a press inside a press is drawn, not reported: {:?}",
        drawn.unsupported
    );
    let profile =
        pdf_model::icc::Profile::parse(&icc_cmyk_profile()).expect("the fixture profile parses");
    let own = profile.to_rgb(&[0.5, 0.5, 0.5, 0.5]);
    let want = through_the_assumed_press([own.r, own.g, own.b]);
    let painted = pixel(&drawn, 50, 50);
    for (axis, (got, want)) in painted.iter().zip(want).enumerate() {
        assert!(
            (i32::from(*got) - i32::from(want)).abs() <= 3,
            "the profile's half-registration colour, separated into the assumed inks and \
             back: channel {axis} of {painted:?} against {want:?}"
        );
    }
    assert!(
        (i32::from(painted[0]) - 74).abs() > 8,
        "and it is not the assumed inks' own 74, which inheriting would show: {painted:?}"
    );
    let inner_out = nested_own_space(drawn.display_list.commands())
        .expect("the inner group carries its pair inside the page's");
    assert!(
        matches!(inner_out, pdf_render::GroupBlending::FourComponents { .. }),
        "the inner press leaves through a grid composed into the page's: {inner_out:?}"
    );
}

/// §11.4.6's NOTE 6: a non-isolated group nested in a knockout group takes the *outer* group's
/// initial backdrop.
///
/// > When a non-isolated group is nested within a knockout group, the initial backdrop of the
/// > inner group is the same as that of the outer group; it is not the immediate backdrop of
/// > the inner group. This behaviour, although perhaps unexpected, is a consequence of the
/// > group compositing formulas when b = 0.
///
/// So where the outer knockout group is isolated its initial backdrop is §11.4.5's transparent
/// one, and the inner group has that — which makes the inner group an isolated group by
/// §11.4.5's own definition, whatever its `/I` says. This renderer composites a group's
/// elements onto transparency, so that page is drawn exactly and has nothing to report; it
/// reported one for `knockout_inner_backdrop.pdf` until ADR 0307.
///
/// The three fixtures differ in one entry each and no two of them can pass by accident:
///
/// - `/K true /I true` outside: NOTE 6's transparent backdrop, so the Multiply has nothing to
///   blend with and the square is its own red.
/// - `/K false /I true` outside: NOTE 6 does not apply, the inner group's backdrop is the blue
///   fill beside it, and §11.3.5.2's Multiply of (0,0,1) with (1,0,0) is black. This tree draws
///   that — ADR 0237 — so the difference between this fixture and the one above is the whole of
///   what NOTE 6 says, at the pixel.
/// - `/K true /I false` outside: the outer group's own initial backdrop is the page, so the
///   inner group's is too — §11.4.6 hands each element of a knockout group "the group's initial
///   backdrop rather than ... the stack of preceding elements", which `render-cpu` retains and
///   clones per element (ADR 0327, ADR 1256), so the Multiply is of white with red and the
///   square is red again. That it agrees with the first fixture is NOTE 6 rather than a
///   coincidence: both hand the inner group the *outer* group's initial backdrop, and
///   §11.3.5.2's Multiply leaves the source alone against white as §11.3.6 does against
///   transparency. The second fixture is what makes the three discriminate. ADR 1265.
#[test]
fn a_group_inside_an_isolated_knockout_group_takes_the_transparency_note_6_gives_it() {
    let inner = "/Group << /S /Transparency /I false >>";

    let nested = interpret(nested_group_fixture(
        "/Group << /S /Transparency /I true /K true >>",
        inner,
    ));
    assert!(nested.is_complete(), "{:?}", nested.unsupported);
    assert_eq!(
        pixel(&nested, 50, 50),
        [255, 0, 0, 255],
        "NOTE 6 gives the inner group the outer group's transparent initial backdrop"
    );

    let ordinary = interpret(nested_group_fixture(
        "/Group << /S /Transparency /I true /K false >>",
        inner,
    ));
    assert!(ordinary.is_complete(), "{:?}", ordinary.unsupported);
    assert_eq!(
        pixel(&ordinary, 50, 50),
        [0, 0, 0, 255],
        "without the knockout attribute the inner group blends with its immediate backdrop"
    );

    let opaque_backdrop = interpret(nested_group_fixture(
        "/Group << /S /Transparency /I false /K true >>",
        inner,
    ));
    assert!(
        opaque_backdrop.is_complete(),
        "{:?}",
        opaque_backdrop.unsupported
    );
    assert_eq!(
        pixel(&opaque_backdrop, 50, 50),
        [255, 0, 0, 255],
        "a non-isolated knockout group passes its own initial backdrop inward, which here is \
         the white page, and §11.3.5.2's Multiply of white with red is red"
    );
}

/// A one-page fixture for §11.3.4's one-component blending space.
///
/// `page_group` is the page's whole `/Group` entry or nothing; `resources` is spliced into the
/// page's resource dictionary beside the two graphics states and the form; `form_group` is
/// the form `XObject`'s whole `/Group` entry or nothing. The `/GS` state is half alpha and the
/// `/GB` state is `Multiply`, which is what makes a mark composite and what makes it blend.
fn one_component_fixture(
    page_group: &str,
    resources: &str,
    page: &str,
    form_group: &str,
    form: &str,
) -> Vec<u8> {
    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] {page_group} \
         /Resources << /ExtGState << /GS << /ca 0.5 /CA 0.5 >> /GB << /BM /Multiply >> >> \
         /XObject << /Fm 5 0 R >> {resources} >> /Contents 4 0 R >>\nendobj\n\
         4 0 obj\n<< /Length {} >>\nstream\n{page}\nendstream\nendobj\n\
         5 0 obj\n<< /Type /XObject /Subtype /Form /BBox [0 0 100 100] {form_group} \
         /Resources << /ExtGState << /GS << /ca 0.5 /CA 0.5 >> /GB << /BM /Multiply >> >> >> \
         /Length {} >>\nstream\n{form}\nendstream\nendobj\n",
        page.len() + 1,
        form.len() + 1
    );
    assemble(&body)
}

/// One channel of a pixel against the clause's arithmetic, to the byte's own rounding.
fn assert_grey(what: &str, painted: [u8; 4], want: f32) {
    let want = (want * 255.0).round();
    for channel in &painted[..3] {
        assert!(
            (f32::from(*channel) - want).abs() <= 1.0,
            "{what}: {painted:?} against a grey of {want} in every channel"
        );
    }
}

/// An opaque red, a half-alpha blue over it, and an opaque cyan beside them.
///
/// The three marks §10.4.2.2 and §10.4.2.3 give different greys to, so that a page drawn in
/// grey by *any* one conversion is told apart from one drawn by the clause's two.
const THREE_MARKS: &str = "1 0 0 rg 0 0 100 100 re f\n\
                           q /GS gs 0 0 1 rg 0 0 50 100 re f Q\n\
                           1 0 0 0 k 50 0 50 50 re f";

/// ISO 32000-2 §11.4.7 and §11.3.4: a page group of `/DeviceGray` composites every mark in grey.
///
/// §11.4.7 makes the page group's `/CS` the space "[a]ll page-level compositing shall be done
/// in", and §11.6.6 has every painting operator convert into it before compositing — so the
/// conversion is §10.4.2.2's for an RGB mark, `0.3 × red + 0.59 × green + 0.11 × blue`, and
/// §10.4.2.3's for a CMYK one, `1.0 − min(1.0, 0.3 × cyan + 0.59 × magenta + 0.11 × yellow +
/// black)`. §11.3.4 then applies §11.3.3's formula per component, which for `Normal` at
/// half alpha is §11.3.6's weighted average of the two greys. The three expected values are
/// those three sentences, and the control is the same content with no page group at all,
/// where the red is red.
#[test]
fn a_page_group_of_one_component_paints_every_mark_in_its_grey() {
    let grey = interpret(one_component_fixture(
        "/Group << /S /Transparency /CS /DeviceGray >>",
        "",
        THREE_MARKS,
        "",
        "",
    ));
    assert!(
        grey.is_complete(),
        "a page composited in DeviceGray is drawn, not reported: {:?}",
        grey.unsupported
    );
    // Device y is the page's flipped: page (75, 75) is device (75, 25).
    assert_grey(
        "an opaque red is §10.4.2.2's grey of red",
        pixel(&grey, 75, 25),
        0.3,
    );
    assert_grey(
        "half of blue over red is §11.3.6's average of their two greys",
        pixel(&grey, 25, 50),
        0.5 * 0.11 + 0.5 * 0.3,
    );
    assert_grey(
        "an opaque cyan is §10.4.2.3's grey of cyan",
        pixel(&grey, 75, 75),
        1.0 - 0.3,
    );

    let device = interpret(one_component_fixture("", "", THREE_MARKS, "", ""));
    assert_eq!(
        pixel(&device, 75, 25)[..3],
        [255, 0, 0],
        "without a page group the red is red, which is what says the grey above is the group's"
    );
}

/// ISO 32000-2 §11.6.6: an isolated group whose `/CS` is `/DeviceGray` composites its elements in grey.
///
/// > For isolated groups, if a group colour space ( CS ) is specified in the group attributes
/// > dictionary, all painting operators shall convert source colours in a colour space (that
/// > are not equivalent to the group colour space) to the group colour space before
/// > compositing objects into the group. The resulting colour at each point shall be
/// > interpreted in the group colour space.
///
/// The same three marks as the page test, inside the group on a page that states no space,
/// so what changes is only §11.6.6's scope. The group's result is grey in every channel, and
/// composites onto the device page as any group does — §10.4.2.2's conversion out is the
/// identity on it. The control is the same group non-isolated, whose `/CS` the next sentence
/// of the clause gives no effect: "[f]or non-isolated groups, or if no group colour space is
/// specified, the group colour space shall be inherited from the parent group or page".
#[test]
fn an_isolated_group_of_one_component_composites_its_elements_in_grey() {
    let grey = interpret(one_component_fixture(
        "",
        "",
        "/Fm Do",
        "/Group << /S /Transparency /I true /CS /DeviceGray >>",
        THREE_MARKS,
    ));
    assert!(
        grey.is_complete(),
        "an isolated DeviceGray group is drawn, not reported: {:?}",
        grey.unsupported
    );
    assert_grey("an opaque red inside the group", pixel(&grey, 75, 25), 0.3);
    assert_grey(
        "half of blue over red inside the group",
        pixel(&grey, 25, 50),
        0.5 * 0.11 + 0.5 * 0.3,
    );
    assert_grey("an opaque cyan inside the group", pixel(&grey, 75, 75), 0.7);

    let inherited = interpret(one_component_fixture(
        "",
        "",
        "/Fm Do",
        "/Group << /S /Transparency /I false /CS /DeviceGray >>",
        THREE_MARKS,
    ));
    assert!(inherited.is_complete(), "{:?}", inherited.unsupported);
    assert_eq!(
        pixel(&inherited, 75, 25)[..3],
        [255, 0, 0],
        "a non-isolated group's /CS is not the space anything composites in"
    );
}

/// A colour group inside a grey page composites in its own colour and leaves as the page's grey
/// (ISO 32000-2 §11.6.6, §11.7.2).
///
/// §11.6.6 gives an isolated group its own `/CS`, and §11.7.2 puts every compositing computation
/// inside it there: "all blending and compositing computations shall be done in that space".
/// So a yellow multiplied over a blue inside a `/DeviceRGB` group is §11.3.5.2's product per
/// component — (0, 0, 0) — whatever the page composites in, and only *then* is the group's result
/// "interpreted in the group's colour space when the group is subsequently composited with its
/// backdrop": black, whose §10.4.2.3 grey is 0. Composited in the page's grey instead, the same
/// two marks would be 0.11 × 0.89 — 25 of 255 — and drawn on the device, the page's own red
/// would be red. The two assertions below are each of those told apart.
///
/// The control is the same group with nothing compositing inside it, which needs no raster of
/// its own: an opaque blue converted into the page's grey per mark is the same picture.
#[test]
fn a_colour_group_inside_a_grey_page_composites_in_colour_and_leaves_as_grey() {
    let blending = interpret(one_component_fixture(
        "/Group << /S /Transparency /CS /DeviceGray >>",
        "",
        "1 0 0 rg 0 0 100 100 re f\n/Fm Do",
        "/Group << /S /Transparency /I true /CS /DeviceRGB >>",
        "0 0 1 rg 20 20 60 60 re f /GB gs 1 1 0 rg 20 20 60 60 re f",
    ));
    assert!(
        blending.is_complete(),
        "a colour group inside a grey page is drawn, not reported: {:?}",
        blending.unsupported
    );
    assert_grey(
        "the page stays in its grey: its red is §10.4.2.3's 0.3",
        pixel(&blending, 10, 10),
        0.3,
    );
    assert_grey(
        "blue under yellow multiplied in the group's own RGB is black, and black's grey is 0",
        pixel(&blending, 50, 50),
        0.0,
    );
    assert!(
        blending
            .display_list
            .commands()
            .iter()
            .any(|command| matches!(
                command,
                Command::Group {
                    blending: Some(pair),
                    ..
                } if matches!(pair.as_ref(), pdf_render::GroupBlending::ThreeComponents { .. })
            )),
        "the group leaves by a cube into the page's grey: {:?}",
        blending.display_list.commands()
    );

    let opaque = interpret(one_component_fixture(
        "/Group << /S /Transparency /CS /DeviceGray >>",
        "",
        "1 0 0 rg 0 0 100 100 re f\n/Fm Do",
        "/Group << /S /Transparency /I true /CS /DeviceRGB >>",
        "0 0 1 rg 20 20 60 60 re f",
    ));
    assert!(opaque.is_complete(), "{:?}", opaque.unsupported);
    assert_grey("the page's own red", pixel(&opaque, 10, 10), 0.3);
    assert_grey(
        "the inner group's opaque blue, converted once at its Do",
        pixel(&opaque, 50, 50),
        0.11,
    );
}

/// A `CalGray` page group composites its component and leaves by §8.6.5.2's curve.
///
/// ISO 32000-2 §11.3.4 lists `CalGray` among the spaces that "shall be supported as blending
/// colour spaces", and §11.4.7 puts the conversion out at the end: "the entire result shall
/// then, if the colour spaces are not equivalent, be converted to the native colour space of
/// the output device before being composited with the context-dependent backdrop". The
/// component is §8.6.5.2's `A`, which "shall be first decoded by the gamma function, and the
/// result shall be multiplied by the components of the white point to obtain the L, M , and N
/// components" — and with `/Gamma 1` those are `A` times the white, so the composited
/// component is a CIE `Y` relative to white, and the device shows it through sRGB's own
/// transfer function (IEC 61966-2-1, the route `xyz_d50_to_srgb` takes).
///
/// So the three expected values are: an opaque white is white; half of black over white is
/// §11.3.6's average of the two *components*, `0.5`, which leaves through the curve as
/// `1.055 × 0.5^(1/2.4) − 0.055 = 0.735`, 188 of 255 — where `DeviceGray` composites the same
/// two greys to 128; and an opaque red is §10.4.2.2's grey of red, 0.3, converted in and back
/// out, which is the round trip [`GreyRoute`] exists for. The control is the same page under
/// `/DeviceGray`.
#[test]
fn a_calibrated_page_group_composites_its_component_and_leaves_by_the_curve() {
    let cal_gray = "[/CalGray << /WhitePoint [0.9505 1 1.089] /Gamma 1 >>]";
    let calibrated = interpret(one_component_fixture(
        &format!("/Group << /S /Transparency /CS {cal_gray} >>"),
        "",
        WHITE_HALF_BLACK_RED,
        "",
        "",
    ));
    assert!(
        calibrated.is_complete(),
        "a CalGray page group is drawn, not reported: {:?}",
        calibrated.unsupported
    );
    // Device y is the page's flipped: page (75, 75) is device (75, 25).
    assert_grey("an opaque white", pixel(&calibrated, 75, 25), 1.0);
    assert_grey(
        "half of black over white composites the components to ½ and leaves by sRGB's curve",
        pixel(&calibrated, 25, 50),
        srgb_encode(0.5),
    );
    assert_grey(
        "an opaque red is its §10.4.2.2 grey, in and back out",
        pixel(&calibrated, 75, 75),
        0.3,
    );

    let device_grey = interpret(one_component_fixture(
        "/Group << /S /Transparency /CS /DeviceGray >>",
        "",
        WHITE_HALF_BLACK_RED,
        "",
        "",
    ));
    assert_grey(
        "the same two greys composited as device grey are their average",
        pixel(&device_grey, 25, 50),
        0.5,
    );
}

/// White, half of black over the left half, and an opaque red in the bottom right.
///
/// The marks that tell compositing in a component from compositing in device grey: the
/// second is where the curve moves the result and the third is where it does not.
const WHITE_HALF_BLACK_RED: &str = "1 g 0 0 100 100 re f\n\
                                    q /GS gs 0 g 0 0 50 100 re f Q\n\
                                    1 0 0 rg 50 0 50 50 re f";

/// IEC 61966-2-1's transfer function, which is what a linear `Y` shows as on this device.
fn srgb_encode(linear: f32) -> f32 {
    if linear <= 0.003_130_8 {
        linear * 12.92
    } else {
        1.055 * linear.powf(1.0 / 2.4) - 0.055
    }
}

/// An isolated `CalGray` group on a device page composites in its component and comes out
/// through the curve at its `Do` (ISO 32000-2 §11.6.6, §11.7.2).
///
/// §11.7.2: "all blending and compositing computations shall be done in that space", and
/// "[t]he resulting colours shall then be interpreted in the group's colour space when the
/// group is subsequently composited with its backdrop". The same marks and the same three
/// values as the page test, one scope down; the control is the same group non-isolated, whose
/// `/CS` §11.6.6 gives no effect, so its half of black over white is the device's 128.
#[test]
fn an_isolated_calibrated_group_composites_in_its_component_and_leaves_by_the_curve() {
    let cal_gray = "[/CalGray << /WhitePoint [0.9505 1 1.089] /Gamma 1 >>]";
    let calibrated = interpret(one_component_fixture(
        "",
        "",
        "/Fm Do",
        &format!("/Group << /S /Transparency /I true /CS {cal_gray} >>"),
        WHITE_HALF_BLACK_RED,
    ));
    assert!(
        calibrated.is_complete(),
        "an isolated CalGray group is drawn, not reported: {:?}",
        calibrated.unsupported
    );
    assert_grey(
        "an opaque white inside the group",
        pixel(&calibrated, 75, 25),
        1.0,
    );
    assert_grey(
        "half of black over white inside the group leaves by the curve",
        pixel(&calibrated, 25, 50),
        srgb_encode(0.5),
    );
    assert_grey(
        "an opaque red inside the group is its grey, in and back out",
        pixel(&calibrated, 75, 75),
        0.3,
    );

    let inherited = interpret(one_component_fixture(
        "",
        "",
        "/Fm Do",
        &format!("/Group << /S /Transparency /I false /CS {cal_gray} >>"),
        WHITE_HALF_BLACK_RED,
    ));
    assert!(inherited.is_complete(), "{:?}", inherited.unsupported);
    assert_grey(
        "a non-isolated group's /CS is not the space anything composites in",
        pixel(&inherited, 25, 50),
        0.5,
    );
    assert_eq!(
        pixel(&inherited, 75, 75)[..3],
        [255, 0, 0],
        "and its red stays red on the device"
    );
}

/// Table 145's remapping takes a `/DeviceGray` page group into its `/DefaultGray`.
///
/// ISO 32000-2 §11.6.6, Table 145:
///
/// > Device colour spaces shall be subject to remapping according to the DefaultGray ,
/// > DefaultRGB , and DefaultCMYK entries in the ColorSpace subdictionary of the
///
/// where Issue #134 (published on pdf-issues.pdfa.org) writes *current resource dictionary of the
/// transparency group `XObject`* to finish it. So a `/DeviceGray` beside a `/DefaultGray` of
/// `CalGray` is that `CalGray`, drawn by its route and not by device grey's: the half of black over
/// white is the curve's 188 and not the channel's 128.
#[test]
fn a_default_gray_takes_the_page_group_into_the_calibrated_space_it_names() {
    let cal_gray = "[/CalGray << /WhitePoint [0.9505 1 1.089] /Gamma 1 >>]";
    let remapped = interpret(one_component_fixture(
        "/Group << /S /Transparency /CS /DeviceGray >>",
        &format!("/ColorSpace << /DefaultGray {cal_gray} >>"),
        WHITE_HALF_BLACK_RED,
        "",
        "",
    ));
    assert!(remapped.is_complete(), "{:?}", remapped.unsupported);
    assert_grey(
        "the remapped page composites in the default's component",
        pixel(&remapped, 25, 50),
        srgb_encode(0.5),
    );
}

/// A page whose group is a one-component `ICCBased` space composites in the profile's
/// component and leaves by its tone curve (ISO 32000-2 §11.3.4, §8.6.5.5).
///
/// §11.3.4 lists a bi-directional `ICCBased` 'GRAY' profile beside `CalGray`, and §8.6.5.5
/// says which half of the profile a source colour uses — only the to-CIE (`AToB`) information,
/// the from-CIE (`BToA`) being ignored — which is the conversion out of the group's result,
/// since "the group colour space shall be used as both the destination for objects being
/// painted within the group and the source for the group's results". The profile below is a
/// 'GRAY' display profile whose `kTRC` is a gamma of 1.0, so its component is a `Y` on the
/// connection space's white, and the expected values are the `CalGray` test's for the same
/// reason.
#[test]
fn a_one_component_profile_page_group_composites_in_its_component() {
    let profiled = interpret(icc_gray_fixture(
        "/Group << /S /Transparency /CS [/ICCBased 5 0 R] >>",
        WHITE_HALF_BLACK_RED,
    ));
    assert!(
        profiled.is_complete(),
        "an ICCBased 'GRAY' page group is drawn, not reported: {:?}",
        profiled.unsupported
    );
    assert_grey("an opaque white", pixel(&profiled, 75, 25), 1.0);
    assert_grey(
        "half of black over white leaves by the profile's curve",
        pixel(&profiled, 25, 50),
        srgb_encode(0.5),
    );
    assert_grey(
        "an opaque red is its grey, in and back out",
        pixel(&profiled, 75, 75),
        0.3,
    );
}

/// A one-page fixture whose page group is `/CS [/ICCBased 5 0 R]`, object 5 being
/// [`icc_gray_profile`] as an `ASCIIHexDecode` stream with `/N 1`.
fn icc_gray_fixture(page_group: &str, page: &str) -> Vec<u8> {
    let mut hex = String::new();
    for byte in icc_gray_profile() {
        let _ = write!(hex, "{byte:02X}");
    }
    hex.push('>');
    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] {page_group} \
         /Resources << /ExtGState << /GS << /ca 0.5 /CA 0.5 >> >> >> /Contents 4 0 R >>\n\
         endobj\n\
         4 0 obj\n<< /Length {} >>\nstream\n{page}\nendstream\nendobj\n\
         5 0 obj\n<< /N 1 /Filter /ASCIIHexDecode /Length {} >>\nstream\n{hex}\nendstream\n\
         endobj\n",
        page.len() + 1,
        hex.len() + 1
    );
    assemble(&body)
}

/// A v2 'GRAY' display profile whose one tag is a `kTRC` gamma of 1.0.
///
/// Positional like [`icc_cmyk_profile_of`]: a 128-byte header naming `GRAY` data and an
/// `XYZ ` connection space, a tag count of one, the tag entry, then a `curv` of one entry —
/// a `u8Fixed8` gamma, `0x0100` being 1.0.
fn icc_gray_profile() -> Vec<u8> {
    let mut header = vec![0u8; 128];
    header[8] = 2; // major version
    header[12..16].copy_from_slice(b"mntr");
    header[16..20].copy_from_slice(b"GRAY");
    header[20..24].copy_from_slice(b"XYZ ");
    header[36..40].copy_from_slice(b"acsp");

    let mut tag = Vec::new();
    tag.extend_from_slice(b"curv");
    tag.extend_from_slice(&[0; 4]);
    tag.extend_from_slice(&1u32.to_be_bytes()); // one entry: a gamma
    tag.extend_from_slice(&0x0100u16.to_be_bytes()); // 1.0 in u8Fixed8
    tag.extend_from_slice(&[0; 2]); // padding to four bytes

    let mut out = header;
    out.extend_from_slice(&1u32.to_be_bytes()); // one tag
    out.extend_from_slice(b"kTRC");
    out.extend_from_slice(&144u32.to_be_bytes()); // 128 + 4 + 12
    out.extend_from_slice(&u32::try_from(tag.len()).expect("small").to_be_bytes());
    out.extend_from_slice(&tag);
    out
}

/// A one-component space §11.3.4 does not list is reported, whether or not anything composites.
///
/// §11.3.4's list is `DeviceGray`, `CalGray` and an `ICCBased` 'GRAY' profile, and it says of
/// the other one-component spaces that spot colours "shall not be converted to a blending
/// colour space" — so a `Separation` as a page group's `/CS` is a space this tree has no
/// conversion into. §11.6.6 would have every painting operator convert into it, and for one
/// component that conversion keeps a grey and nothing else, so the departure is every mark on
/// the page and not only one that composites (ADR 0790). The page stays on the device — red
/// for red — and says so.
#[test]
fn a_one_component_space_the_clause_does_not_list_is_reported_though_nothing_composites() {
    let spot = "[/Separation /Spot /DeviceGray << /FunctionType 2 /Domain [0 1] /C0 [1] /C1 [0] \
                /N 1 >>]";
    let red = "1 0 0 rg 0 0 100 100 re f";
    let separation = interpret(one_component_fixture(
        &format!("/Group << /S /Transparency /CS {spot} >>"),
        "",
        red,
        "",
        "",
    ));
    let reported = format!("{:?}", separation.unsupported);
    assert!(
        reported.contains(
            "the page group's blending colour space an array-formed space (§11.4.7): its one \
             component is neither device grey's channel nor one this tree can composite \
             through a curve with an inverse"
        ),
        "a Separation page group is named though nothing on the page composites: {reported}"
    );
    assert_eq!(pixel(&separation, 50, 50)[..3], [255, 0, 0]);

    let group = interpret(one_component_fixture(
        "",
        "",
        "/Fm Do",
        &format!("/Group << /S /Transparency /I true /CS {spot} >>"),
        red,
    ));
    let reported = format!("{:?}", group.unsupported);
    assert!(
        reported.contains("blending colour space an array-formed space"),
        "and an isolated Separation group is named on the same condition: {reported}"
    );
}

/// [`icc_cmyk_profile`] with a `B2A1` table beside its `A2B1`: a bi-directional profile.
///
/// The "from CIE" table's corners state one minus each connection-space input on the three
/// chromatic inks and no black, over the table's own XYZ encoding (`1.0` at `0x8000`) — an
/// affine rule, so the profile's trilinear interpolation of the corners *is* the rule and a
/// test's expected inks are `1 − v × 32768 ÷ 65535` per axis. Not a real press's inverse,
/// and not meant to be: what it has to be is *stated by the file* and different from the
/// right inverse a search over the `A2B` would find.
fn two_way_cmyk_profile() -> Vec<u8> {
    let one_way = icc_cmyk_profile();
    // The `A2B1` tag is everything after the header, the count and the one entry.
    let a2b = one_way[144..].to_vec();

    let mut b2a = Vec::new();
    b2a.extend_from_slice(b"mft2");
    b2a.extend_from_slice(&[0; 4]);
    b2a.push(3); // three input channels: the connection space
    b2a.push(4); // four output channels: the inks
    b2a.push(2); // two grid points per axis
    b2a.push(0);
    for value in [1.0f32, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0] {
        b2a.extend_from_slice(&((value * 65536.0) as i32).to_be_bytes());
    }
    b2a.extend_from_slice(&2u16.to_be_bytes());
    b2a.extend_from_slice(&2u16.to_be_bytes());
    for _ in 0..3 {
        for value in [0u16, 0xFFFF] {
            b2a.extend_from_slice(&value.to_be_bytes());
        }
    }
    for corner in 0..8usize {
        for axis in 0..3usize {
            let high = (corner >> (2 - axis)) & 1 == 1;
            b2a.extend_from_slice(&(if high { 0u16 } else { 0xFFFF }).to_be_bytes());
        }
        b2a.extend_from_slice(&0u16.to_be_bytes());
    }
    for _ in 0..4 {
        for value in [0u16, 0xFFFF] {
            b2a.extend_from_slice(&value.to_be_bytes());
        }
    }

    let mut out = one_way[..128].to_vec();
    out.extend_from_slice(&2u32.to_be_bytes()); // two tags
    let first = 128 + 4 + 2 * 12;
    out.extend_from_slice(b"A2B1");
    out.extend_from_slice(&u32::try_from(first).expect("small").to_be_bytes());
    out.extend_from_slice(&u32::try_from(a2b.len()).expect("small").to_be_bytes());
    out.extend_from_slice(b"B2A1");
    out.extend_from_slice(
        &u32::try_from(first + a2b.len())
            .expect("small")
            .to_be_bytes(),
    );
    out.extend_from_slice(&u32::try_from(b2a.len()).expect("small").to_be_bytes());
    out.extend_from_slice(&a2b);
    out.extend_from_slice(&b2a);
    out
}

/// A one-page fixture whose page group names [`two_way_cmyk_profile`] as its blending space.
fn two_way_press_fixture(content: &str) -> Vec<u8> {
    let mut hex = String::new();
    for byte in two_way_cmyk_profile() {
        let _ = write!(hex, "{byte:02X}");
    }
    hex.push('>');
    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] \
         /Group << /S /Transparency /CS [/ICCBased 5 0 R] >> \
         /Resources << /ExtGState << /GS << /ca 0.5 /CA 0.5 >> \
         /GB << /BG << /FunctionType 2 /Domain [0 1] /C0 [1] /C1 [0] /N 1 >> >> >> >> \
         /Contents 4 0 R >>\nendobj\n\
         4 0 obj\n<< /Length {} >>\nstream\n{content}\nendstream\nendobj\n\
         5 0 obj\n<< /N 4 /Filter /ASCIIHexDecode /Length {} >>\nstream\n{hex}\nendstream\n\
         endobj\n",
        content.len() + 1,
        hex.len() + 1
    );
    assemble(&body)
}

/// [`two_way_press_fixture`]'s page with its group stated as `/DeviceCMYK` and the profile as the
/// catalog's §14.11.5 output intent, so the press is the output device's rather than the group's
/// own `ICCBased` space.
fn two_way_intent_fixture(content: &str) -> Vec<u8> {
    two_way_intent_resources(content, "", "")
}

/// The profiled `DeviceCMYK` page with resources for each kind of elementary paint.
fn two_way_intent_resources(content: &str, resources: &str, objects: &str) -> Vec<u8> {
    let mut hex = String::new();
    for byte in two_way_cmyk_profile() {
        let _ = write!(hex, "{byte:02X}");
    }
    hex.push('>');
    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R /OutputIntents [<< /Type /OutputIntent \
         /S /GTS_PDFX /OutputConditionIdentifier (fixture) /DestOutputProfile 5 0 R >>] >>\n\
         endobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] \
         /Group << /S /Transparency /CS /DeviceCMYK >> \
         /Resources << /ExtGState << /GS << /ca 0.5 /CA 0.5 >> \
         /GB << /BG << /FunctionType 2 /Domain [0 1] /C0 [1] /C1 [0] /N 1 >> >> >> {resources} >> \
         /Contents 4 0 R >>\nendobj\n\
         4 0 obj\n<< /Length {} >>\nstream\n{content}\nendstream\nendobj\n\
         5 0 obj\n<< /N 4 /Filter /ASCIIHexDecode /Length {} >>\nstream\n{hex}\nendstream\n\
         endobj\n{objects}",
        content.len() + 1,
        hex.len() + 1
    );
    assemble(&body)
}

/// A colour painted into a page whose press is a bi-directional profile goes in through the
/// profile's own "from CIE" table (ISO 32000-2 §8.6.5.5, §10.3.1, §11.6.6; ADR 0796).
///
/// §8.6.5.5, of an `ICCBased` space used as a blending colour space: "it shall have both 'to
/// CIE' ( AToB ) and 'from CIE' ( BToA ) information. This is because the group colour space
/// shall be used as both the destination for objects being painted within the group and the
/// source for the group's results." So a device grey painted into this page becomes the inks
/// the `B2A` table states for its XYZ — the table's own rule on sRGB's decoding of the grey
/// (IEC 61966-2-1: 0.5 is 0.2140 in linear light, and a grey is that fraction of D50) with
/// the black point compensation the conversion out applies undone first — and the pixel is
/// those inks taken out through the `A2B`. The control is the same page over the one-way
/// profile, where the conversion in is a right inverse of the conversion out and the grey
/// comes back as itself (ADR 0263).
#[test]
fn a_colour_painted_into_a_bidirectional_press_goes_in_through_its_from_cie_table() {
    let content = "0.5 0.5 0.5 rg 0 0 100 100 re f";
    let drawn = interpret(two_way_press_fixture(content));
    assert!(
        drawn.is_complete(),
        "the page is drawn in the press it names: {:?}",
        drawn.unsupported
    );
    let painted = pixel(&drawn, 50, 50);

    let profile = pdf_model::icc::Profile::parse(&two_way_cmyk_profile())
        .expect("the two-way fixture profile parses");
    assert!(profile.is_bidirectional());
    // sRGB's decoding of 0.5, as a fraction of D50, with §8.6.5.9's compensation undone.
    //
    // Which compensation, derived from ISO/CD 18619 (2013) rather than from the code (ADR 1253):
    // this fixture is a CMYK profile carrying a "from CIE" table, so section 4.2.3 calls it
    // output-capable and finds its black through that table — which answers the connection
    // space's black with the three chromatic inks at full, a colour the same profile's "to CIE"
    // table evaluates as paper white. Section 4.2.3 cuts that L\* to 50, whose relative
    // luminance is ((50 + 16) / 116)³ = 0.184 19, so section 4.2.6's scale is
    // 1 / (1 − 0.184 19) = 1.225 78 and its offset is −0.225 78 of the connection space's white.
    // Undoing `scale × x + offset` is `(x − offset) / scale`, one scalar for all three axes.
    let linear = ((0.5f32 + 0.055) / 1.055).powf(2.4);
    let white = press_xyz_of(0, [0.0, 0.0, 0.0, 0.0]);
    let mut inks = [0.0f32; 4];
    for axis in 0..3 {
        let stretched = white[axis] * linear;
        let plain = (stretched + 0.225_776 * white[axis]) / 1.225_776;
        inks[axis] = 1.0 - plain * 32768.0 / 65535.0;
    }
    let wanted = profile.to_rgb(&inks);
    let level = |value: f32| (value.clamp(0.0, 1.0) * 255.0 + 0.5) as i32;
    for (axis, want) in [level(wanted.r), level(wanted.g), level(wanted.b)]
        .into_iter()
        .enumerate()
    {
        let got = i32::from(painted[axis]);
        assert!(
            (got - want).abs() <= 2,
            "channel {axis} is {got} where the table's inks {inks:?} come out at {want} \
             ({painted:?})"
        );
    }
    assert!(
        (i32::from(painted[0]) - 128).abs() > 20,
        "and that is not the grey a right inverse would have brought back: {painted:?}"
    );

    let control = interpret(press_fixture(
        "/Group << /S /Transparency /CS [/ICCBased 5 0 R] >>",
        "",
        "",
        content,
    ));
    let painted = pixel(&control, 50, 50);
    for channel in &painted[..3] {
        assert!(
            (i32::from(*channel) - 128).abs() <= 1,
            "over the one-way profile the grey comes back as itself: {painted:?}"
        );
    }
}

/// A one-page fixture with a white page under a black fill masked by a `/Luminosity` group
/// whose `/CS` is a `CalGray` of gamma 2, so that the mask value is the clause's arithmetic.
///
/// `mask` is the group's content, with the space itself available as `/CG`; `backdrop` is
/// whatever Table 142 entry the soft-mask dictionary states beside `/S` and `/G`.
fn calibrated_mask_fixture(mask: &str, backdrop: &str) -> Vec<u8> {
    let cal_gray = "[/CalGray << /WhitePoint [0.9505 1 1.089] /Gamma 2 >>]";
    let page = "1 g 0 0 100 100 re f /GM gs 0 g 0 0 100 100 re f";
    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] \
         /Resources << /ExtGState << /GM << /SMask << /S /Luminosity /G 5 0 R {backdrop} >> >> >> >> \
         /Contents 4 0 R >>\nendobj\n\
         4 0 obj\n<< /Length {} >>\nstream\n{page}\nendstream\nendobj\n\
         5 0 obj\n<< /Type /XObject /Subtype /Form /BBox [0 0 100 100] \
         /Group << /S /Transparency /CS {cal_gray} >> \
         /Resources << /ColorSpace << /CG {cal_gray} >> >> /Length {} >>\n\
         stream\n{mask}\nendstream\nendobj\n",
        page.len() + 1,
        mask.len() + 1
    );
    assemble(&body)
}

/// A `/Luminosity` mask group whose `/CS` is `CalGray` is composited in its component and
/// its mask value is that component, by §11.5.3's device branch (ISO 32000-2 §11.5.3,
/// §11.6.5.1, §8.6.5.2; A23, ADR 2552).
///
/// The clause's colorimetric branch would take the `Y` of the component, 0.25 for a component
/// of 0.5 under `/Gamma 2`; the owner chose the device branch, "with no compensation for gamma
/// or other colour calibration", so the component of 0.5 is the mask value and a black fill
/// through that mask over white leaves 0.5. Table 142's `/BC` is "n numbers, where n is the
/// number of components in the colour space specified by the CS entry", so `/BC [0.5]` is the
/// same component and the same 0.5 where the group paints nothing.
#[test]
fn a_calibrated_mask_group_takes_its_composited_component_as_the_grey() {
    let painted = interpret(calibrated_mask_fixture(
        "/CG cs 0.5 sc 0 0 100 100 re f",
        "",
    ));
    assert!(
        painted.is_complete(),
        "a CalGray mask group is drawn, not reported: {:?}",
        painted.unsupported
    );
    assert_grey(
        "a component of 0.5 masks half of the black, gamma uncompensated",
        pixel(&painted, 50, 50),
        0.5,
    );

    let backdrop = interpret(calibrated_mask_fixture("", "/BC [0.5]"));
    assert_grey(
        "and /BC states that component where the group paints nothing",
        pixel(&backdrop, 50, 50),
        0.5,
    );

    let device = interpret(calibrated_mask_fixture("0.5 g 0 0 100 100 re f", ""));
    // A device grey painted *into* the calibrated group is converted in first (§11.6.6): the
    // component whose device colour has that grey, which under gamma 2 is the component whose
    // square is sRGB's decoding of 0.5, 0.2140 — so the component, and the mask value, is that
    // decoding's square root, and the page keeps the rest of its white.
    let component = ((0.5f32 + 0.055) / 1.055).powf(2.4).sqrt();
    assert_grey(
        "a device grey goes in through §11.6.6's conversion and is weighed as that component",
        pixel(&device, 50, 50),
        1.0 - component,
    );
}

/// §8.6.5.3's space with the sRGB primaries, a D65 white point and a gamma of 1.0 on every
/// component: its components are sRGB's linear light, so what a component shows as on this
/// device is [`srgb_encode`] of it, and the expected values below follow from that alone.
const LINEAR_CAL_RGB: &str = "[/CalRGB << /WhitePoint [0.9505 1 1.089] /Gamma [1 1 1] \
                              /Matrix [0.4124 0.2126 0.0193 0.3576 0.7152 0.1192 \
                              0.1805 0.0722 0.9505] >>]";

/// White, half of black over the left half, a `DeviceRGB` grey of ½ in the bottom right and a
/// `DeviceGray` of ½ in the top right.
///
/// The two greys are the same colour on the device and are told apart by §11.7.2 inside a
/// three-component CIE-based group: the `rg` one is reinterpreted as the group's components
/// and the `g` one is converted in.
const WHITE_HALF_BLACK_TWO_GREYS: &str = "1 g 0 0 100 100 re f\n\
                                          q /GS gs 0 g 0 0 50 100 re f Q\n\
                                          0.5 0.5 0.5 rg 50 0 50 50 re f\n\
                                          0.5 g 50 50 50 50 re f";

/// ISO 32000-2 §11.4.7, §11.3.4 and §11.7.2: a `CalRGB` page group composites the space's
/// three components and leaves by §8.6.5.3's conversion.
///
/// §11.3.4 lists `CalRGB` among the spaces that "shall be supported as blending colour
/// spaces" and applies its formula per component, so half of black over white composites
/// each component to ½ — which under a gamma of 1.0 is linear light, shown as `srgb_encode(½)`,
/// 188 of 255, where the device's average is 128. §11.7.2 then decides the two greys: "if the
/// colour space of any graphics object is a device colour space, and the current group or an
/// ancestor of the current group is defined with a CIE-based colour space with the same
/// number of colourants, then, for compositing purposes only, the colour space of the
/// graphics object shall be the CIE-based space of the nearest such ancestor" — so
/// `0.5 0.5 0.5 rg` *is* the components (½, ½, ½) and shows as 188 — while a `DeviceGray`
/// has a different number of colourants, is "converted or mapped to a CIE-based colour space
/// in an implementation-dependent fashion", and this tree's way is the colour's sRGB (§10.3.2),
/// whose linear light is 0.214 in the group and 128 back out. The control is the same content
/// with no page group, where both greys are 128.
#[test]
fn a_cal_rgb_page_group_composites_its_components_and_leaves_by_the_matrix() {
    let calibrated = interpret(one_component_fixture(
        &format!("/Group << /S /Transparency /CS {LINEAR_CAL_RGB} >>"),
        "",
        WHITE_HALF_BLACK_TWO_GREYS,
        "",
        "",
    ));
    assert!(
        calibrated.is_complete(),
        "a CalRGB page group is drawn, not reported: {:?}",
        calibrated.unsupported
    );
    // Device y is the page's flipped: the `rg` grey at page (75, 25) is device (75, 75).
    assert_grey(
        "half of black over white composites the components to ½ and leaves by the curve",
        pixel(&calibrated, 25, 50),
        srgb_encode(0.5),
    );
    assert_grey(
        "a DeviceRGB grey of ½ is the group's own components by §11.7.2, shown as linear light",
        pixel(&calibrated, 75, 75),
        srgb_encode(0.5),
    );
    assert_grey(
        "a DeviceGray of ½ is converted in through sRGB's XYZ and comes back out as itself",
        pixel(&calibrated, 75, 25),
        0.5,
    );

    let device = interpret(one_component_fixture(
        "",
        "",
        WHITE_HALF_BLACK_TWO_GREYS,
        "",
        "",
    ));
    assert_grey(
        "on the device the two greys are one",
        pixel(&device, 75, 75),
        0.5,
    );
    assert_grey(
        "on the device the two greys are one",
        pixel(&device, 75, 25),
        0.5,
    );
    assert_grey(
        "and half of black over white is their average",
        pixel(&device, 25, 50),
        0.5,
    );
}

/// An isolated `CalRGB` group on a device page composites in its components and comes out
/// through the cube at its `Do` (ISO 32000-2 §11.6.6, §11.7.2).
///
/// §11.7.2: "all blending and compositing computations shall be done in that space", and
/// "[t]he resulting colours shall then be interpreted in the group's colour space when the
/// group is subsequently composited with its backdrop". The same marks and values as the page
/// test one scope down; the control is the same group non-isolated, whose `/CS` §11.6.6 gives
/// no effect, so its greys are the device's 128.
#[test]
fn an_isolated_cal_rgb_group_composites_in_its_components_and_leaves_by_the_cube() {
    let calibrated = interpret(one_component_fixture(
        "",
        "",
        "/Fm Do",
        &format!("/Group << /S /Transparency /I true /CS {LINEAR_CAL_RGB} >>"),
        WHITE_HALF_BLACK_TWO_GREYS,
    ));
    assert!(
        calibrated.is_complete(),
        "an isolated CalRGB group is drawn, not reported: {:?}",
        calibrated.unsupported
    );
    assert_grey(
        "half of black over white inside the group leaves by the cube",
        pixel(&calibrated, 25, 50),
        srgb_encode(0.5),
    );
    assert_grey(
        "a DeviceRGB grey inside the group is the group's components",
        pixel(&calibrated, 75, 75),
        srgb_encode(0.5),
    );
    assert_grey(
        "a DeviceGray inside the group goes in through sRGB's XYZ and out as itself",
        pixel(&calibrated, 75, 25),
        0.5,
    );

    let inherited = interpret(one_component_fixture(
        "",
        "",
        "/Fm Do",
        &format!("/Group << /S /Transparency /I false /CS {LINEAR_CAL_RGB} >>"),
        WHITE_HALF_BLACK_TWO_GREYS,
    ));
    assert!(inherited.is_complete(), "{:?}", inherited.unsupported);
    assert_grey(
        "a non-isolated group's /CS is not the space anything composites in",
        pixel(&inherited, 25, 50),
        0.5,
    );
    assert_grey(
        "and its DeviceRGB grey stays the device's",
        pixel(&inherited, 75, 75),
        0.5,
    );
}

/// §11.7.2's rule about a device space inside a CIE-based one: an isolated `/DeviceRGB`
/// group inside a `CalRGB` page is that `CalRGB`, and changes no space.
///
/// > If the colour space of the transparency group is a device colour space, and some
/// > ancestor of the group has a CIE-based colour space with the same number of colourants,
/// > then the colour space of this group shall be the CIE-based space of the nearest such
/// > ancestor.
///
/// So the page stays drawn in its own components — complete, with nothing reported — and the
/// group's half of black over white composites to ½ in the page's components, 188, exactly
/// as it would outside the group. A group stating a *different* `CalRGB` is a change of
/// space with something compositing in it, which this tree cannot convert per pixel at the
/// `Do`: the page falls back to the device and says so.
#[test]
fn a_device_rgb_group_inside_a_cal_rgb_page_is_that_cal_rgb() {
    let inherits = interpret(one_component_fixture(
        &format!("/Group << /S /Transparency /CS {LINEAR_CAL_RGB} >>"),
        "",
        "1 g 0 0 100 100 re f /Fm Do",
        "/Group << /S /Transparency /I true /CS /DeviceRGB >>",
        "q /GS gs 0 g 0 0 50 100 re f Q 0.5 0.5 0.5 rg 50 0 50 50 re f",
    ));
    assert!(
        inherits.is_complete(),
        "a DeviceRGB group inside a CalRGB page inherits the page's space: {:?}",
        inherits.unsupported
    );
    assert_grey(
        "half of black over white inside the group composites in the page's components",
        pixel(&inherits, 25, 50),
        srgb_encode(0.5),
    );
    assert_grey(
        "and a DeviceRGB grey inside it is those components too",
        pixel(&inherits, 75, 75),
        srgb_encode(0.5),
    );

    // A second `CalRGB` inside the first — the same primaries under a gamma of 3 — is a change
    // of space, and §11.6.6 has the inner group composite in its own: white and half of black
    // are components ½ there, which §8.6.5.3 decodes as ½³ = ⅛ of linear light. The group's
    // result is converted into the page's linear space at its `Do` and leaves by the page's
    // own curve as `srgb_encode(⅛)`, 99 of 255 — where inheriting the page's space would
    // composite the same two marks to ½ of linear light, 188, and the device to 128.
    let other = "[/CalRGB << /WhitePoint [0.9505 1 1.089] /Gamma [3 3 3] \
                 /Matrix [0.4124 0.2126 0.0193 0.3576 0.7152 0.1192 0.1805 0.0722 0.9505] >>]";
    let changes = interpret(one_component_fixture(
        &format!("/Group << /S /Transparency /CS {LINEAR_CAL_RGB} >>"),
        "",
        "1 g 0 0 100 100 re f /Fm Do",
        &format!("/Group << /S /Transparency /I true /CS {other} >>"),
        "1 g 0 0 100 100 re f q /GS gs 0 g 0 0 50 100 re f Q",
    ));
    assert!(
        changes.is_complete(),
        "a second CalRGB inside the first is drawn in its own space and converted into the \
         page's at its Do, not reported: {:?}",
        changes.unsupported
    );
    assert_grey(
        "half of black over white composites to ½ under a gamma of 3, and leaves as ⅛ of light",
        pixel(&changes, 25, 50),
        srgb_encode(0.125),
    );
}

/// A one-page fixture whose page group is `/CS [/ICCBased 5 0 R]`, object 5 being
/// [`icc_rgb_profile`] as an `ASCIIHexDecode` stream with `/N 3`.
fn icc_rgb_fixture(page_group: &str, page: &str) -> Vec<u8> {
    let mut hex = String::new();
    for byte in icc_rgb_profile() {
        let _ = write!(hex, "{byte:02X}");
    }
    hex.push('>');
    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] {page_group} \
         /Resources << /ExtGState << /GS << /ca 0.5 /CA 0.5 >> >> >> /Contents 4 0 R >>\n\
         endobj\n\
         4 0 obj\n<< /Length {} >>\nstream\n{page}\nendstream\nendobj\n\
         5 0 obj\n<< /N 3 /Filter /ASCIIHexDecode /Length {} >>\nstream\n{hex}\nendstream\n\
         endobj\n",
        page.len() + 1,
        hex.len() + 1
    );
    assemble(&body)
}

/// A v2 'RGB ' display profile in the matrix form: sRGB's D50-adapted colourants as its
/// three `XYZ ` columns and a `curv` gamma of 1.0 on each tone curve.
///
/// Positional like [`icc_gray_profile`]: the 128-byte header, a tag count of six, six tag
/// entries, then the three colourant tags (a signature, four reserved bytes and three
/// `s15Fixed16` numbers) and the three curve tags. Its components are linear sRGB, so its
/// expected values are [`LINEAR_CAL_RGB`]'s.
fn icc_rgb_profile() -> Vec<u8> {
    let mut header = vec![0u8; 128];
    header[8] = 2; // major version
    header[12..16].copy_from_slice(b"mntr");
    header[16..20].copy_from_slice(b"RGB ");
    header[20..24].copy_from_slice(b"XYZ ");
    header[36..40].copy_from_slice(b"acsp");

    let xyz_tag = |column: [f32; 3]| {
        let mut tag = Vec::new();
        tag.extend_from_slice(b"XYZ ");
        tag.extend_from_slice(&[0; 4]);
        for value in column {
            tag.extend_from_slice(&((value * 65536.0) as i32).to_be_bytes());
        }
        tag
    };
    let mut curve = Vec::new();
    curve.extend_from_slice(b"curv");
    curve.extend_from_slice(&[0; 4]);
    curve.extend_from_slice(&1u32.to_be_bytes()); // one entry: a gamma
    curve.extend_from_slice(&0x0100u16.to_be_bytes()); // 1.0 in u8Fixed8
    curve.extend_from_slice(&[0; 2]); // padding to four bytes

    // sRGB's colourants adapted onto D50, as the standard sRGB profile carries them.
    let tags: [(&[u8; 4], Vec<u8>); 6] = [
        (b"rXYZ", xyz_tag([0.4361, 0.2225, 0.0139])),
        (b"gXYZ", xyz_tag([0.3851, 0.7169, 0.0971])),
        (b"bXYZ", xyz_tag([0.1431, 0.0606, 0.7141])),
        (b"rTRC", curve.clone()),
        (b"gTRC", curve.clone()),
        (b"bTRC", curve),
    ];
    let mut out = header;
    out.extend_from_slice(&6u32.to_be_bytes());
    let mut offset = 128 + 4 + 6 * 12;
    for (name, tag) in &tags {
        out.extend_from_slice(*name);
        out.extend_from_slice(&u32::try_from(offset).expect("small").to_be_bytes());
        out.extend_from_slice(&u32::try_from(tag.len()).expect("small").to_be_bytes());
        offset += tag.len();
    }
    for (_, tag) in &tags {
        out.extend_from_slice(tag);
    }
    out
}

/// A page whose group is a three-component matrix `ICCBased` space composites in the
/// profile's components and leaves by its curves and matrix (ISO 32000-2 §11.3.4, §8.6.5.5).
///
/// §11.3.4 lists a bi-directional `ICCBased` 'RGB ' profile beside `CalRGB`, and a matrix
/// profile is bi-directional by construction — its matrix inverts and its curves are
/// monotone, which is what "capable of both device to PCS and PCS to device transformations"
/// asks. The profile below is sRGB's colourants under a gamma of 1.0, so its components are
/// linear light and every expected value is the `CalRGB` test's: half of black over white at
/// `srgb_encode(½)`, a `DeviceRGB` grey reinterpreted by §11.7.2, a `DeviceGray` converted in
/// and back out as itself.
#[test]
fn a_matrix_profile_page_group_composites_in_its_components() {
    let profiled = interpret(icc_rgb_fixture(
        "/Group << /S /Transparency /CS [/ICCBased 5 0 R] >>",
        WHITE_HALF_BLACK_TWO_GREYS,
    ));
    assert!(
        profiled.is_complete(),
        "an ICCBased 'RGB ' page group is drawn, not reported: {:?}",
        profiled.unsupported
    );
    assert_grey(
        "half of black over white leaves by the profile's curves and matrix",
        pixel(&profiled, 25, 50),
        srgb_encode(0.5),
    );
    assert_grey(
        "a DeviceRGB grey is the profile's own components by §11.7.2",
        pixel(&profiled, 75, 75),
        srgb_encode(0.5),
    );
    assert_grey(
        "a DeviceGray goes in through the inverted matrix and out as itself",
        pixel(&profiled, 75, 25),
        0.5,
    );
}

/// A v2 'RGB ' profile whose conversion is a **lookup table** rather than a matrix and three
/// curves: an `mft2` `A2B1` of two grid points an axis, and a `B2A1` beside it so that
/// §11.3.4's "capable of both device to PCS and PCS to device transformations" is met.
///
/// Its `A2B1` states sRGB's D50-adapted colourants at the eight corners — a linear map, so
/// the profile's own trilinear interpolation of the corners *is* that map and the `Y` of the
/// components `(a, b, c)` is `0.2225 a + 0.7169 b + 0.0606 c` everywhere. That is the point of
/// the fixture: the value is derivable in closed form while the profile carries no matrix and
/// no tone curve for [`pdf_model::colour::RgbRoute`] to decompose, which is the shape ADR 0851
/// samples.
///
/// The `B2A1` is the same corners run the other way and is not a true inverse; nothing here
/// depends on it beyond its presence, because every colour these tests paint is either the
/// group's own space or a `DeviceRGB` §11.7.2 reinterprets.
fn icc_rgb_table_profile() -> Vec<u8> {
    icc_rgb_table_profile_with(true)
}

/// [`icc_rgb_table_profile`], with or without the `B2A1` half §11.3.4 requires of a blending
/// space — "the ICC profile shall be capable of both device to PCS and PCS to device
/// transformations" — so that one test can state a profile that meets it and one that does not.
fn icc_rgb_table_profile_with(bidirectional: bool) -> Vec<u8> {
    // sRGB's colourants adapted onto D50, as `icc_rgb_profile` carries them: the columns of
    // the map whose middle row is the `Y` weights this fixture's expected values use.
    const COLOURANTS: [[f32; 3]; 3] = [
        [0.4361, 0.2225, 0.0139],
        [0.3851, 0.7169, 0.0971],
        [0.1431, 0.0606, 0.7141],
    ];

    let mut header = vec![0u8; 128];
    header[8] = 2; // major version
    header[12..16].copy_from_slice(b"mntr");
    header[16..20].copy_from_slice(b"RGB ");
    header[20..24].copy_from_slice(b"XYZ ");
    header[36..40].copy_from_slice(b"acsp");

    let table = |inputs: u8, outputs: u8, clut: &[u16]| {
        let mut tag = Vec::new();
        tag.extend_from_slice(b"mft2");
        tag.extend_from_slice(&[0; 4]);
        tag.push(inputs);
        tag.push(outputs);
        tag.push(2); // two grid points per axis
        tag.push(0);
        for value in [1.0f32, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0] {
            #[expect(
                clippy::cast_possible_truncation,
                reason = "a fixture's s15Fixed16 constants"
            )]
            tag.extend_from_slice(&((value * 65536.0) as i32).to_be_bytes());
        }
        tag.extend_from_slice(&2u16.to_be_bytes()); // input table entries
        tag.extend_from_slice(&2u16.to_be_bytes()); // output table entries
        for _ in 0..inputs {
            for value in [0u16, 0xFFFF] {
                tag.extend_from_slice(&value.to_be_bytes());
            }
        }
        for value in clut {
            tag.extend_from_slice(&value.to_be_bytes());
        }
        for _ in 0..outputs {
            for value in [0u16, 0xFFFF] {
                tag.extend_from_slice(&value.to_be_bytes());
            }
        }
        tag
    };

    // The `A2B1` CLUT, with the *last* input varying fastest, which is ICC's own order.
    let mut a2b_clut = Vec::new();
    for corner in 0..8usize {
        let at = |axis: usize| f32::from(u8::try_from((corner >> (2 - axis)) & 1).expect("a bit"));
        for row in 0..3usize {
            let value: f32 = (0..3)
                .map(|column| {
                    at(column)
                        * COLOURANTS
                            .get(column)
                            .and_then(|c| c.get(row))
                            .copied()
                            .unwrap_or(0.0)
                })
                .sum();
            // `u1Fixed15`: 0x8000 is 1.0, which is the encoding XYZ uses in a lookup table.
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "clamped into u16's range on the line above the cast"
            )]
            a2b_clut.push((value * 32768.0).clamp(0.0, 65535.0) as u16);
        }
    }
    // The `B2A1` CLUT: the corners of the connection space sent back to device values. Present
    // for §11.3.4's bi-directionality and nothing else.
    let mut b2a_clut = Vec::new();
    for corner in 0..8usize {
        for axis in 0..3usize {
            let high = (corner >> (2 - axis)) & 1 == 1;
            b2a_clut.push(if high { 0xFFFFu16 } else { 0 });
        }
    }

    let a2b = table(3, 3, &a2b_clut);
    let b2a = table(3, 3, &b2a_clut);
    let mut out = header;
    let tags = if bidirectional { 2u32 } else { 1 };
    out.extend_from_slice(&tags.to_be_bytes());
    let first = 128 + 4 + (tags as usize) * 12;
    out.extend_from_slice(b"A2B1");
    out.extend_from_slice(&u32::try_from(first).expect("small").to_be_bytes());
    out.extend_from_slice(&u32::try_from(a2b.len()).expect("small").to_be_bytes());
    if bidirectional {
        out.extend_from_slice(b"B2A1");
        out.extend_from_slice(
            &u32::try_from(first + a2b.len())
                .expect("small")
                .to_be_bytes(),
        );
        out.extend_from_slice(&u32::try_from(b2a.len()).expect("small").to_be_bytes());
    }
    out.extend_from_slice(&a2b);
    if bidirectional {
        out.extend_from_slice(&b2a);
    }
    out
}

/// A one-page fixture with a white page under a black fill masked by a `/Luminosity` group
/// whose `/CS` is [`icc_rgb_table_profile`].
///
/// `mask` is the group's content, with the space itself available as `/PR`; `backdrop` is
/// whatever Table 142 entry the soft-mask dictionary states beside `/S` and `/G`.
fn table_profile_mask_fixture(mask: &str, backdrop: &str) -> Vec<u8> {
    profile_mask_fixture(&icc_rgb_table_profile(), 3, mask, backdrop)
}

/// [`table_profile_mask_fixture`] over any profile and component count, so that one shape of
/// fixture states the drawn case and the two reported ones.
fn profile_mask_fixture(profile: &[u8], components: usize, mask: &str, backdrop: &str) -> Vec<u8> {
    let mut hex = String::new();
    for byte in profile {
        let _ = write!(hex, "{byte:02X}");
    }
    hex.push('>');
    let page = "1 g 0 0 100 100 re f /GM gs 0 g 0 0 100 100 re f";
    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] \
         /Resources << /ExtGState << /GM << /SMask << /S /Luminosity /G 5 0 R {backdrop} >> >> >> >> \
         /Contents 4 0 R >>\nendobj\n\
         4 0 obj\n<< /Length {} >>\nstream\n{page}\nendstream\nendobj\n\
         5 0 obj\n<< /Type /XObject /Subtype /Form /BBox [0 0 100 100] \
         /Group << /S /Transparency /CS [/ICCBased 6 0 R] >> \
         /Resources << /ColorSpace << /PR [/ICCBased 6 0 R] >> >> /Length {} >>\n\
         stream\n{mask}\nendstream\nendobj\n\
         6 0 obj\n<< /N {components} /Filter /ASCIIHexDecode /Length {} >>\nstream\n{hex}\n\
         endstream\nendobj\n",
        page.len() + 1,
        mask.len() + 1,
        hex.len() + 1
    );
    assemble(&body)
}

/// A `/Luminosity` mask group whose `/CS` is a three-component **table** profile is
/// composited in its components and weighed by §11.5.3's device branch (ISO 32000-2 §11.5.3,
/// §11.6.5.1, §8.6.5.5; A23, ADR 2552).
///
/// The owner chose the device branch for every mask group, so the profile's lookup table
/// decides how the group's marks are composited and nothing about how the result is weighed:
/// EXAMPLE 2's `DeviceRGB` weights on the components. [`icc_rgb_table_profile`] states sRGB's
/// colourants at its corners, so a pure green is `0.59` and a black fill through the mask over
/// a white page leaves `1 − 0.59`, where the colorimetric branch's `Y`, the middle row's green
/// entry, would leave `1 − 0.7169`.
#[test]
fn a_table_profile_mask_group_weighs_its_composited_components_by_the_device_branch() {
    let green = interpret(table_profile_mask_fixture(
        "/PR cs 0 1 0 sc 0 0 100 100 re f",
        "",
    ));
    assert!(
        green.is_complete(),
        "a table profile's mask group is drawn, not reported: {:?}",
        green.unsupported
    );
    assert_grey(
        "a pure green weighs EXAMPLE 2's 0.59, not the profile's Y of 0.7169",
        pixel(&green, 50, 50),
        1.0 - 0.59,
    );

    let device_rgb = interpret(table_profile_mask_fixture("0 1 0 rg 0 0 100 100 re f", ""));
    assert_grey(
        "a DeviceRGB green inside the group is the group's components (§11.7.2)",
        pixel(&device_rgb, 50, 50),
        1.0 - 0.59,
    );

    let backdrop = interpret(table_profile_mask_fixture("", "/BC [0 1 0]"));
    assert_grey(
        "and /BC states those components where the group paints nothing",
        pixel(&backdrop, 50, 50),
        1.0 - 0.59,
    );
}

/// A `/Luminosity` mask group whose `/CS` is a **four-component** `ICCBased` space is
/// composited in §11.4.7's pair of rasters and weighed by §11.5.3's device branch for four
/// inks (ISO 32000-2 §11.5.3, §11.3.4, §11.4.7, §8.6.5.1; ADR 0857; A23, ADR 2552).
///
/// §11.3.4 lists, among the spaces a processor shall support as blending colour spaces:
///
/// > - ICCBased bi-directional 'GRAY', 'RGB ', and 'CMYK' colour spaces
///
/// and composites per component; a raster has three channels, so the group is interpreted
/// twice and the luminosity is a function of what the two hold between them. The owner chose
/// the device branch for every mask group, so that function is EXAMPLE 2's for `DeviceCMYK`,
/// `Y = 1 − min(1, 0.3 × C + 0.59 × M + 0.11 × Y + K)`, of the composited inks, and the
/// profile decides nothing about the weighing. The page is white with a black fill through the
/// mask, so a pixel is `1 − Y`.
///
/// Three cases, and the second is the one the pair exists for:
///
/// - **A chromatic ink.** `0 1 0 0 k` is magenta alone: `Y = 1 − 0.59`.
/// - **The black ink.** `0 0 0 1 k` paints *nothing* into the chromatic raster, so a reader
///   with one raster sees paper and masks nothing away. The formula's `Y` is `1 − min(1, 1)`,
///   zero, so the page keeps all of its white — the opposite picture.
/// - **`/BC`.** Table 142's backdrop has four components, and each raster composites onto the
///   ones it carries; stating the black ink there masks the area outside the group's marks at
///   the same zero.
#[test]
fn a_four_component_mask_group_weighs_its_pair_of_rasters_by_the_device_branch() {
    let profile = two_way_cmyk_profile();
    let y_of = |[c, m, y, k]: [f32; 4]| 1.0 - (0.3 * c + 0.59 * m + 0.11 * y + k).min(1.0);

    let magenta = interpret(profile_mask_fixture(
        &profile,
        4,
        "0 1 0 0 k 0 0 100 100 re f",
        "",
    ));
    assert!(
        magenta.is_complete(),
        "a four-component profile's mask group is drawn, not reported: {:?}",
        magenta.unsupported
    );
    assert_grey(
        "a magenta ink weighs EXAMPLE 2's 0.59, not the press's Y",
        pixel(&magenta, 50, 50),
        1.0 - y_of([0.0, 1.0, 0.0, 0.0]),
    );

    let black = interpret(profile_mask_fixture(
        &profile,
        4,
        "0 0 0 1 k 0 0 100 100 re f",
        "",
    ));
    assert!(
        black.is_complete(),
        "and so is one that paints only the black component: {:?}",
        black.unsupported
    );
    assert_grey(
        "the black component reaches the luminosity, which one raster could not have carried",
        pixel(&black, 50, 50),
        1.0 - y_of([0.0, 0.0, 0.0, 1.0]),
    );

    let backdrop = interpret(profile_mask_fixture(&profile, 4, "", "/BC [0 0 0 1]"));
    assert_grey(
        "and /BC states all four components where the group paints nothing",
        pixel(&backdrop, 50, 50),
        1.0 - y_of([0.0, 0.0, 0.0, 1.0]),
    );
}

/// A `/Luminosity` mask group whose `/CS` is CIE-based and which this reader cannot composite
/// in its own components is **named** rather than drawn in silence (ISO 32000-2 §11.6.5.1,
/// §11.3.4; ADR 0851, ADR 2552).
///
/// §11.6.5.1 makes the `/CS` "the colour space in which the compositing computation is to be
/// performed", so a CIE-based space the group is not composited in is a departure whatever the
/// reason, and the report fires on exactly that condition rather than on a list of space names.
///
/// Two shapes reach it, and neither had a report before this round:
///
/// - **Four components with no press.** An `ICCBased` profile of four channels is CIE-based
///   (§8.6.5.1) and §11.3.4 lists it as a blending space, and since ADR 0857 such a group is
///   *drawn* — §11.4.7's pair of rasters, with the `Y` read off the press's own grid over the
///   four components. What is left reported is a profile this reader has no press for: a
///   one-way profile, which §11.3.4 rules out of a blending space in as many words, or a page
///   that has already named as many distinct presses as §11.7.2's budget allows.
/// - **No route in.** §11.3.4 requires a blending space's profile to be "capable of both
///   device to PCS and PCS to device transformations"; a table profile with no `B2A` is not,
///   so there is nothing to composite the group's marks in even though its `A2B` would give
///   the `Y`.
///
/// Both are drawn on the device's three components, which is what EXAMPLE 2's weights make of
/// them — `0.30 × 0 + 0.59 × 1 + 0.11 × 0` for the green below, leaving `1 − 0.59`.
#[test]
fn a_mask_group_in_a_cie_space_with_no_route_is_named_rather_than_drawn_in_silence() {
    let four = interpret(profile_mask_fixture(
        &icc_cmyk_profile(),
        4,
        "0 1 0 0 k 0 0 100 100 re f",
        "",
    ));
    let reported = format!("{:?}", four.unsupported);
    assert!(
        reported.contains("four-component ICCBased /CS this reader has no press for"),
        "a one-way four-component profile as a mask group's /CS is named: {reported}"
    );

    let one_way = interpret(profile_mask_fixture(
        &icc_rgb_table_profile_with(false),
        3,
        "0 1 0 rg 0 0 100 100 re f",
        "",
    ));
    let reported = format!("{:?}", one_way.unsupported);
    assert!(
        reported.contains("CIE-based /CS this reader has no route into"),
        "a profile with no from-CIE half is named: {reported}"
    );
    assert_grey(
        "and it is drawn on the device, where EXAMPLE 2's weights make a green 0.59",
        pixel(&one_way, 50, 50),
        1.0 - 0.59,
    );

    let drawn = interpret(profile_mask_fixture(
        &icc_rgb_table_profile_with(true),
        3,
        "0 1 0 rg 0 0 100 100 re f",
        "",
    ));
    assert!(
        drawn.is_complete(),
        "and the same profile with its B2A is composited in its components and not named: {:?}",
        drawn.unsupported
    );
}

/// `Lab` as a page group's `/CS` is reported, and named as the space §11.3.4 forbids.
///
/// > The Lab space and ICCBased spaces that represent lightness and chromaticity separately
/// > (such as L*a*b*, L*u*v*, and HSV ) shall not be used as blending colour spaces because
/// > the compositing computations in such spaces do not give meaningful results when applied
/// > separately to each component.
///
/// So there is no route into it and the page stays on the device, where the half of black
/// over white is 128, and the report says which three-component spaces there *are* routes into.
#[test]
fn a_lab_page_group_is_reported_as_the_space_the_clause_forbids() {
    let lab = interpret(one_component_fixture(
        "/Group << /S /Transparency /CS [/Lab << /WhitePoint [0.9505 1 1.089] >>] >>",
        "",
        WHITE_HALF_BLACK_TWO_GREYS,
        "",
        "",
    ));
    let reported = format!("{:?}", lab.unsupported);
    assert!(
        reported.contains("§11.3.4 lists CalRGB and a bi-directional ICCBased 'RGB '")
            && reported.contains("forbids Lab"),
        "a Lab page group is named with the clause's own list: {reported}"
    );
    assert_grey(
        "and the page is drawn on the device",
        pixel(&lab, 25, 50),
        0.5,
    );
}

/// A one-page fixture with a white page under a black fill masked by a `/Luminosity` group
/// whose `/CS` is a `CalRGB` of gamma 2 on sRGB's primaries, so that the mask value is
/// §11.5.3's EXAMPLE 1 written out.
///
/// `mask` is the group's content, with the space itself available as `/CR`; `backdrop` is
/// whatever Table 142 entry the soft-mask dictionary states beside `/S` and `/G`.
fn additive_mask_fixture(mask: &str, backdrop: &str) -> Vec<u8> {
    let cal_rgb = "[/CalRGB << /WhitePoint [0.9505 1 1.089] /Gamma [2 2 2] \
                   /Matrix [0.4124 0.2126 0.0193 0.3576 0.7152 0.1192 0.1805 0.0722 0.9505] >>]";
    let page = "1 g 0 0 100 100 re f /GM gs 0 g 0 0 100 100 re f";
    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] \
         /Resources << /ExtGState << /GM << /SMask << /S /Luminosity /G 5 0 R {backdrop} >> >> >> >> \
         /Contents 4 0 R >>\nendobj\n\
         4 0 obj\n<< /Length {} >>\nstream\n{page}\nendstream\nendobj\n\
         5 0 obj\n<< /Type /XObject /Subtype /Form /BBox [0 0 100 100] \
         /Group << /S /Transparency /CS {cal_rgb} >> \
         /Resources << /ColorSpace << /CR {cal_rgb} >> >> /Length {} >>\n\
         stream\n{mask}\nendstream\nendobj\n",
        page.len() + 1,
        mask.len() + 1
    );
    assemble(&body)
}

/// A `/Luminosity` mask group whose `/CS` is `CalRGB` is composited in its components and
/// its mask value is EXAMPLE 2's `DeviceRGB` weights on the result, §11.5.3's device branch
/// (ISO 32000-2 §11.5.3, §11.6.5.1, §8.6.5.3; A23, ADR 2552).
///
/// The clause's EXAMPLE 1 writes the colorimetric branch out for `CalRGB`, the `Y` entries of
/// the `Matrix` weighting each gamma-decoded component; the owner chose the device branch,
/// "with no compensation for gamma or other colour calibration", so the components are
/// weighed as they stand. With a gamma of 2 on each, a component of ½ apiece is
/// `0.30 × ½ + 0.59 × ½ + 0.11 × ½ = ½`, so a black fill through that mask over white leaves
/// ½, where the clause's `Y` of ¼ would leave ¾; a pure green is `0.59` and leaves `0.41`.
/// Table 142's `/BC` is "n numbers, where n is the number of components in the colour space
/// specified by the CS entry", three, and `/BC [0.5 0.5 0.5]` is the same ½ where the group
/// paints nothing. A `DeviceRGB` grey inside the group is the group's components by §11.7.2
/// and masks the same ½; a `DeviceGray` goes in through sRGB's XYZ, so each component is the
/// square root of sRGB's decoding of ½ under the gamma of 2, and that is the mask value.
#[test]
fn a_cal_rgb_mask_group_weighs_its_composited_components_by_the_device_branch() {
    let painted = interpret(additive_mask_fixture(
        "/CR cs 0.5 0.5 0.5 sc 0 0 100 100 re f",
        "",
    ));
    assert!(
        painted.is_complete(),
        "a CalRGB mask group is drawn, not reported: {:?}",
        painted.unsupported
    );
    assert_grey(
        "components of ½ weigh ½ and mask half of the black, gamma uncompensated",
        pixel(&painted, 50, 50),
        0.5,
    );

    let green = interpret(additive_mask_fixture(
        "/CR cs 0 1 0 sc 0 0 100 100 re f",
        "",
    ));
    assert_grey(
        "a pure green weighs EXAMPLE 2's 0.59, not its Matrix column's Y of 0.7152",
        pixel(&green, 50, 50),
        1.0 - 0.59,
    );

    let backdrop = interpret(additive_mask_fixture("", "/BC [0.5 0.5 0.5]"));
    assert_grey(
        "and /BC states those components where the group paints nothing",
        pixel(&backdrop, 50, 50),
        0.5,
    );

    let device_rgb = interpret(additive_mask_fixture("0.5 0.5 0.5 rg 0 0 100 100 re f", ""));
    assert_grey(
        "a DeviceRGB grey inside the group is the group's components (§11.7.2)",
        pixel(&device_rgb, 50, 50),
        0.5,
    );

    let device_gray = interpret(additive_mask_fixture("0.5 g 0 0 100 100 re f", ""));
    let component = ((0.5f32 + 0.055) / 1.055).powf(2.4).sqrt();
    assert_grey(
        "a DeviceGray goes in through sRGB's XYZ and is weighed as the components it became",
        pixel(&device_gray, 50, 50),
        1.0 - component,
    );
}

/// §11.7.5.3's second bullet: the intent at the `Do` selects the group's conversion out.
///
/// > the rendering intent used shall be the current rendering intent in effect at the time the
/// > Do operator is applied to the group
///
/// The group composites in the four components of an `ICCBased` 'CMYK' space, and what turns
/// those components back into a colour at the `Do` is one of the profile's "to CIE" transforms
/// — ISO 15076-1:2010 tabulates one per intent, and §8.6.5.8 says PDF's names correspond to the
/// ICC's. This fixture's profile answers a plainly different colour under `A2B0` than under
/// `A2B1`, so the pixel says which was selected. Until ADR 1054 the press was sampled through
/// `A2B1` whatever the file stated, because it was cached on the profile alone.
///
/// Both expected colours come from the profile rather than from this tree's raster: the group's
/// content composites paper and registration black at `ca ½`, which §11.3.4 makes half of each
/// ink, and half is a sample of the press's own grid rather than a point between two.
#[test]
fn the_intent_at_the_do_selects_the_conversion_out_of_a_groups_press() {
    let profile = pdf_model::icc::Profile::parse(&two_intent_cmyk_profile())
        .expect("the fixture profile parses");
    let level = |value: f32| (value.clamp(0.0, 1.0) * 255.0 + 0.5) as i32;
    let wanted = |transform| {
        let colour = profile.to_rgb_with(
            &[0.5, 0.5, 0.5, 0.5],
            pdf_model::icc::Rendering::new(transform, true),
        );
        [level(colour.r), level(colour.g), level(colour.b)]
    };

    for (before, transform, what) in [
        (
            "",
            pdf_model::icc::A2b::Colorimetric,
            "Table 51's initial intent",
        ),
        (
            "/Perceptual ri",
            pdf_model::icc::A2b::Perceptual,
            "a perceptual intent in force at the Do",
        ),
    ] {
        let drawn = interpret(two_intent_group_fixture(before));
        assert!(drawn.is_complete(), "{:?}", drawn.unsupported);
        let painted = pixel(&drawn, 50, 50);
        let want = wanted(transform);
        for (axis, want) in want.into_iter().enumerate() {
            assert!(
                (i32::from(painted[axis]) - want).abs() <= 2,
                "{what}: channel {axis} of {painted:?} against the profile's {want}"
            );
        }
    }

    let colorimetric = wanted(pdf_model::icc::A2b::Colorimetric);
    let perceptual = wanted(pdf_model::icc::A2b::Perceptual);
    assert!(
        colorimetric
            .iter()
            .zip(perceptual)
            .any(|(one, other)| (one - other).abs() > 16),
        "the fixture's two transforms are two pictures: {colorimetric:?} against {perceptual:?}"
    );
}

/// ISO 32000-2 §11.7.5.3's second bullet, at the pixel.
///
/// > When painting a transparency group whose colour space is DeviceRGB into a parent group
/// > whose colour space is DeviceCMYK , the functions used shall be the ones in effect at the
/// > time the Do operator is applied to the group.
///
/// The group below composites on the device's three components and is painted into a page
/// group of `/DeviceCMYK`, so its result is converted at the `Do` by `parent_channels` — the
/// same §10.4.2.4 arithmetic the first bullet's fill takes, and with the same pair, because
/// `/GB gs` is in force on the page when the `Do` runs. The fixture's `/GB` states
/// `BG(x) = 1 − x` and `UCR(x) = x ÷ 2`.
///
/// The colour is `0.25 0.75 0.5 rg`, whose intermediates are `c = 0.75`, `m = 0.25`,
/// `y = 0.5` and `k = min = 0.25`; `BG(0.25) = 0.75` and `UCR(0.25) = 0.125`, so the clause's
/// formula gives cyan `0.625`, magenta `0.125`, yellow `0.375` and black `0.75`. Every number
/// is the clause worked by hand. The tolerance is three levels of 255 rather than none because
/// the conversion reaches the backend as a sampled cube over the group's own raster, which is
/// one interpolation on top of one quantisation (§11.7.2 NOTE 5).
///
/// The right half of the group composites at half alpha so that the group takes a raster of
/// its own rather than being re-run in the parent's space, which is the position this bullet
/// is about; the control is the same page with no `gs`, which separates through the press's
/// own search and must differ. ADR 1242.
#[test]
fn a_group_painted_into_a_cmyk_parent_is_converted_by_the_functions_at_the_do() {
    let drawn = |state: &str| {
        interpret(page_group_fixture(
            "/Group << /S /Transparency /CS /DeviceCMYK >>",
            "/Group << /S /Transparency /CS /DeviceRGB /I true >>",
            "",
            "0.25 0.75 0.5 rg 0 0 50 100 re f /GS gs 0 0 1 rg 60 0 40 100 re f",
            &format!("{state} /Fm Do"),
        ))
    };
    let space = pdf_model::colour::device_cmyk_blending_space();
    let out = space.convert(0.625, 0.125, 0.375, 0.75);
    let want = [
        (out[0] * 255.0 + 0.5) as i32,
        (out[1] * 255.0 + 0.5) as i32,
        (out[2] * 255.0 + 0.5) as i32,
    ];

    let stated = drawn("/GB gs");
    assert!(
        stated.display_list.blending().is_some(),
        "the page composites in its four components: {:?}",
        stated.unsupported
    );
    let painted = pixel(&stated, 25, 50);
    for (axis, want) in want.into_iter().enumerate() {
        assert!(
            (i32::from(painted[axis]) - want).abs() <= 3,
            "§10.4.2.4 with the pair at the Do: channel {axis} of {painted:?} against {want}"
        );
    }

    let control = pixel(&drawn(""), 25, 50);
    assert!(
        control != painted,
        "a pair that changed nothing at the Do would not witness the bullet: {painted:?}"
    );
}

/// A one-page fixture whose fill colour is a tiling pattern whose cell blends.
///
/// The cell sets `/BM /Multiply` itself, which §11.6.7 requires of it — "[t]he definition
/// shall not inherit the current values of the graphics state parameters at the time it is
/// evaluated" — so the implicit group around the tiles is the *non-isolated* one that clause
/// names, and a `B` that fills with this pattern has an element of §11.7.4.4's knockout group
/// that is itself a non-isolated group.
fn tiling_pattern_page(content: &str) -> Vec<u8> {
    const CELL: &str = "/GB gs 0 0 1 rg 0 0 100 100 re f";
    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] \
         /Resources << /ExtGState << /GS << /ca 0.5 /CA 0.5 >> >> \
         /Pattern << /P 5 0 R >> >> /Contents 4 0 R >>\nendobj\n\
         4 0 obj\n<< /Length {} >>\nstream\n{content}\nendstream\nendobj\n\
         5 0 obj\n<< /Type /Pattern /PatternType 1 /PaintType 1 /TilingType 1 \
         /BBox [0 0 100 100] /XStep 100 /YStep 100 \
         /Resources << /ExtGState << /GB << /BM /Multiply >> >> >> /Length {} >>\n\
         stream\n{CELL}\nendstream\nendobj\n",
        content.len() + 1,
        CELL.len() + 1
    );

    assemble(&body)
}

/// §11.4.6's NOTE 6 for an element of a knockout group that is itself a non-isolated group.
///
/// > When a non-isolated group is nested within a knockout group, the initial backdrop of the
/// > inner group is the same as that of the outer group; it is not the immediate backdrop of
/// > the inner group.
///
/// §11.7.4.4's second bullet puts a `B`'s fill and stroke in a non-isolated knockout group,
/// and §11.6.7 makes a tiling-pattern fill a non-isolated group of its own — so the fill is a
/// group nested in a knockout group, which is exactly what the note is about. **Nothing has to
/// be carried for it**: §11.4.6 composites "each individual element ... with the group's
/// initial backdrop rather than with the stack of preceding elements in the group", so a
/// direct element's immediate backdrop *is* the group's initial backdrop and handing the inner
/// group the one hands it the other. ADR 1256.
///
/// The fixture fills and strokes one square in a single `B` with both alpha constants at 0.5,
/// the fill a tiling pattern of opaque blue under Multiply and the stroke opaque green four
/// units wide. The expected value is derived from the clause rather than measured:
///
/// - The second bullet performs the parts "with their respective prevailing alpha constants
///   and the prevailing blend mode", and composites the group "using an alpha value of 1.0 and
///   the Normal blend mode" — which over a non-isolated group's own backdrop is the
///   accumulation itself (§11.4.4 NOTE 3).
/// - At a point the stroke encloses, the stroke is the topmost element and its shape there is
///   1.0, so §11.4.6's NOTE 5 gives "the colour and opacity that result from compositing the
///   object with the initial backdrop" — the white page, the fill contributing nothing.
///
/// So the stroke band must equal a page that strokes alone, and the first assertion names that
/// page rather than a number. The second is what makes it discriminate: filling and stroking
/// as two operators composites the stroke over the fill, which is §11.7.4.4's NOTE 2's double
/// border and a different colour in the same band.
#[test]
fn a_non_isolated_group_may_be_an_element_of_a_knockout_group() {
    let combined = interpret(tiling_pattern_page(
        "/GS gs /Pattern cs /P scn 0 1 0 RG 4 w 20 20 60 60 re B",
    ));
    let stroke_alone = interpret(tiling_pattern_page("/GS gs 0 1 0 RG 4 w 20 20 60 60 re S"));
    let in_parts = interpret(tiling_pattern_page(
        "/GS gs /Pattern cs /P scn 20 20 60 60 re f 0 1 0 RG 4 w 20 20 60 60 re S",
    ));

    assert!(
        !format!("{:?}", combined.unsupported).contains("CompositedInParts"),
        "the knockout group is built rather than reported: {:?}",
        combined.unsupported
    );
    assert_eq!(
        pixel(&combined, 21, 50),
        pixel(&stroke_alone, 21, 50),
        "inside the stroke only the stroke contributes, over the group's initial backdrop"
    );
    assert_ne!(
        pixel(&combined, 21, 50),
        pixel(&in_parts, 21, 50),
        "which is not the same band as a stroke composited over the fill"
    );
    assert_ne!(
        pixel(&combined, 50, 50),
        pixel(&stroke_alone, 50, 50),
        "away from the stroke the pattern fill is what the group holds"
    );
}

/// A knockout group `/Fm` holding an opaque red square and then a nested group `/In`, whose
/// content paints a blue square under its own `ca 0.5`.
///
/// `inner` is the nested group's `/Group` entry, written whole so that a test can state it
/// isolated or not. The nested group is drawn at the `Do` with every input 1.0, so whatever
/// opacity it carries is its *own* — §11.3.7.2's "[t]he opacity of a group object shall be the
/// result of the opacity computations for all of the objects it contains".
fn translucent_member_fixture(inner: &str) -> Vec<u8> {
    let form = "1 0 0 rg 10 10 50 50 re f /In Do";
    let content = "/GS gs 0 0 1 rg 30 30 50 50 re f";
    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] \
         /Resources << /XObject << /Fm 5 0 R >> >> /Contents 4 0 R >>\nendobj\n\
         4 0 obj\n<< /Length 7 >>\nstream\n/Fm Do\nendstream\nendobj\n\
         5 0 obj\n<< /Type /XObject /Subtype /Form /BBox [0 0 100 100] \
         /Group << /S /Transparency /I true /K true >> \
         /Resources << /XObject << /In 6 0 R >> >> /Length {} >>\n\
         stream\n{form}\nendstream\nendobj\n\
         6 0 obj\n<< /Type /XObject /Subtype /Form /BBox [0 0 100 100] {inner} \
         /Resources << /ExtGState << /GS << /ca 0.5 >> >> >> /Length {} >>\n\
         stream\n{content}\nendstream\nendobj\n",
        form.len() + 1,
        content.len() + 1
    );
    assemble(&body)
}

/// §11.4.3's single object carries shape apart from opacity where the standard reads the two
/// apart, which is a group used as an element of a knockout group.
///
/// > These objects shall be composited against a selected initial backdrop and the resulting
/// > colour, shape, and opacity shall then be treated as if they belonged to a single object.
///
/// §11.4.6 names the reader: "[t]he separate shape value shall be computed in any group that is
/// subsequently used as an element of a knockout group". The nested group here paints one blue
/// square under `ca 0.5`, so its shape is 1.0 inside the square and its opacity ½ — a product of
/// ½ that a raster holding only alpha would read as the shape.
///
/// The numbers are the clause's. The knockout group is isolated, so at the overlap (page
/// `(40, 40)`, device row 60) §11.4.6's NOTE 5 gives "the colour and opacity that result from
/// compositing the object with the initial backdrop": blue at ½ on transparency, the red
/// knocked out whole, and over the white page `(127, 127, 255)`. Reading the product as the
/// shape instead keeps half the red under half the blue — `(191, 64, 128)`, a purple where the
/// clause asks for a pale blue. The non-isolated nested group is the same number: §11.4.6's
/// NOTE 6 hands it the knockout group's initial backdrop, which is transparent, and §11.3.7.2
/// makes its shape the union of its elements' whatever it was composited onto.
#[test]
fn a_groups_opacity_does_not_become_its_shape_inside_a_knockout_group() {
    for inner in [
        "/Group << /S /Transparency /I true >>",
        "/Group << /S /Transparency >>",
    ] {
        let drawn = interpret(translucent_member_fixture(inner));
        assert!(drawn.is_complete(), "{inner}: {:?}", drawn.unsupported);
        let overlap = pixel(&drawn, 40, 60);
        for (channel, expected) in overlap.iter().zip([127_u8, 127, 255, 255]) {
            assert!(
                channel.abs_diff(expected) <= 1,
                "{inner}: the group's shape is 1.0, so it knocks the red out: {overlap:?}"
            );
        }
        // Outside the blue square the red is the only element and stays whole.
        assert_eq!(pixel(&drawn, 20, 80), [255, 0, 0, 255], "{inner}");
    }
}

/// The centre pixel of a fixture's page, interpreted and rendered.
fn centre_of(bytes: Vec<u8>) -> [u8; 4] {
    pixel(&interpret(bytes), 50, 50)
}

/// Whether two pixels' colour channels agree within `tolerance` levels.
fn agrees(a: [u8; 4], b: [u8; 4], tolerance: u8) -> bool {
    a.iter()
        .zip(b)
        .take(3)
        .all(|(a, b)| a.abs_diff(b) <= tolerance)
}

/// §11.7.5.3's first bullet governs a paint with `DeviceRGB` while the pair is current, rather
/// than a parameter or colour selected anywhere in the content stream, and it governs it over a
/// press sampled from the output intent's profile (ADR 2549).
///
/// The fixture's `/GB` states `BG(x) = 1 − x` and leaves the undercolour removal nominal, so
/// §10.4.2.4 takes red to `c = 0`, `m = y = 1`, `k = 0`, and then black `BG(0) = 1` with nothing
/// removed: the inks `0 1 1 1`, which a `k` of the same four paints into the same press. A
/// paint the pair does not govern is the same page without the `gs`.
#[test]
fn the_pair_separates_a_device_rgb_paint_only_while_it_is_current() {
    let separated = centre_of(two_way_intent_fixture("0 1 1 1 k 0 0 100 100 re f"));
    let by_table = centre_of(two_way_intent_fixture("1 0 0 rg 0 0 100 100 re f"));
    assert!(
        !agrees(separated, by_table, 8),
        "the witness needs the two conversions apart: {separated:?} against {by_table:?}"
    );
    for content in [
        "/GB gs",
        "/GB gs 1 0 0 rg",
        "/GB gs 1 0 0 rg 0 0 100 100 re n",
        "/GB gs 0.5 g 0 0 100 100 re f",
        "/GB gs 0 1 1 0 k 0 0 100 100 re f",
        "q /GB gs Q 1 0 0 rg 0 0 100 100 re f",
        "1 0 0 rg 0 0 100 100 re f /GB gs",
    ] {
        let without = content.replace("/GB gs", "");
        let drawn = centre_of(two_way_intent_fixture(content));
        let plain = centre_of(two_way_intent_fixture(&without));
        assert!(
            agrees(drawn, plain, 1),
            "no governed paint in {content}: {drawn:?} against {plain:?}"
        );
    }
    for content in [
        "/GB gs 1 0 0 rg 0 0 100 100 re f",
        "/GB gs 1 0 0 RG 200 w 0 0 100 100 re S",
        "1 0 0 rg /GB gs 0 0 100 100 re f",
        "q /GB gs 1 0 0 rg 0 0 100 100 re f Q",
        "/GB gs q 0.5 g 0 0 100 100 re f Q 1 0 0 rg 0 0 100 100 re f",
    ] {
        let page = interpret(two_way_intent_fixture(content));
        assert!(page.is_complete(), "{content}: {:?}", page.unsupported);
        let drawn = pixel(&page, 50, 50);
        assert!(
            agrees(drawn, separated, 1),
            "a governed paint in {content}: {drawn:?} against the inks' {separated:?}"
        );
    }
}

/// Images and shadings cache converted colours, keyed by the pair (ADR 1242), so a paint under
/// the pair after the same paint without it must not be handed the first conversion, and a
/// shading pattern's own `/ExtGState` pair (§11.6.7) governs its colours where the pattern paints.
#[test]
fn the_pair_reaches_image_and_shading_paints_through_their_caches() {
    const SHADING: &str = "<< /ShadingType 2 /ColorSpace /DeviceRGB /Coords [0 0 100 0] \
        /Function << /FunctionType 2 /Domain [0 1] /C0 [1 0 0] /C1 [0 1 0] /N 1 >> \
        /Extend [true true] >>";
    let resources = format!(
        "/XObject << /Im 6 0 R >> /Shading << /Sh {SHADING} >> \
        /Pattern << /P << /Type /Pattern /PatternType 2 /Shading {SHADING} \
        /ExtGState << /BG << /FunctionType 2 /Domain [0 1] /C0 [1] /C1 [0] /N 1 >> >> >> >>"
    );
    let objects = "6 0 obj\n<< /Type /XObject /Subtype /Image /Width 1 /Height 1 \
        /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /ASCIIHexDecode /Length 8 >>\n\
        stream\nff0000>\nendstream\nendobj\n";
    let at = |content: &str| centre_of(two_way_intent_resources(content, &resources, objects));
    let image = "q 100 0 0 100 0 0 cm /Im Do Q";
    let separated = at("0 1 1 1 k 0 0 100 100 re f");
    let shaded = at("/GB gs /Sh sh");
    assert!(
        !agrees(shaded, at("/Sh sh"), 4),
        "the shading's witness needs the pair to move it: {shaded:?}"
    );
    for (content, want, what) in [
        (
            format!("/GB gs {image}"),
            separated,
            "an image under the pair",
        ),
        (
            format!("{image} /GB gs {image}"),
            separated,
            "an image cached before the pair",
        ),
        (
            format!("q /GB gs Q {image}"),
            at(image),
            "an image after the pair is restored away",
        ),
        (
            "/Sh sh /GB gs /Sh sh".to_owned(),
            shaded,
            "a shading cached before the pair",
        ),
        (
            "q /GB gs Q /Sh sh".to_owned(),
            at("/Sh sh"),
            "a shading after the pair is restored away",
        ),
        (
            "/Pattern cs /P scn 0 0 100 100 re f".to_owned(),
            shaded,
            "a shading pattern under its own pair",
        ),
    ] {
        let drawn = at(&content);
        assert!(
            agrees(drawn, want, 1),
            "{what} ({content}): {drawn:?} against {want:?}"
        );
    }
}

/// §11.7.5.3 carries the current pair to an image's samples just as to a solid colour.
/// For RGB (0.2, 0.4, 0.6), k=0.4; BG(k)=1-k and UCR(k)=k/2 give
/// CMYK (0.6, 0.4, 0.2, 0.6). The sample bytes are exactly those RGB fractions.
#[test]
fn an_images_rgb_samples_use_the_black_generation_pair_at_its_do() {
    let content = "/GB gs q 50 0 0 100 0 0 cm \
        BI /W 1 /H 1 /BPC 8 /CS /RGB /F /AHx ID 336699> EI Q \
        /GS gs 0 0 0 0 k 60 0 40 100 re f";
    let drawn = interpret(page_group_fixture(
        "/Group << /S /Transparency /CS /DeviceCMYK >>",
        "/Group << /S /Transparency >>",
        "",
        "",
        content,
    ));
    let space = pdf_model::colour::device_cmyk_blending_space();
    let expected = space.convert(0.6, 0.4, 0.2, 0.6);
    let actual = pixel(&drawn, 25, 50);
    for (axis, value) in expected.into_iter().enumerate() {
        let wanted = (value * 255.0 + 0.5) as i32;
        assert!(
            (i32::from(actual[axis]) - wanted).abs() <= 2,
            "image channel {axis}: {actual:?}, expected {expected:?}"
        );
    }
}

/// §11.7.5.3 carries a bound `DeviceRGB` tint's pair to the paint, a stencil's included, over
/// the output intent's press (ADR 2549).
///
/// The tint `0.2 0.4 0.6` is `c = 0.8`, `m = 0.6`, `y = 0.4`, so `k = 0.4`; `BG(0.4) = 0.6` and
/// the nominal removal of `0.4` give the inks `0.4 0.2 0 0.6`. A grey tint is not the clause's
/// colour and keeps the page's conversion.
#[test]
fn a_profiled_patterns_bound_rgb_tint_is_separated_by_the_pair_when_painted() {
    for cell in ["0 0 100 100 re f", "q 100 0 0 100 0 0 cm /Mask Do Q"] {
        let objects = format!(
            "6 0 obj\n<< /Type /Pattern /PatternType 1 /PaintType 2 /TilingType 1 \
             /BBox [0 0 100 100] /XStep 100 /YStep 100 \
             /Resources << /XObject << /Mask 7 0 R >> >> /Length {} >>\n\
             stream\n{cell}\nendstream\nendobj\n\
             7 0 obj\n<< /Type /XObject /Subtype /Image /Width 1 /Height 1 \
             /ImageMask true /BitsPerComponent 1 /Filter /ASCIIHexDecode /Length 3 >>\n\
             stream\n00>\nendstream\nendobj\n",
            cell.len() + 1
        );
        let resources = "/ColorSpace << /Tint [/Pattern /DeviceRGB] /GreyTint [/Pattern /DeviceGray] >> \
                         /Pattern << /P 6 0 R >> /XObject << /Mask 7 0 R >>";
        let at = |content: &str| centre_of(two_way_intent_resources(content, resources, &objects));
        let separated = at("0.4 0.2 0 0.6 k 0 0 100 100 re f");
        let fill = "0 0 100 100 re f";
        for (content, want) in [
            (format!("/GB gs /Tint cs .2 .4 .6 /P scn {fill}"), separated),
            (
                format!("/GB gs /GreyTint cs .5 /P scn {fill}"),
                at(&format!("/GreyTint cs .5 /P scn {fill}")),
            ),
            (
                "/Tint cs .2 .4 .6 /P scn /GB gs q 100 0 0 100 0 0 cm /Mask Do Q".to_owned(),
                separated,
            ),
        ] {
            let drawn = at(&content);
            assert!(
                agrees(drawn, want, 1),
                "{cell}; {content}: {drawn:?} against {want:?}"
            );
        }
    }
}

/// A black generation or undercolour removal that is not a function is the file's, and it is said.
///
/// Table 57 gives `/BG` and `/UCR` the type "function" and §10.4.2.4 makes both "defined as PDF
/// function dictionaries (see 7.10, "Functions")": `/FunctionType 7` is none of §7.10.1's types,
/// and an integer is not a function at all. Neither sets anything, so the paint below it is
/// separated with the pair in force — and a `DeviceRGB` paint into a `DeviceCMYK` group would be
/// drawn with functions the file did not state there (§11.7.5.3) — which is why both are reported,
/// once through `gs` and once through a shading pattern's own `/ExtGState` (Table 75).
#[test]
fn a_black_generation_that_is_not_a_function_is_reported_as_the_files() {
    let content = "/GX gs 1 0 0 rg 0 0 50 50 re f /Pattern cs /P scn 50 50 50 50 re f";
    let body = format!(
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
         2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n\
         3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] \
         /Group << /S /Transparency /CS /DeviceCMYK >> \
         /Resources << /ExtGState << /GX << /BG << /FunctionType 7 /Domain [0 1] >> >> >> \
         /Pattern << /P << /PatternType 2 /ExtGState << /UCR 3 >> \
         /Shading << /ShadingType 2 /ColorSpace /DeviceRGB /Coords [50 0 100 0] \
         /Function << /FunctionType 2 /Domain [0 1] /C0 [1 0 0] /C1 [0 0 1] /N 1 >> >> >> >> >> \
         /Contents 4 0 R >>\nendobj\n\
         4 0 obj\n<< /Length {} >>\nstream\n{content}\nendstream\nendobj\n",
        content.len() + 1
    );
    let drawn = interpret(assemble(&body));
    let reported: Vec<&str> = drawn
        .unsupported
        .iter()
        .filter_map(|item| match item {
            pdf_model::Unsupported::UnreadableBlackGeneration { detail } => Some(detail.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(
        reported,
        [
            "/GX: /BG is not a function: function type 7 is not implemented",
            "the pattern /P: /UCR is a value of type integer, not a function",
        ],
        "{:?}",
        drawn.unsupported
    );
}

/// §11.6.6, final paragraph: each Do invocation is composited as a separate group.
///
/// This detects reusing a previously composited group result (which contains its first
/// invocation's backdrop) as the second call's result. Reusing a backdrop-independent cached
/// rendering of group content is allowed, provided it is composited against the current
/// backdrop at each invocation.
#[test]
fn a_repeated_group_invocation_uses_its_new_backdrop() {
    let group = "/Group << /S /Transparency >>"; // non-isolated by Table 145 default
    let bbox = "[0 0 20 20]";
    let form = "/GN gs 0.5 g 0 0 20 20 re f"; // screen 50% gray against current backdrop

    let first_over_white = fixture(group, bbox, form, "1 g 0 0 100 100 re f /Fm Do");
    let opened = Document::open(first_over_white.clone()).expect("exact-xref fixture opens");
    assert!(!opened.was_recovered(), "the generated xref should be used");
    let white = interpret(first_over_white);
    assert!(white.is_complete(), "{:?}", white.unsupported);
    assert_eq!(
        pixel(&white, 10, 90),
        [255, 255, 255, 255],
        "Screen(white, 0.5 gray) remains white on the first invocation"
    );

    let after_black_overpaint = fixture(
        group,
        bbox,
        form,
        "1 g 0 0 100 100 re f /Fm Do 0 g 0 0 100 100 re f",
    );
    let opened = Document::open(after_black_overpaint.clone()).expect("exact-xref fixture opens");
    assert!(!opened.was_recovered(), "the generated xref should be used");
    let black = interpret(after_black_overpaint);
    assert!(black.is_complete(), "{:?}", black.unsupported);
    assert_eq!(
        pixel(&black, 10, 90),
        [0, 0, 0, 255],
        "the later full-page black paint covers the first invocation"
    );

    let two_bytes = fixture(
        group,
        bbox,
        form,
        "1 g 0 0 100 100 re f /Fm Do 0 g 0 0 100 100 re f /Fm Do",
    );
    let opened = Document::open(two_bytes.clone()).expect("exact-xref fixture opens");
    assert!(!opened.was_recovered(), "the generated xref should be used");
    let two = interpret(two_bytes);
    assert!(two.is_complete(), "{:?}", two.unsupported);
    assert_eq!(
        pixel(&two, 10, 90),
        [128, 128, 128, 255],
        "the second invocation screens gray against the then-current black backdrop"
    );
    assert_eq!(
        pixel(&two, 30, 90),
        [0, 0, 0, 255],
        "outside the form's BBox the page remains black"
    );
}
