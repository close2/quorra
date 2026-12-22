//! A soft mask in the graphics state: ISO 32000-2 §11.5 and §11.6.5.1, from the file down.
//!
//! `render-cpu/tests/all/soft_mask.rs` checks the arithmetic a mask value produces once it
//! exists. This file checks the half above it — the dictionary, the group, and where the
//! mask lands on the page — on documents written here rather than taken from a corpus, for
//! trap 8's reason: the corpus can only exercise what somebody happened to write, and three
//! of the four rules below are ones no corpus document distinguishes.
//!
//! Every expected value is derived from the clause and stated in the test that uses it. The
//! fixtures are 40-unit pages drawn at one pixel per unit, so a coordinate in the content
//! stream is a pixel.

#![expect(
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "test code: a malformed fixture or an out-of-range pixel should fail loudly, \
              and the fixtures are 40x40 pages where no index can overflow"
)]

use std::fmt::Write as _;

use pdf_render::{Rasterizer, TargetSpec};
use pdf_syntax::Document;
use render_cpu::CpuRasterizer;

/// Pixel budget, far above the 40×40 pages these tests build.
const GENEROUS: u64 = 1 << 30;

/// A one-page PDF whose content stream is `content`, with one `/ExtGState` named `/GS`.
///
/// `gstate` is what goes inside that dictionary and `group` is the content stream of the
/// form `XObject` its `/SMask` names, which is object 6 and always a transparency group
/// covering the left half of the page, blending in `/DeviceGray`.
fn page(gstate: &str, content: &str, group: &str) -> Vec<u8> {
    page_blending_in("/DeviceGray", gstate, content, group)
}

/// [`page`], with the mask group's own blending colour space named.
///
/// §11.6.5.1 makes that entry required for a luminosity mask — "the group attributes
/// dictionary shall contain a CS entry defining the colour space in which the compositing
/// computation is to be performed" — and §11.5.3 makes it decide the arithmetic, so it is
/// the parameter these fixtures vary.
fn page_blending_in(space: &str, gstate: &str, content: &str, group: &str) -> Vec<u8> {
    page_with_group_resources(space, gstate, content, "<< >>", group, &[])
}

/// [`page_blending_in`], with resources and extra objects for the mask group to name.
///
/// A group that draws an image or a shading needs both, and they are the two things §11.5.3's
/// second residue was about — colour that reaches the group already rasterised. `extra` is
/// appended after object 6, so the first of them is object 7.
fn page_with_group_resources(
    space: &str,
    gstate: &str,
    content: &str,
    group_resources: &str,
    group: &str,
    extra: &[Vec<u8>],
) -> Vec<u8> {
    let mut objects = vec![
        b"1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n".to_vec(),
        b"2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n".to_vec(),
        b"3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 40 40] \
          /Resources << /ExtGState << /GS 5 0 R >> >> /Contents 4 0 R >>\nendobj\n"
            .to_vec(),
        stream_object(4, "", content.as_bytes()),
        format!("5 0 obj\n<< /Type /ExtGState {gstate} >>\nendobj\n").into_bytes(),
        stream_object(
            6,
            &format!(
                "/Type /XObject /Subtype /Form /BBox [0 0 20 40] /Resources {group_resources} \
                 /Group << /Type /Group /S /Transparency /CS {space} >>"
            ),
            group.as_bytes(),
        ),
    ];
    objects.extend_from_slice(extra);
    assemble(&objects)
}

/// One numbered stream object, with the `/Length` its data actually has.
fn stream_object(number: usize, dict: &str, data: &[u8]) -> Vec<u8> {
    let mut out = format!(
        "{number} 0 obj\n<< {dict} /Length {} >>\nstream\n",
        data.len()
    )
    .into_bytes();
    out.extend_from_slice(data);
    out.extend_from_slice(b"\nendstream\nendobj\n");
    out
}

/// Assembles numbered objects into a file with a cross-reference table that points at them.
fn assemble(objects: &[Vec<u8>]) -> Vec<u8> {
    let mut out = b"%PDF-1.7\n".to_vec();
    let mut offsets = Vec::new();
    for object in objects {
        offsets.push(out.len());
        out.extend_from_slice(object);
    }
    let xref_at = out.len();
    let size = offsets.len().saturating_add(1);
    let mut trailer = String::new();
    let _ = writeln!(trailer, "xref\n0 {size}");
    trailer.push_str("0000000000 65535 f \n");
    for offset in &offsets {
        let _ = writeln!(trailer, "{offset:010} 00000 n ");
    }
    let _ = write!(
        trailer,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    out.extend_from_slice(trailer.as_bytes());
    out
}

/// Renders a fixture at one pixel per unit onto white, and requires it to draw completely.
fn render(bytes: Vec<u8>) -> pdf_render::Raster {
    let document = Document::open(bytes).expect("the fixture is a valid PDF");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    let interpretation = pdf_model::interpret(&document, &page);
    assert!(
        interpretation.is_complete(),
        "the fixture should draw completely: {:?}",
        interpretation.unsupported
    );
    let list = interpretation.display_list;
    let target = TargetSpec::for_page(&list, 1.0, GENEROUS).expect("valid target");
    CpuRasterizer::new()
        .rasterize(&list, target)
        .expect("supported")
}

/// The RGBA at a point given in PDF coordinates, whose y runs the other way from a raster's.
fn pixel(raster: &pdf_render::Raster, x: u32, y: u32) -> [u8; 4] {
    let row = raster.height.saturating_sub(1).saturating_sub(y);
    let at = ((row.saturating_mul(raster.width)).saturating_add(x) as usize).saturating_mul(4);
    [
        raster.data[at],
        raster.data[at + 1],
        raster.data[at + 2],
        raster.data[at + 3],
    ]
}

/// The red channel at a point, which is what a black object over white says about its mask.
///
/// Painting black through a mask of value `v` over white leaves `255 × (1 − v)` in every
/// channel, so one channel is the whole answer and reading it as a number keeps the
/// assertions in the units the clause is written in.
fn level(raster: &pdf_render::Raster, x: u32, y: u32) -> i32 {
    i32::from(pixel(raster, x, y)[0])
}

/// Asserts a level within one, which is what an eight-bit mask value can promise.
fn near(got: i32, want: i32, what: &str) {
    assert!(
        (got - want).abs() <= 1,
        "{what}: level {got} is more than one away from the clause's {want}"
    );
}

/// A luminosity mask masks by the grey its group paints, and by `/BC` outside its box.
///
/// §11.5.3 derives the mask from "the luminosity of the resulting colour" of the group
/// composited onto the `/BC` backdrop, and §11.6.5.1 gives the area outside the group's
/// bounding box the same treatment: "the mask value shall be derived by transforming the BC
/// colour to luminosity". The fixture's group is a `/DeviceGray` form whose `/BBox` covers
/// the left half of the page and which paints 0.25 grey over its left quarter and 1.0 over
/// the rest of the box; `/BC` is 0.5.
///
/// So a black rectangle drawn over the whole page through that mask leaves, left to right:
/// 75% of the white showing where the mask is 0.25, none where it is 1.0, and half where the
/// backdrop decides it.
#[test]
fn a_luminosity_mask_takes_the_groups_grey_and_the_backdrops_outside_it() {
    let raster = render(page(
        "/SMask << /Type /Mask /S /Luminosity /G 6 0 R /BC [0.5] >>",
        "q /GS gs 0 g 0 0 40 40 re f Q",
        "0.25 g 0 0 10 40 re f 1 g 10 0 10 40 re f",
    ));

    near(
        level(&raster, 5, 20),
        191,
        "a mask of 0.25 leaves 75% of white",
    );
    near(level(&raster, 15, 20), 0, "a mask of 1.0 paints the object");
    near(
        level(&raster, 30, 20),
        128,
        "outside the group's /BBox the mask is the backdrop's luminosity",
    );
}

/// `/TR` maps the derived value, and the identity is what its absence means.
///
/// §11.6.5.1, of `/TR`: "The value of the TR key in the `SoftMask` dictionary, which is a
/// transfer function, shall then be applied to the computed group alpha to produce the mask
/// values."
/// The function here is `1 − x`, written as a type 2 exponential with `C0 = 1` and `C1 = 0`,
/// so every expectation of the test above is inverted — including the one outside the
/// bounding box, which is the case §11.6.5.1 states separately and the one an implementation
/// forgets.
#[test]
fn a_transfer_function_maps_every_mask_value_including_the_one_outside_the_box() {
    let raster = render(page(
        "/SMask << /Type /Mask /S /Luminosity /G 6 0 R /BC [0.5] \
         /TR << /FunctionType 2 /Domain [0 1] /Range [0 1] /N 1 /C0 [1] /C1 [0] >> >>",
        "q /GS gs 0 g 0 0 40 40 re f Q",
        "0.25 g 0 0 10 40 re f 1 g 10 0 10 40 re f",
    ));

    near(level(&raster, 5, 20), 64, "1 - 0.25 paints three quarters");
    near(level(&raster, 15, 20), 255, "1 - 1.0 paints nothing at all");
    near(
        level(&raster, 30, 20),
        128,
        "1 - 0.5 outside the box is still half",
    );
}

/// An alpha mask reads the group's alpha and ignores its colour (§11.5.2).
///
/// The group paints two rectangles of the *same* black at two different constant alphas, so
/// a derivation that looked at colour or at luminosity would make both halves identical —
/// and would mask everything away, since black has no luminosity. `/BC` is deliberately
/// present and deliberately irrelevant: Table 142 says it "shall be consulted only if the
/// subtype S is Luminosity".
///
/// **The two alphas are defined in the group's own `/Resources`.** A fixture naming `/GA` and
/// `/GB` in a group whose `/Resources` defined neither would paint both fills opaque, mask both
/// halves identically at 1.0, and assert the same number twice about a difference that is not
/// in the file; a `gs` naming an undefined `/ExtGState` is reported rather than answered in
/// silence (ADR 0255), which is what makes that mistake visible.
#[test]
fn an_alpha_mask_reads_the_groups_alpha_and_ignores_its_colour() {
    let raster = render(page_with_group_resources(
        "/DeviceGray",
        "/SMask << /Type /Mask /S /Alpha /G 6 0 R /BC [1] >>",
        "q /GS gs 0 g 0 0 40 40 re f Q",
        "<< /ExtGState << /GA 7 0 R /GB 8 0 R >> >>",
        "/GA gs 0 g 0 0 10 40 re f /GB gs 0 g 10 0 10 40 re f",
        &[
            b"7 0 obj\n<< /Type /ExtGState /ca 0.25 >>\nendobj\n".to_vec(),
            b"8 0 obj\n<< /Type /ExtGState /ca 0.75 >>\nendobj\n".to_vec(),
        ],
    ));

    // §11.5.2: the mask value is the group's alpha, so black painted through it leaves
    // 255 × (1 − α) of the white behind it. Both fills are the same colour, so a derivation
    // reading colour or luminosity would give one number for both.
    near(
        level(&raster, 5, 20),
        191,
        "a group alpha of 0.25 leaves three quarters of the white",
    );
    near(
        level(&raster, 15, 20),
        64,
        "and 0.75 leaves a quarter of it, from the same black",
    );
    near(
        level(&raster, 30, 20),
        255,
        "outside the box an alpha mask is the transfer function of 0.0, whatever /BC says",
    );
}

/// `/SMask /None` removes the mask, and `q`/`Q` restores it.
///
/// §11.6.4.3: "The name None may be specified in place of a soft-mask dictionary, denoting
/// the absence of a soft mask. It shall also mean that any existing mask shall be removed
/// from the current graphics state." Paired fixtures compare a masked rectangle with one
/// painted after `/None`. A nested save/restore fixture then distinguishes the unmasked
/// inner mark from the masked paint after `Q`.
#[test]
fn none_removes_the_mask() {
    // Written out with its own cross-reference table, so that the second `/ExtGState` has an
    // offset and the file opens without the recovery scan a damaged table would ask for.
    let with_off = |content: &str| {
        assemble(&[
            b"1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n".to_vec(),
            b"2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n".to_vec(),
            b"3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 40 40] \
              /Resources << /ExtGState << /GS 5 0 R /Off 7 0 R >> >> /Contents 4 0 R >>\nendobj\n"
                .to_vec(),
            stream_object(4, "", content.as_bytes()),
            b"5 0 obj\n<< /Type /ExtGState /SMask << /Type /Mask /S /Luminosity /G 6 0 R /BC [0] >> >>\nendobj\n"
                .to_vec(),
            stream_object(
                6,
                "/Type /XObject /Subtype /Form /BBox [0 0 20 40] /Resources << >> \
                 /Group << /Type /Group /S /Transparency /CS /DeviceGray >>",
                b"1 g 0 0 20 40 re f",
            ),
            b"7 0 obj\n<< /Type /ExtGState /SMask /None >>\nendobj\n".to_vec(),
        ])
    };
    let opened = |bytes: Vec<u8>| {
        let document = Document::open(bytes.clone()).expect("the fixture is a valid PDF");
        assert!(
            !document.was_recovered(),
            "the fixture's cross-reference table is exact"
        );
        render(bytes)
    };

    // The control: the mask alone keeps the black off the right half, where its group painted
    // nothing and `/BC [0]` makes the mask zero.
    let masked = opened(with_off("q /GS gs 0 g 0 0 40 40 re f Q"));
    near(
        level(&masked, 5, 20),
        0,
        "under the mask the box is painted",
    );
    near(
        level(&masked, 30, 20),
        255,
        "and outside it the mask keeps the page white",
    );

    let raster = opened(with_off("q /GS gs /Off gs 0 g 0 0 40 40 re f Q"));
    near(
        level(&raster, 5, 20),
        0,
        "with the mask removed the black rectangle is solid",
    );
    near(level(&raster, 30, 20), 0, "everywhere, not only in the box");

    // /None is local to q/Q: the inner mark survives where the mask would hide it,
    // while the full-page paint after Q is again masked on the right half.
    let restored = opened(with_off(
        "/GS gs q /Off gs 0 g 25 0 5 40 re f Q 0 g 0 0 40 40 re f",
    ));
    near(
        level(&restored, 5, 20),
        0,
        "restored mask permits the left half",
    );
    near(
        level(&restored, 27, 20),
        0,
        "None permits the inner mark outside the mask",
    );
    near(
        level(&restored, 35, 20),
        255,
        "Q restores the mask for the later full-page paint",
    );
}

/// A mask is fixed where the `gs` established it, not where the object is painted.
///
/// §11.6.5.1: "The mask's coordinate system shall be defined by concatenating the
/// transformation matrix specified by the Matrix entry in the transparency group's form
/// dictionary … with the current transformation matrix at the moment the soft mask is
/// established in the graphics state with the gs operator." The fixture translates the
/// coordinate system by 20 units *after* the `gs`, so a mask that moved with the object
/// would cover the right half of the page instead of the left.
#[test]
fn the_masks_coordinate_system_is_the_one_in_force_at_the_gs() {
    let raster = render(page(
        "/SMask << /Type /Mask /S /Luminosity /G 6 0 R /BC [0] >>",
        "q /GS gs 1 0 0 1 20 0 cm 0 g -20 0 40 40 re f Q",
        "1 g 0 0 20 40 re f",
    ));

    near(
        level(&raster, 5, 20),
        0,
        "the mask's white half is where the gs left it",
    );
    near(
        level(&raster, 30, 20),
        255,
        "and the black backdrop still masks the other half away",
    );
}

/// A shading pattern inside a mask's group lands in the *group's* default space.
///
/// §8.7.2 says where a pattern's matrix maps to, and names the form `XObject` case outright:
///
/// > Similarly, if a pattern is used within a form XObject (see 8.10, "Form XObjects" ), the
/// > pattern matrix maps pattern space to the form's default user space (that is, the form
/// > coordinate space at the time the form is painted with the Do operator).
///
/// A soft mask's `/G` is a form `XObject`; what stands in for its `Do` is §11.6.5.1's sentence
/// quoted two tests above — the group's `/Matrix` concatenated with the transform at the `gs`.
/// So a pattern used inside the group maps through *that*, not through the page's default
/// space, and the two differ on any page that scales its own content before setting a mask.
///
/// The fixture halves the coordinate system, then masks a black rectangle covering the page
/// with a group whose whole content is a `/DeviceGray` axial pattern running black at
/// pattern-space `x = 0` to white at `x = 40`, extended both ways. Through the mask's own
/// space that gradient occupies device x 0 to 20, and a pixel is sampled at its centre:
///
/// - pixel 10's centre is device x 10.5, which the mask's space puts at pattern x 21, so the
///   mask is 21⁄40 and black over white leaves 255 × (1 − 0.525) = 121;
/// - pixel 30's centre is past the axis, where the extension has taken the mask to 1.0, so
///   the black is painted whole and the level is 0.
///
/// Read in the page's default space instead, the same gradient would occupy device x 0 to 40
/// and the same two centres would give 188 and 61 — silently, on `5589519.pdf` of the `SafeDocs`
/// crawl (ADR 0456).
#[test]
fn a_pattern_in_a_mask_group_maps_through_the_groups_own_default_space() {
    let raster = render(page_with_a_patterned_mask_group(
        "q 0.5 0 0 0.5 0 0 cm /GS gs 0 g 0 0 80 80 re f Q",
    ));

    near(
        level(&raster, 10, 20),
        121,
        "the gradient's midpoint is where the mask's own space puts it",
    );
    near(
        level(&raster, 30, 20),
        0,
        "and past the axis the extension has taken the mask to one",
    );
}

/// The fixture for [`a_pattern_in_a_mask_group_maps_through_the_groups_own_default_space`].
///
/// Object 6 is the mask group, object 7 the shading pattern it names. The group's `/BBox` and
/// the rectangle it fills are stated large enough to cover the page under any of the
/// transforms the test distinguishes, so what the assertions read is the pattern's placement
/// and nothing else.
fn page_with_a_patterned_mask_group(content: &str) -> Vec<u8> {
    let group = b"/Pattern cs /Sh scn 0 0 80 80 re f";
    assemble(&[
        b"1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n".to_vec(),
        b"2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n".to_vec(),
        b"3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 40 40] \
          /Resources << /ExtGState << /GS 5 0 R >> >> /Contents 4 0 R >>\nendobj\n"
            .to_vec(),
        stream_object(4, "", content.as_bytes()),
        b"5 0 obj\n<< /Type /ExtGState \
          /SMask << /Type /Mask /S /Luminosity /G 6 0 R /BC [0] >> >>\nendobj\n"
            .to_vec(),
        stream_object(
            6,
            "/Type /XObject /Subtype /Form /BBox [0 0 80 80] \
             /Resources << /Pattern << /Sh 7 0 R >> >> \
             /Group << /Type /Group /S /Transparency /CS /DeviceGray >>",
            group,
        ),
        b"7 0 obj\n<< /Type /Pattern /PatternType 2 /Matrix [1 0 0 1 0 0] \
          /Shading << /ShadingType 2 /ColorSpace /DeviceGray /Coords [0 0 40 0] \
          /Extend [true true] \
          /Function << /FunctionType 2 /Domain [0 1] /C0 [0] /C1 [1] /N 1 >> >> >>\nendobj\n"
            .to_vec(),
    ])
}

/// §8.6.8's uncoloured restriction does not reach inside a soft mask's group.
///
/// The clause restricts colour operators in a `d1` glyph description and "\[i]n the content
/// stream of an uncoloured tiling pattern (see 8.7.3.3, "Uncoloured tiling patterns") and to
/// all other content streams invoked from within the uncoloured tiling pattern stream", and says
/// why one sentence earlier: the restriction is for "graphical figures whose colours shall be
/// specified separately each time they are used". A soft mask is not one. It carries no colour
/// to the page — §11.6.5.2 turns the group's result into a luminosity and uses it as *alpha* — so
/// NOTE 1's reason for exempting a stencil applies word for word, and the restriction is
/// destructive rather than neutral here: a `/Luminosity` mask's values **are** its group's
/// colours.
///
/// The fixture is an uncoloured tiling pattern whose cell is a `gs` naming a luminosity mask and
/// one filled rectangle. §8.6.8's list of `gs` entries that cell ignores names no transparency
/// entry, so the mask applies; its group paints mid grey, so the cell's black must come out
/// about half strength. With the flag leaking into the group, its `0.5 g` would be ignored, the
/// group would paint its initial black, and the mask would come out **zero** — the fill gone,
/// in silence. (`issue19634.pdf` put the same `gs` in a `d1` glyph description, where Table 111
/// has a transparency parameter ignored outright: the second half below, and ADR 2812.)
#[test]
fn a_soft_mask_group_is_not_bound_by_an_uncoloured_glyphs_restriction() {
    let mask = || {
        vec![
            b"5 0 obj\n<< /Type /ExtGState /SMask << /Type /Mask /S /Luminosity /G 6 0 R >> \
              >>\nendobj\n"
                .to_vec(),
            stream_object(
                6,
                "/Type /XObject /Subtype /Form /BBox [0 0 1000 1000] \
                 /Group << /Type /Group /S /Transparency /CS /DeviceGray >>",
                b"0.5 g 0 0 1000 1000 re f",
            ),
        ]
    };
    let mut patterned = vec![
        b"1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n".to_vec(),
        b"2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n".to_vec(),
        b"3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 40 40] \
          /Resources << /ColorSpace << /CsP [/Pattern /DeviceGray] >> /Pattern << /P1 7 0 R >> >> \
          /Contents 4 0 R >>\nendobj\n"
            .to_vec(),
        stream_object(4, "", b"/CsP cs 0 /P1 scn 0 0 40 40 re f"),
    ];
    patterned.extend(mask());
    patterned.push(stream_object(
        7,
        "/Type /Pattern /PatternType 1 /PaintType 2 /TilingType 1 /BBox [0 0 40 40] \
         /XStep 40 /YStep 40 /Resources << /ExtGState << /GS 5 0 R >> >>",
        b"/GS gs 0 0 40 40 re f",
    ));
    let raster = render(assemble(&patterned));
    // Black through a mask of 0.5 over white is 128; a mask whose group lost its fill is 0,
    // and paints nothing.
    near(
        level(&raster, 20, 20),
        128,
        "the uncoloured cell is painted at the mask's own value",
    );

    let mut glyph = vec![
        b"1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n".to_vec(),
        b"2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n".to_vec(),
        b"3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 40 40] \
          /Resources << /Font << /FT3 7 0 R >> >> /Contents 4 0 R >>\nendobj\n"
            .to_vec(),
        stream_object(4, "", b"BT /FT3 40 Tf 0 0 0 rg 0 10 Td (a) Tj ET"),
    ];
    glyph.extend(mask());
    glyph.extend([
        b"7 0 obj\n<< /Type /Font /Subtype /Type3 /FontBBox [0 0 1000 1000] \
          /FontMatrix [0.001 0 0 0.001 0 0] /CharProcs 9 0 R /Encoding 8 0 R \
          /FirstChar 97 /LastChar 97 /Widths [1000] \
          /Resources << /ExtGState << /GS 5 0 R >> >> >>\nendobj\n"
            .to_vec(),
        b"8 0 obj\n<< /Type /Encoding /Differences [97 /box] >>\nendobj\n".to_vec(),
        b"9 0 obj\n<< /box 10 0 R >>\nendobj\n".to_vec(),
        stream_object(
            10,
            "",
            b"1000 0 0 0 1000 1000 d1\n/GS gs\n0 0 1000 1000 re f",
        ),
    ]);
    let raster = render(assemble(&glyph));
    // ISO 32000-2 §9.6.4, Table 111, `d1`: the description "should not execute any operators
    // that set the colour (or other colour-related parameters including transparency) in the
    // graphics state; any use of such operators shall be ignored". The `gs`'s soft mask is such
    // a parameter, so the glyph paints in full.
    near(
        level(&raster, 20, 30),
        0,
        "a d1 glyph ignores the soft mask its gs sets",
    );
}

/// §11.5.3's luminosity is computed in the space the group's `/CS` names, not in the device's.
///
/// §11.6.5.1 makes that entry "the colour space in which the compositing computation is to be
/// performed", and §11.5.3 then converts the result: "For device colour spaces, convert the
/// colour to `DeviceGray` by implementation-defined means and use the resulting gray value as
/// the luminosity". §10.4.2.3 states those means for `DeviceCMYK`, and its formula is the one
/// §11.5.3's EXAMPLE 2 prints —
/// `gray = 1 − min(1, 0.3 × cyan + 0.59 × magenta + 0.11 × yellow + black)`.
///
/// The fixture's mask group blends in `/DeviceCMYK` and paints three colours whose grey levels
/// the clause fixes exactly:
///
/// | `k` operands | ink | `gray` | black through it, over white |
/// |---|---|---|---|
/// | `0 0 0 1` (process black) | 1.00 | 0.00 | 255 — nothing painted |
/// | `0 0 0 0` (no ink at all)  | 0.00 | 1.00 | 0 — painted solid |
/// | `0 0 0 0.5`                | 0.50 | 0.50 | 128 |
///
/// **The first row is what this test exists for.** A group composited on the device's three
/// components would send process black through this tree's `DeviceCMYK` → RGB table (ADR 0009)
/// to `(28, 27, 26)` and back as a mask value of 27 — content its producer had masked away,
/// faintly there at 10.6%. The clause's own arithmetic gives 0 (ADR 0217).
#[test]
fn a_cmyk_mask_group_takes_its_luminosity_from_the_clauses_own_formula() {
    let raster = render(page_blending_in(
        "/DeviceCMYK",
        "/SMask << /Type /Mask /S /Luminosity /G 6 0 R /BC [0 0 0 1] >>",
        "q /GS gs 0 g 0 0 40 40 re f Q",
        "0 0 0 1 k 0 0 7 40 re f  0 0 0 0 k 7 0 6 40 re f  0 0 0 0.5 k 13 0 7 40 re f",
    ));

    near(
        level(&raster, 3, 20),
        255,
        "1 - min(1, 1) = 0 masks process black away entirely",
    );
    near(level(&raster, 10, 20), 0, "1 - min(1, 0) = 1 paints it all");
    near(level(&raster, 16, 20), 128, "1 - min(1, 0.5) = 0.5");
    near(
        level(&raster, 30, 20),
        255,
        "outside the /BBox, /BC [0 0 0 1] is the same process black and the same 0",
    );
}

/// An absent `/BC` in a `DeviceCMYK` group is process black, and process black masks fully.
///
/// Table 142 gives `/BC` the default "the colour space's initial value, representing black",
/// and §8.6.8 makes that `[0.0 0.0 0.0 1.0]` for `DeviceCMYK` — one whole unit of §10.4.2.3's
/// ink, so a grey level of exactly 0. `issue14200.pdf` is the corpus's witness: a mask group
/// whose content stream is `q Q` and whose `/BC` is absent, so its mask is that one number
/// everywhere.
#[test]
fn an_absent_backdrop_in_a_cmyk_group_masks_everything_away() {
    let raster = render(page_blending_in(
        "/DeviceCMYK",
        "/SMask << /Type /Mask /S /Luminosity /G 6 0 R >>",
        "q /GS gs 0 g 0 0 40 40 re f Q",
        "",
    ));

    for x in [3, 10, 16, 30] {
        near(
            level(&raster, x, 20),
            255,
            "an empty group over the default backdrop masks the whole page",
        );
    }
}

/// A grey painted in a `DeviceCMYK` group is the same mask value as in a `DeviceGray` one.
///
/// Worth a test rather than an assumption, because it is the reason this tree needs no
/// conversion from a painted colour's space into the group's. §10.4.2.3 sends a grey `g` to
/// `(0, 0, 0, 1 − g)` and back to `1 − min(1, 1 − g) = g`; §10.4.2.4 sends an RGB colour
/// through a black generation whose every term cancels, because §10.4.2.3's three weights sum
/// to 1. So the two fixtures below differ in one name and in nothing a mask can see.
///
/// **To within one level of 255, which is the whole of what the scaled channel costs.** A
/// `DeviceCMYK` group's channel carries `1 − ink ÷ 2` so that §10.4.2.3's `min` can wait for
/// the compositing (`InkScale`, ADR 0220), and eight bits of that recover the ink in steps of
/// `2 ÷ 255`; a `DeviceGray` group's channel is unscaled because §11.6.6's conversion *into*
/// that space has already applied the `min`. `near` is the assertion, and it is the same one
/// level every other line in this file allows an eight-bit mask.
#[test]
fn a_grey_masks_the_same_whichever_of_the_two_device_spaces_the_group_blends_in() {
    let group = "0.25 g 0 0 10 40 re f 1 g 10 0 10 40 re f";
    let content = "q /GS gs 0 g 0 0 40 40 re f Q";
    let state = "/SMask << /Type /Mask /S /Luminosity /G 6 0 R /BC [0.5] >>";
    let grey = render(page_blending_in("/DeviceGray", state, content, group));
    let cmyk = render(page_blending_in(
        "/DeviceCMYK",
        "/SMask << /Type /Mask /S /Luminosity /G 6 0 R /BC [0 0 0 0.5] >>",
        content,
        group,
    ));

    for x in [5, 15, 30] {
        near(
            level(&cmyk, x, 20),
            level(&grey, x, 20),
            &format!("the same grey artwork masks the same at x = {x}"),
        );
    }
    near(
        level(&cmyk, 5, 20),
        191,
        "a mask of 0.25 leaves 75% of white",
    );
    near(
        level(&cmyk, 30, 20),
        128,
        "/BC [0 0 0 0.5] is a grey of 0.5",
    );
}

/// Half-covered artwork over registration black: §10.4.2.3's `min` waits for the compositing.
///
/// §11.5.3 composites the group with its backdrop *first* and takes the luminosity of the
/// result, and §10.4.2.3's conversion to a grey level ends in `min(1.0, …)`. A `DeviceCMYK`
/// colour can weigh two whole units of ink — `/BC [1 1 1 1]`, registration black, is exactly
/// that — so a rendered channel holding `0..=1` cannot carry the group's arithmetic unless it
/// is scaled, which `pdf_model::colour::InkScale` is (ADR 0220).
///
/// The fixture is the whole of the departure in one page. The group paints `0 0 0 0 k`, no
/// ink at all, at a constant alpha of 0.5 over a backdrop weighing 2.0, so:
///
/// - the clause gives `1 − min(1, 0.5 × 0 + 0.5 × 2) = 0`, and the page keeps its white;
/// - clamping each colour before the mixing gives `0.5 × 1 + 0.5 × 0 = 0.5`, a mask of 128,
///   and half the page's black — which is what this tree drew until this round, and which
///   putting the old route back still draws.
///
/// That is the closed form `(1 − α) · e` at its widest: `e` is one whole unit of ink and `α`
/// is a half, so the two answers are 127 of 255 apart.
#[test]
fn half_covered_artwork_over_registration_black_is_clamped_after_the_compositing() {
    let raster = render(page_with_group_resources(
        "/DeviceCMYK",
        "/SMask << /Type /Mask /S /Luminosity /G 6 0 R /BC [1 1 1 1] >>",
        "q /GS gs 0 g 0 0 40 40 re f Q",
        "<< /ExtGState << /GA 7 0 R >> >>",
        "q /GA gs 0 0 0 0 k 0 0 20 40 re f Q",
        &[b"7 0 obj\n<< /Type /ExtGState /ca 0.5 >>\nendobj\n".to_vec()],
    ));

    for x in [5, 15] {
        near(
            level(&raster, x, 20),
            255,
            "half of no ink over two units of it still weighs one whole unit",
        );
    }
    near(
        level(&raster, 30, 20),
        255,
        "and outside the /BBox the backdrop's own two units mask everything away",
    );
}

/// A `DeviceCMYK` image inside a mask group is decoded into the group's own components.
///
/// §11.6.6 makes the group's `/CS` "[t]he colour space into which colours shall be converted
/// when painted into the group", and §11.6.2 is explicit that an image's samples are colours
/// like any other: an object's source colour "shall be specified in the same way as in the
/// opaque imaging model: by means of the current colour in the graphics state or the source
/// samples in an image". So a sample has to reach the mask in the quantity §11.5.3
/// composites, and until this round it reached it as RGB — which for `DeviceCMYK` is a
/// different number, because this tree's route to a pixel is a table of ink appearances
/// (ADR 0009) and §10.4.2.3 weighs the four components directly.
///
/// The image is two samples wide over the group's whole box: pure cyan, then no ink at all.
/// §10.4.2.3 weighs cyan at `0.3` and gives it the grey level `0.7`, so the left half of the
/// page keeps 30% of its black — `255 − 179`, and the mask arrives at 179 rather than 178
/// because the group's channel carries `1 − ink ÷ 2` and eight bits of that is a step of two.
/// The right half is a whole unit of no ink at all: `1 − min(1, 0) = 1`, and nothing masked.
///
/// **Cyan rather than process black, and the reason is worth the sentence.** Both routes send
/// process black to a mask of zero — this tree renders it as `(28, 27, 26)`, whose §10.4.2.2
/// grey is 27, and a `DeviceCMYK` group's scaled channel then crushes 27 to nothing — so it
/// would pass whichever route drew it. Cyan separates them: this tree renders it as the
/// press's `(0, 159, 228)` (ADR 6517), whose §10.4.2.2 grey,
/// `0.3 × 0 + 0.59 × 0.624 + 0.11 × 0.894`, is 0.466 against §10.4.2.3's 0.7, and that
/// difference survives the scaled channel, which is why the check is worth having on this
/// colour.
#[test]
fn a_cmyk_image_in_a_mask_group_is_decoded_into_the_groups_own_components() {
    let mut image = b"7 0 obj\n<< /Type /XObject /Subtype /Image /Width 2 /Height 1 \
          /ColorSpace /DeviceCMYK /BitsPerComponent 8 /Length 8 >>\nstream\n"
        .to_vec();
    image.extend_from_slice(&[255, 0, 0, 0, 0, 0, 0, 0]);
    image.extend_from_slice(b"\nendstream\nendobj\n");

    let raster = render(page_with_group_resources(
        "/DeviceCMYK",
        "/SMask << /Type /Mask /S /Luminosity /G 6 0 R /BC [0 0 0 1] >>",
        "q /GS gs 0 g 0 0 40 40 re f Q",
        "<< /XObject << /Im 7 0 R >> >>",
        "q 20 0 0 40 0 0 cm /Im Do Q",
        &[image],
    ));

    near(
        level(&raster, 5, 20),
        76,
        "cyan weighs 0.3 of a unit of ink and leaves a mask of 0.7",
    );
    near(
        level(&raster, 15, 20),
        0,
        "and a sample of no ink at all masks nothing",
    );
    near(
        level(&raster, 30, 20),
        255,
        "while /BC's one whole unit masks everything outside the box",
    );
}

/// A `DeviceCMYK` shading inside a `/DeviceGray` mask group is sampled the same way.
///
/// The second half of the same rule, and the corpus's own shape:
/// `bug1703683_page2_reduced.pdf` draws a `/DeviceN` shading whose alternate rests on
/// `DeviceCMYK` inside a `/DeviceGray` luminosity mask group, and `issue13520.pdf` draws two
/// more. A shading's colours reach a display list as a [`pdf_render::Ramp`] — 256 evaluations
/// of §8.7.4.5.3's function — so the conversion happens once per stop and has to happen in
/// the group's quantity for the same reason an image's samples do.
///
/// The ramp runs from no ink to pure cyan across the group's twenty units, so at a pixel whose
/// centre is at parameter `t` the ink is `0.3 × t` and §10.4.2.3's grey level is `1 − 0.3 t`.
/// A black page through that mask therefore keeps `255 × 0.3 t` of nothing — `76.5 t` — and
/// the three columns below are that arithmetic at `t = 0.025`, `0.525` and `0.975`.
///
/// **The old route is far away rather than nearby**, which is what makes this a measurement:
/// cyan renders as the press's `(0, 159, 228)` at full tint (ADR 6517), whose §10.4.2.2 grey is
/// 0.466 against §10.4.2.3's 0.7. Between paper and that corner the table is linear, so the old
/// route's grey is `1 − 0.534 t`, and it would draw the middle column at `255 × 0.534 × 0.525`,
/// about 71, instead of 40.
#[test]
fn a_cmyk_shading_in_a_grey_mask_group_is_sampled_into_the_groups_own_components() {
    let extra = vec![
        b"7 0 obj\n<< /ShadingType 2 /ColorSpace /DeviceCMYK /Coords [0 0 20 0] \
          /Extend [true true] /Function 8 0 R >>\nendobj\n"
            .to_vec(),
        b"8 0 obj\n<< /FunctionType 2 /Domain [0 1] /C0 [0 0 0 0] /C1 [1 0 0 0] /N 1 >>\nendobj\n"
            .to_vec(),
    ];
    let raster = render(page_with_group_resources(
        "/DeviceGray",
        "/SMask << /Type /Mask /S /Luminosity /G 6 0 R /BC [0] >>",
        "q /GS gs 0 g 0 0 40 40 re f Q",
        "<< /Shading << /Sh 7 0 R >> >>",
        "q 0 0 20 40 re W n /Sh sh Q",
        &extra,
    ));

    for (x, expected) in [(0, 2), (10, 40), (19, 75)] {
        near(
            level(&raster, x, 20),
            expected,
            &format!("76.5 × t of the page survives a mask of 1 − 0.3 t at x = {x}"),
        );
    }
    near(
        level(&raster, 30, 20),
        255,
        "and /BC [0] is a whole unit of ink, which masks everything outside the box",
    );
}

/// A blend mode inside a `DeviceCMYK` mask group is composited in the group's four components and
/// is not reported (ADR 1342); `tests/blended_cmyk_mask.rs` holds the pixels to the clause.
///
/// `note_blended_luminosity`'s condition derives from §11.3.5.2 — one weighted channel cannot hold
/// four separable ones — and it now names only a blend `crate::soft_mask`'s walk of the group's
/// resources did not see before the run. Two overlapping marks inside the group, the upper one
/// `/Multiply` from the group's own resources: not reported.
///
/// The same group blending in `/DeviceGray` is not reported either, and there the reason is the
/// channel: it is the group's one component in additive form, so a separable blend function
/// applied to it is the clause's own arithmetic.
#[test]
fn a_blend_mode_in_a_four_component_mask_group_is_composited_there_and_not_reported() {
    let group = "q 0 0 0 0.2 k 0 0 20 40 re f /GB gs 0 0 0 0.8 k 0 0 20 20 re f Q";
    let grey_group = "q 0.8 g 0 0 20 40 re f /GB gs 0.2 g 0 0 20 20 re f Q";
    let multiply = b"7 0 obj\n<< /Type /ExtGState /BM /Multiply >>\nendobj\n".to_vec();

    let cmyk = reports(page_with_group_resources(
        "/DeviceCMYK",
        "/SMask << /Type /Mask /S /Luminosity /G 6 0 R /BC [0 0 0 1] >>",
        "q /GS gs 0 g 0 0 40 40 re f Q",
        "<< /ExtGState << /GB 7 0 R >> >>",
        group,
        std::slice::from_ref(&multiply),
    ));
    assert!(
        !cmyk
            .iter()
            .any(|detail| detail.contains("blends in a space of four components")),
        "a /Multiply inside a /DeviceCMYK mask group is composited in its four components, and \
         got {cmyk:?}"
    );

    let grey = reports(page_with_group_resources(
        "/DeviceGray",
        "/SMask << /Type /Mask /S /Luminosity /G 6 0 R /BC [0] >>",
        "q /GS gs 0 g 0 0 40 40 re f Q",
        "<< /ExtGState << /GB 7 0 R >> >>",
        grey_group,
        &[multiply],
    ));
    assert!(
        !grey
            .iter()
            .any(|detail| detail.contains("blends in a space of")),
        "one component in additive form blends exactly, and got {grey:?}"
    );
}

/// A fixture whose mask group paints one `/Multiply` rectangle over its whole box.
///
/// The group is non-isolated, which is Table 145's default for an absent `/I`, and `subtype` and
/// `backdrop` are the mask dictionary's `/S` and `/BC`. The group paints the grey `source`
/// through `/GB`, an `/ExtGState` with `/BM /Multiply`, and the page paints black through the
/// mask over white, so the red channel at a point is `255 × (1 − mask)` (see [`level`]).
fn multiply_mask_page(subtype: &str, backdrop: &str, source: &str) -> Vec<u8> {
    page_with_group_resources(
        "/DeviceGray",
        &format!("/SMask << /Type /Mask /S /{subtype} /G 6 0 R /BC [{backdrop}] >>"),
        "q /GS gs 0 g 0 0 40 40 re f Q",
        "<< /ExtGState << /GB 7 0 R >> >>",
        &format!("/GB gs {source} g 0 0 20 40 re f"),
        &[b"7 0 obj\n<< /Type /ExtGState /BM /Multiply >>\nendobj\n".to_vec()],
    )
}

/// A non-isolated luminosity mask group multiplies onto its `/BC` backdrop.
///
/// ISO 32000-2 §11.6.5.1, of a luminosity mask's group G: it "shall be composited with a fully
/// opaque backdrop whose colour is everywhere defined by the softmask dictionary's BC entry."
/// Table 145 makes an absent `/I` false, and "if false , they
/// shall be composited against the group's backdrop." So a `/Multiply` element of the grey 0.5
/// is blended with that backdrop (§11.3.5.2, `B(cb, cs) = cb × cs`): over a black `/BC` the
/// result is black and the mask is 0, over a white one it is the grey and the mask is 0.5. Read
/// as an isolated group's, the element would blend with nothing and the mask would be 0.5 over
/// both, which is what the page below tells apart; and the page is reported complete, because
/// the backdrop is stated in the mask's list and no element blends with one it excludes.
#[test]
fn a_non_isolated_luminosity_mask_group_blends_with_its_backdrop_and_is_not_reported() {
    let over_black = multiply_mask_page("Luminosity", "0", "0.5");
    assert!(
        reports(over_black.clone()).is_empty(),
        "the backdrop is drawn, so nothing is left to report"
    );
    near(
        level(&render(over_black), 10, 20),
        255,
        "Multiply over a black /BC is black, so the mask is 0 and the page keeps its white",
    );

    near(
        level(
            &render(multiply_mask_page("Luminosity", "1", "0.5")),
            10,
            20,
        ),
        128,
        "Multiply over a white /BC is the source, so the mask is 0.5",
    );
    near(
        level(
            &render(multiply_mask_page("Luminosity", "0", "0.5")),
            30,
            20,
        ),
        255,
        "outside the group's /BBox the mask is the backdrop's luminosity, 0 for a black /BC",
    );
}

/// An alpha mask group has no colour for a backdrop to change, and nothing is reported.
///
/// ISO 32000-2 §11.6.5.1, of an alpha mask's group G: it "shall be evaluated to compute a group
/// alpha only." A blend function moves a colour and never an
/// alpha (§11.3.5), so the `/Multiply` rectangle's alpha is 1.0 over its box whatever sits
/// under it, and the mask is 1.0 there: the black rectangle is painted in full.
#[test]
fn a_non_isolated_alpha_mask_group_with_a_blend_is_not_reported_and_keeps_its_alpha() {
    let page = multiply_mask_page("Alpha", "0", "0.5");
    assert!(
        reports(page.clone()).is_empty(),
        "an alpha mask is computed without colour, so no blend can disagree with it"
    );
    near(
        level(&render(page), 10, 20),
        0,
        "the group's alpha is 1.0 inside its box, so the mask paints the object",
    );
}

/// A mask group with no `/BBox` has no extent to put a backdrop in, and keeps its report.
///
/// §11.6.5.1 gives the backdrop to the group; a `/BBox` bounds the group (Table 93) and the
/// fill that states the backdrop is bounded by it. Without one the list cannot say it, so the
/// departure is reported: the mask is evaluated on transparency and the `/Multiply`
/// element has no backdrop to blend with.
#[test]
fn a_mask_group_without_a_bbox_is_still_reported_as_a_non_isolated_blend() {
    // `/Bbox` is `/BBox` spelled so that the key is absent and every byte offset stays put.
    let bytes = String::from_utf8(multiply_mask_page("Luminosity", "0", "0.5"))
        .expect("the fixture is ASCII")
        .replace("/BBox [0 0 20 40]", "/Bbox [0 0 20 40]")
        .into_bytes();
    let reported = reports(bytes);
    assert!(
        reported
            .iter()
            .any(|detail| detail.contains("non-isolated, and an element blends")),
        "got {reported:?}"
    );
}

/// A `B` in a `DeviceCMYK` mask group whose portions differ only in black keeps the mask's pair.
///
/// A mask group naming four components is run once per plane and §11.5.3's `Y` read off the
/// pair (§11.4.7, ADR 0857). §11.7.4.4 makes the fill and stroke of one `B` a knockout group,
/// and under `/BM /Darken` the construction that moves the mode to the group's `Do` is exact only
/// where the portions are one colour in the group's space — which each run judged on its own
/// plane, so `0 0 0 0.3 k` and `0 0 0 0.7 K` were one colour to the chromatic run and two to the
/// black one, the runs parted, and the mask's luminosity was taken on the device instead with a
/// report (ADR 1657). §11.4.6 says what the group shows — "only the topmost object enclosing the
/// point shall contribute" — so the mask is the fill's alone inside the stroke and the stroke's
/// alone where the stroke lies over the fill; each is held to a fixture that paints that portion
/// by itself.
#[test]
fn a_b_in_a_four_component_mask_group_keeps_the_pair_when_its_portions_differ_only_in_black() {
    let darken = b"7 0 obj\n<< /Type /ExtGState /BM /Darken >>\nendobj\n".to_vec();
    let masked = |group: &str| {
        // Isolated, so that a portion painted by itself under `/BM /Darken` blends with the
        // group's transparent backdrop (§11.4.5) rather than with one a mask's raster excludes.
        render(page_with_group_resources(
            "/DeviceCMYK /I true",
            "/SMask << /Type /Mask /S /Luminosity /G 6 0 R /BC [0 0 0 1] >>",
            "q /GS gs 0 g 0 0 40 40 re f Q",
            "<< /ExtGState << /GD 7 0 R >> >>",
            &format!("0 0 0 0 k 0 0 20 40 re f /GD gs 4 w {group}"),
            std::slice::from_ref(&darken),
        ))
    };
    let both = masked("0 0 0 0.3 k 0 0 0 0.7 K 4 4 12 32 re B");
    let fill = masked("0 0 0 0.3 k 4 4 12 32 re f");
    let stroke = masked("0 0 0 0.7 K 4 4 12 32 re S");
    // (10, 20) is inside the stroke; (5, 20) is the stroke's inner half, over the fill.
    assert_eq!(
        level(&both, 10, 20),
        level(&fill, 10, 20),
        "the fill alone inside"
    );
    assert_eq!(
        level(&both, 5, 20),
        level(&stroke, 5, 20),
        "the stroke alone over the fill"
    );
    assert_ne!(
        level(&stroke, 5, 20),
        level(&fill, 5, 20),
        "and the two portions are told apart there, by their black alone"
    );
}

/// Every departure a fixture's page one reports, as the sentences they are worded in.
fn reports(bytes: Vec<u8>) -> Vec<String> {
    let document = Document::open(bytes).expect("the fixture is a valid PDF");
    let page = pdf_model::Pages::new(&document).get(0).expect("page one");
    pdf_model::interpret(&document, &page)
        .unsupported
        .iter()
        .map(|item| format!("{item:?}"))
        .collect()
}

/// A mask group whose `/CS` yields no space is said, as one that states none is.
///
/// §11.6.5.1: a luminosity mask's group "shall contain a CS entry defining the colour space in
/// which the compositing computation is to be performed", and Table 142 counts `/BC`'s numbers by
/// that space. A name no family and no resource gives is neither, so the group is composited in a
/// space the file did not choose and its backdrop is lost: both belong on the page's report.
#[test]
fn a_luminosity_groups_unreadable_colour_space_is_reported_with_its_backdrop() {
    let reported = |space: &str, backdrop: &str| {
        reports(page_blending_in(
            space,
            &format!("/SMask << /Type /Mask /S /Luminosity /G 6 0 R {backdrop} >>"),
            "/GS gs 0 g 0 0 40 40 re f",
            "1 g 0 0 10 40 re f",
        ))
        .concat()
    };
    let both = reported("/NoSuchSpace", "/BC [1]");
    assert!(
        both.contains("a /CS that gives no colour space") && both.contains("its /BC is not read"),
        "{both}"
    );
    let space_alone = reported("/NoSuchSpace", "");
    assert!(
        space_alone.contains("a /CS that gives no colour space") && !space_alone.contains("/BC"),
        "{space_alone}"
    );
    assert_eq!(reported("/DeviceGray", "/BC [1]"), "", "the control");
}

/// A mask group that states no `/Resources` is read against the **page's** dictionary.
///
/// §7.8.3's page fallback, quoted as ISO 32000-2:2020 printed it — a fourth bullet that Errata
/// Collection 3 Issue #128 retired into the informative NOTE 3 now in its place, which names the
/// same dictionary (`doc/errata-read.md`, §7.8.3):
///
/// > PDF files written obeying earlier versions of PDF may have omitted the Resources entry in
/// > all form XObjects and Type 3 fonts used on a page. All resources that are referenced from
/// > those forms and fonts shall be inherited from the resource dictionary of the page on
/// > which they are used.
///
/// Table 142 makes `/G` a transparency group `XObject`, so the rule reaches a mask's group as
/// it reaches a `Do`'s form, and `GHOSTSCRIPT-691218-1.pdf` — a Ghostscript 8.71 page whose
/// every form omits the entry — lost its photograph and price figures for as long as the mask
/// group ran against an empty dictionary instead.
///
/// The fixture separates the page's dictionary from the invoking stream's, which is the only
/// place the two readings differ (ADR 1059): the `gs` sits inside an outer form that carries a
/// `/Resources` of its own naming `/GS` and no `/XObject` at all, while the mask group's whole
/// content is `/Fm Do`, a form only the *page* defines. So a group read against the page paints
/// white over the left quarter; a group read against the invoking stream — or against an empty
/// dictionary — reports a name nobody defined and paints nothing, which `render` refuses.
///
/// The group's `/BBox` is the left half and `/BC` is 0, so the black rectangle is painted in
/// full where the form drew (mask 1.0), not at all across the rest of the box (the group
/// painted nothing there, and the backdrop's luminosity is 0), and not at all outside it.
#[test]
fn a_mask_group_stating_no_resources_is_read_against_the_pages_dictionary() {
    let raster = render(assemble(&[
        b"1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n".to_vec(),
        b"2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n".to_vec(),
        b"3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 40 40] \
          /Resources << /XObject << /Fm 7 0 R /Outer 8 0 R >> >> \
          /Contents 4 0 R >>\nendobj\n"
            .to_vec(),
        stream_object(4, "", b"q /Outer Do Q"),
        b"5 0 obj\n<< /Type /ExtGState \
          /SMask << /Type /Mask /S /Luminosity /G 6 0 R /BC [0] >> >>\nendobj\n"
            .to_vec(),
        // No `/Resources`: the entry's absence is the condition, not a name's.
        stream_object(
            6,
            "/Type /XObject /Subtype /Form /BBox [0 0 20 40] \
             /Group << /Type /Group /S /Transparency /CS /DeviceGray >>",
            b"/Fm Do",
        ),
        stream_object(
            7,
            "/Type /XObject /Subtype /Form /BBox [0 0 40 40]",
            b"1 g 0 0 10 40 re f",
        ),
        // The invoking stream: its own dictionary names the `/GS` the `gs` needs and nothing
        // else, so the group's `/Fm` is the page's to define or nobody's.
        stream_object(
            8,
            "/Type /XObject /Subtype /Form /BBox [0 0 40 40] \
             /Resources << /ExtGState << /GS 5 0 R >> >>",
            b"/GS gs 0 g 0 0 40 40 re f",
        ),
    ]));

    near(
        level(&raster, 5, 20),
        0,
        "the page's form, found through the page's dictionary, made the mask 1.0",
    );
    near(
        level(&raster, 15, 20),
        255,
        "inside the box where the group painted nothing the mask is /BC's luminosity, 0",
    );
    near(
        level(&raster, 30, 20),
        255,
        "outside the box the mask is /BC's luminosity, 0",
    );
}

/// ISO 32000-2 §11.5.2 NOTE 2 fixes an empty group’s shape and alpha at zero.
#[test]
fn an_empty_alpha_mask_group_has_zero_alpha() {
    let masked_bytes = page(
        "/SMask << /Type /Mask /S /Alpha /G 6 0 R >>",
        "/GS gs 0 g 0 0 40 40 re f",
        "",
    );
    let parsed = Document::open(masked_bytes.clone()).expect("the exact-xref fixture opens");
    assert!(!parsed.was_recovered(), "the fixture has an exact xref");
    let masked = render(masked_bytes);

    // The form helper's empty content stream creates a real empty Transparency group. Its
    // /BBox is the left half of the page; the alpha derivation is zero inside and outside.
    // Drawing black through zero alpha leaves the white page unchanged.
    for (x, y) in [(5, 20), (15, 20), (25, 20), (35, 20)] {
        assert_eq!(
            pixel(&masked, x, y),
            [255, 255, 255, 255],
            "an empty alpha group contributes zero at ({x}, {y})",
        );
    }

    // Control: identical page and black fill without an active mask must paint black. This
    // ensures that the empty target group did not cause the test to observe a blank page.
    let control_bytes = page("", "/GS gs 0 g 0 0 40 40 re f", "");
    let control_doc = Document::open(control_bytes.clone()).expect("the exact-xref control opens");
    assert!(
        !control_doc.was_recovered(),
        "the control has an exact xref"
    );
    let control = render(control_bytes);
    assert_eq!(pixel(&control, 5, 20), [0, 0, 0, 255]);
    assert_eq!(pixel(&control, 35, 20), [0, 0, 0, 255]);
}

#[test]
fn an_alpha_mask_transfer_function_is_applied_to_group_alpha_in_the_pdf_path() {
    let bytes = page_with_group_resources(
        "/DeviceGray",
        "/SMask << /Type /Mask /S /Alpha /G 6 0 R \
         /TR << /FunctionType 2 /Domain [0 1] /Range [0 1] /N 1 /C0 [1] /C1 [0] >> >>",
        "/GS gs 0 g 0 0 40 40 re f",
        "<< /ExtGState << /GA 7 0 R >> >>",
        "/GA gs 0 g 0 0 20 40 re f",
        &[b"7 0 obj\n<< /Type /ExtGState /ca 0.25 >>\nendobj\n".to_vec()],
    );
    let document = Document::open(bytes.clone()).expect("the exact-xref PDF opens");
    assert!(
        !document.was_recovered(),
        "the fixture has exact xref offsets"
    );
    let raster = render(bytes);

    // §11.5.2 supplies alpha 0.25 from the group. The valid type-2 function C0=1, C1=0,
    // N=1 maps it to 0.75. Black at mask opacity 0.75 over white leaves 0.25, rounded to
    // level 64. Section 11.6.5.1 requires the outside-BBox mask to be TR(0), here 1.
    let inside = pixel(&raster, 5, 20);
    for channel in &inside[..3] {
        near(i32::from(*channel), 64, "inverse alpha mask");
    }
    assert_eq!(inside[3], 255);
    assert_eq!(pixel(&raster, 25, 20), [0, 0, 0, 255]);
}

fn alpha_mask_with_inherited_group_space(mask_group_cs: Option<&str>) -> Vec<u8> {
    let mask_group_cs = mask_group_cs.map_or(String::new(), |cs| format!("/CS {cs}"));
    let objects = vec![
        b"1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n".to_vec(),
        b"2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n".to_vec(),
        b"3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 40 40] \
          /Group << /Type /Group /S /Transparency /CS /DeviceRGB >> \
          /Resources << /ExtGState << /GS 5 0 R >> >> /Contents 4 0 R >>\nendobj\n"
            .to_vec(),
        stream_object(4, "", b"q /GS gs 0 0 1 rg 0 0 40 40 re f Q"),
        b"5 0 obj\n<< /Type /ExtGState /SMask << /S /Alpha /G 6 0 R >> >>\nendobj\n".to_vec(),
        stream_object(
            6,
            &format!(
                "/Type /XObject /Subtype /Form /BBox [0 0 20 40] /Resources << >> \
                 /Group << /Type /Group /S /Transparency /I true {mask_group_cs} >>"
            ),
            b"1 0 0 rg 0 0 20 40 re f",
        ),
    ];
    assemble(&objects)
}

#[test]
fn an_alpha_mask_group_may_inherit_its_colour_space_from_the_page_group() {
    // Control first: explicit /CS and inherited /CS must produce the same mask.
    let explicit = alpha_mask_with_inherited_group_space(Some("/DeviceRGB"));
    let inherited = alpha_mask_with_inherited_group_space(None);
    for (label, bytes) in [("explicit", explicit), ("inherited", inherited)] {
        let document = Document::open(bytes.clone()).expect("valid exact-xref fixture");
        assert!(
            !document.was_recovered(),
            "{label} fixture has an exact xref"
        );
        assert!(
            !document.cross_reference_chain_was_cut(),
            "{label} fixture has no repaired cross-reference chain"
        );
        let raster = render(bytes);
        assert_eq!(
            pixel(&raster, 10, 20),
            [0, 0, 255, 255],
            "{label}: opaque mask paints blue"
        );
        assert_eq!(
            pixel(&raster, 30, 20),
            [255, 255, 255, 255],
            "{label}: outside group BBox is transparent"
        );
    }
}
