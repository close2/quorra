//! The documents `quorra-print` is checked with, here and on Windows (ADR 4428 point 2, ADR
//! 4528): hand-built, so that what each page shows is derivable from the clauses each object
//! names, and Letter-sized, so that a printer's default paper on a `windows-latest` runner holds
//! the page at its own size.

use std::fmt::Write as _;

/// The text field values [`filled_form`] holds, in the order its fields are listed.
pub(crate) const VALUES: [&str; 3] = ["Ada", "Lovelace", "London"];

/// A one-page document of `objects`, numbered from 1, whose first is the catalog.
fn document(objects: &[String]) -> Vec<u8> {
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        let _ = write!(out, "{} 0 obj\n{body}\nendobj\n", index.saturating_add(1));
    }
    let xref = out.len();
    let size = objects.len().saturating_add(1);
    let _ = write!(out, "xref\n0 {size}\n0000000000 65535 f \n");
    for offset in offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n"
    );
    out.into_bytes()
}

/// A stream object with `entries` and `content`.
fn stream(entries: &str, content: &str) -> String {
    format!(
        "<< {entries} /Length {} >>\nstream\n{content}\nendstream",
        content.len()
    )
}

/// Two pages, a Letter page and a Letter page turned (§7.7.3.3's `/MediaBox`), each one blue square
/// (§8.5.3), under a catalog whose `/ViewerPreferences` (§12.2, Table 147) are `preferences`.
#[must_use]
pub(crate) fn two_sizes(preferences: &str) -> Vec<u8> {
    document(&[
        format!("<< /Type /Catalog /Pages 2 0 R /ViewerPreferences << {preferences} >> >>"),
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << >> /Contents 5 0 R >>"
            .to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 792 612] /Resources << >> /Contents 5 0 R >>"
            .to_owned(),
        stream("", "0 0 1 rg 100 100 200 200 re f"),
    ])
}

/// One page for each of `sizes`, in whole points: a frame half an inch inside the page's edges
/// (§8.5.3) and a filled square in each of its corners, so that a page printed at another size or
/// cut at an edge has its marks elsewhere, or not at all.
#[must_use]
pub(crate) fn framed_pages(sizes: &[(u32, u32)]) -> Vec<u8> {
    let kids: Vec<String> = (0..sizes.len())
        .map(|index| format!("{} 0 R", index.saturating_mul(2).saturating_add(3)))
        .collect();
    let kids = kids.join(" ");
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        format!("<< /Type /Pages /Kids [{kids}] /Count {} >>", sizes.len()),
    ];
    for &(width, height) in sizes {
        let contents = objects.len().saturating_add(2);
        let (right, top) = (width.saturating_sub(108), height.saturating_sub(108));
        objects.push(format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {width} {height}] /Resources << >> \
             /Contents {contents} 0 R >>"
        ));
        objects.push(stream(
            "",
            &format!(
                "4 w 36 36 {} {} re S 0 0 1 rg 36 36 72 72 re {right} 36 72 72 re \
                 36 {top} 72 72 re {right} {top} 72 72 re f",
                width.saturating_sub(72),
                height.saturating_sub(72)
            ),
        ));
    }
    document(&objects)
}

/// The standard 14 font every page here names (§9.6.2.2).
const HELVETICA: &str = "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica \
                         /Encoding /WinAnsiEncoding >>";

/// pdfium issue 932's shape (RFC 0017 section 0): three text fields, each with a value and a normal
/// appearance that shows it (§12.7.4.3), each widget with Table 167's Print flag, and nothing on
/// the page but the fields — so every character printed is a field's.
#[must_use]
pub(crate) fn filled_form() -> Vec<u8> {
    filled_form_on("")
}

/// [`filled_form`] with `entries` added to its page dictionary, such as the transparency group
/// (§11.4.7) that has the whole page composited in its blending space.
#[must_use]
pub(crate) fn filled_form_on(entries: &str) -> Vec<u8> {
    let widget = |name: &str, bottom: u32, value: &str, stream: u32| {
        format!(
            "<< /Type /Annot /Subtype /Widget /FT /Tx /T ({name}) /F 4 \
             /Rect [72 {bottom} 372 {}] /P 3 0 R /DA (/Helv 18 Tf 0 g) /V ({value}) \
             /AP << /N {stream} 0 R >> >>",
            bottom.saturating_add(30)
        )
    };
    let shown = |value: &str| {
        stream(
            "/Type /XObject /Subtype /Form /BBox [0 0 300 30] \
             /Resources << /Font << /Helv 4 0 R >> >>",
            &format!("/Tx BMC BT /Helv 18 Tf 4 8 Td ({value}) Tj ET EMC"),
        )
    };
    document(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [6 0 R 7 0 R 8 0 R] \
         /DA (/Helv 18 Tf 0 g) /DR << /Font << /Helv 4 0 R >> >> >> >>"
            .to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << >> \
             /Contents 5 0 R /Annots [6 0 R 7 0 R 8 0 R] {entries} >>"
        ),
        HELVETICA.to_owned(),
        stream("", ""),
        widget("first", 680, VALUES[0], 9),
        widget("last", 620, VALUES[1], 10),
        widget("city", 560, VALUES[2], 11),
        shown(VALUES[0]),
        shown(VALUES[1]),
        shown(VALUES[2]),
    ])
}

/// The sentence [`vector_page`] sets in Helvetica.
pub(crate) const LINE: &str = "Printed without a window";

/// Text, a filled rectangle and a stroked line (§8.5.3, §9.4), with Table 147's `/NumCopies` 2
/// and `/Duplex` `/Simplex`, which a silent job takes as its defaults (ADR 4339 point 2).
#[must_use]
pub(crate) fn vector_page() -> Vec<u8> {
    document(&[
        "<< /Type /Catalog /Pages 2 0 R \
         /ViewerPreferences << /NumCopies 2 /Duplex /Simplex >> >>"
            .to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] \
         /Resources << /Font << /F1 4 0 R >> >> /Contents 5 0 R >>"
            .to_owned(),
        HELVETICA.to_owned(),
        stream(
            "",
            &format!(
                "0.2 0.4 0.8 rg 72 500 200 120 re f \
                 0.8 0 0 RG 6 w 72 460 m 540 380 l S \
                 0 g BT /F1 24 Tf 72 680 Td ({LINE}) Tj ET"
            ),
        ),
    ])
}

/// The line [`devicecmyk_intent`] and [`defaultcmyk_colour`] set in `DeviceCMYK` black.
pub(crate) const CMYK_LINE: &str = "Under the stated press";

/// A profile stream of `profile`'s bytes, `/N` components, in ASCII hexadecimal.
fn profile_stream(components: u8, profile: &[u8]) -> String {
    let mut hex = String::with_capacity(profile.len().saturating_mul(2));
    for byte in profile {
        let _ = write!(hex, "{byte:02X}");
    }
    format!(
        "<< /N {components} /Filter /ASCIIHexDecode /Length {} >>\nstream\n{hex}>\nendstream",
        hex.len().saturating_add(1)
    )
}

/// A page of `DeviceCMYK` marks: a filled rectangle (§8.6.8's `k`), a stroked line (`K`), a line
/// of text in black ink alone, and one `DeviceRGB` fill, which ADR 4620 keeps sRGB.
fn cmyk_page(catalog: &str, resources: &str) -> Vec<u8> {
    document(&[
        format!("<< /Type /Catalog /Pages 2 0 R {catalog} >>"),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] \
             /Resources << /Font << /F1 4 0 R >> {resources} >> /Contents 5 0 R >>"
        ),
        HELVETICA.to_owned(),
        stream(
            "",
            &format!(
                "0.6 0.2 0 0.1 k 72 500 200 120 re f \
                 0 0.8 0.9 0 K 6 w 72 460 m 540 380 l S \
                 0.9 0.6 0.1 rg 320 500 200 120 re f \
                 0 0 0 1 k BT /F1 24 Tf 72 680 Td ({CMYK_LINE}) Tj ET"
            ),
        ),
        profile_stream(
            4,
            include_bytes!("../../../../data/icc/quorra-assumed-inks.icc"),
        ),
    ])
}

/// ADR 4621 point 2's page: [`cmyk_page`] under a catalog output intent (ISO 32000-2 §14.11.5,
/// Table 401) whose `/DestOutputProfile` is a version 2 CMYK output profile, this tree's assumed
/// inks (`data/icc/PROVENANCE.md`), which ECMA-388 section 15.1.8 admits. A job asked for native
/// colour sends the fill and the stroke as their own components under that profile, and the black
/// line's glyph run in the oracle's sRGB (ADR 4725).
#[must_use]
pub(crate) fn devicecmyk_intent() -> Vec<u8> {
    cmyk_page(
        "/OutputIntents [<< /Type /OutputIntent /S /GTS_PDFX \
         /OutputConditionIdentifier (Custom) /DestOutputProfile 6 0 R >>]",
        "",
    )
}

/// ADR 4619's consequence for `DeviceCMYK`: [`cmyk_page`] with no output intent and its
/// `/DefaultCMYK` (§8.6.5.6) an `ICCBased` space over the same profile, so every `k` and `K` is an
/// `ICCBased` colour, sent under the default's profile (ADR 4621 point 1).
#[must_use]
pub(crate) fn defaultcmyk_colour() -> Vec<u8> {
    cmyk_page("", "/ColorSpace << /DefaultCMYK [/ICCBased 6 0 R] >>")
}

/// The line [`iccbased_colour`] sets in its `ICCBased` colour.
pub(crate) const ICC_LINE: &str = "Under its own profile";

/// ADR 4619's page: a filled rectangle, a stroked line and a line of text, each in an `ICCBased`
/// colour (§8.6.5.5) over the ICC's own sRGB v2 profile (`data/icc/PROVENANCE.md`), a version 2
/// display profile of three channels, which ECMA-388 section 15.1.8 admits; and one `DeviceRGB`
/// fill, which ADR 4620 keeps sRGB. A job asked for native colour sends the fill and the stroke as
/// their own components under the profile, and the line's glyph run in the oracle's sRGB (ADR
/// 4725).
#[must_use]
pub(crate) fn iccbased_colour() -> Vec<u8> {
    document(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] \
         /Resources << /Font << /F1 4 0 R >> /ColorSpace << /P [/ICCBased 6 0 R] >> >> \
         /Contents 5 0 R >>"
            .to_owned(),
        HELVETICA.to_owned(),
        stream(
            "",
            &format!(
                "/P cs 0.2 0.4 0.8 sc 72 500 200 120 re f \
                 /P CS 0.8 0.1 0 SC 6 w 72 460 m 540 380 l S \
                 0.9 0.6 0.1 rg 320 500 200 120 re f \
                 /P cs 0.1 0.5 0.2 sc BT /F1 24 Tf 72 680 Td ({ICC_LINE}) Tj ET"
            ),
        ),
        srgb_profile(),
    ])
}

/// The ICC's own sRGB v2 profile (`data/icc/PROVENANCE.md`) as an `ICCBased` stream of three
/// components, in ASCII hexadecimal.
fn srgb_profile() -> String {
    let profile = include_bytes!("../../../../data/icc/sRGB2014.icc");
    let mut hex = String::with_capacity(profile.len().saturating_mul(2));
    for byte in profile {
        let _ = write!(hex, "{byte:02X}");
    }
    format!(
        "<< /N 3 /Filter /ASCIIHexDecode /Length {} >>\nstream\n{hex}>\nendstream",
        hex.len().saturating_add(1)
    )
}

/// [`iccbased_colour`]'s line filled with an axial shading pattern (§8.7.3.3, §8.7.4.5.3) between
/// two colours of the same `ICCBased` space: a pattern is not a solid colour, so nothing of it is a
/// marked colour, and ADR 4624 keeps a gradient the oracle's sRGB.
#[must_use]
pub(crate) fn pattern_text() -> Vec<u8> {
    document(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] \
         /Resources << /Font << /F1 4 0 R >> /Pattern << /Sh 7 0 R >> >> /Contents 5 0 R >>"
            .to_owned(),
        HELVETICA.to_owned(),
        stream(
            "",
            &format!("/Pattern cs /Sh scn BT /F1 24 Tf 72 680 Td ({ICC_LINE}) Tj ET"),
        ),
        srgb_profile(),
        "<< /PatternType 2 /Shading << /ShadingType 2 /ColorSpace [/ICCBased 6 0 R] \
         /Coords [72 680 330 680] /Function << /FunctionType 2 /Domain [0 1] \
         /C0 [0.1 0.5 0.2] /C1 [0.2 0.4 0.8] /N 1 >> >> >>"
            .to_owned(),
    ])
}

/// The line [`tiling_text`] sets.
pub(crate) const TILING_LINE: &str = "Under a tiled brush";

/// [`TILING_LINE`] at 36 points in Helvetica filled with a coloured tiling pattern (§8.7.3.1,
/// Table 74's `PaintType` 1 and `TilingType` 1): a six-point cell whose `/BBox` is its step, dark red
/// throughout with a blue square in it, so that every point of each glyph's interior is inked
/// (§9.3.6's mode 0 fills the glyph with the current colour, here the pattern). The print job writes
/// each glyph as its outline under the cell's tiled `VisualBrush` beside a run of its text (ADR
/// 4981), which is what CI's `tiling-text` row prints.
#[must_use]
pub(crate) fn tiling_text() -> Vec<u8> {
    document(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] \
         /Resources << /Font << /F1 4 0 R >> /Pattern << /P 6 0 R >> >> /Contents 5 0 R >>"
            .to_owned(),
        HELVETICA.to_owned(),
        stream(
            "",
            &format!("/Pattern cs /P scn BT /F1 36 Tf 72 680 Td ({TILING_LINE}) Tj ET"),
        ),
        stream(
            "/Type /Pattern /PatternType 1 /PaintType 1 /TilingType 1 /BBox [0 0 6 6] \
             /XStep 6 /YStep 6 /Resources << >>",
            "0.6 0.1 0.1 rg 0 0 6 6 re f 0.1 0.2 0.7 rg 2 2 2 2 re f",
        ),
    ])
}

/// The line [`stroked_text`] sets.
pub(crate) const STROKED_LINE: &str = "Drawn only as outlines";

/// [`STROKED_LINE`] at 36 points in Helvetica under §9.3.6's rendering mode 1, "Stroke text", in
/// dark blue with a line width of one point: no glyph is filled, so the print job writes each
/// stroke as its path beside a trace run of the line's text (ADR 5061), which is what CI's
/// `stroked-text` row prints.
#[must_use]
pub(crate) fn stroked_text() -> Vec<u8> {
    document(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] \
         /Resources << /Font << /F1 4 0 R >> >> /Contents 5 0 R >>"
            .to_owned(),
        HELVETICA.to_owned(),
        stream(
            "",
            &format!("0.1 0.2 0.7 RG 1 w 1 Tr BT /F1 36 Tf 72 680 Td ({STROKED_LINE}) Tj ET"),
        ),
    ])
}

/// A ring filled with `f*` (§8.5.3.3.3's even-odd rule, so its inner square is a hole) in
/// [`tiling_text`]'s coloured tiling pattern, turned by its `/Matrix`: the print job writes the
/// ring's tiles as the oracle drew them, a path's brush being asked for alone (ADRs 5031 and 5062),
/// which is what CI's `tiling-fill` row prints.
#[must_use]
pub(crate) fn tiling_fill() -> Vec<u8> {
    document(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] \
         /Resources << /Pattern << /P 5 0 R >> >> /Contents 4 0 R >>"
            .to_owned(),
        stream(
            "",
            "/Pattern cs /P scn 72 400 400 300 re 222 500 100 100 re f*",
        ),
        stream(
            "/Type /Pattern /PatternType 1 /PaintType 1 /TilingType 1 /BBox [0 0 12 12] \
             /XStep 12 /YStep 12 /Matrix [1 0.25 -0.25 1 0 0] /Resources << >>",
            "0.6 0.1 0.1 rg 0 0 12 12 re f 0.1 0.2 0.7 rg 3 3 6 6 re f",
        ),
    ])
}

/// ADR 5062's probe ring: [`tiling_fill`]'s ring under the even-odd rule, filled with an
/// axis-aligned tiling whose cell is `step` points square — dark red with a blue square in its
/// middle half — and whose `/XStep` and `/YStep` are `step`. `TilingType` 2 (Table 74's "no
/// distortion") keeps the step the file's at every resolution, so 12 points is a whole 16 of the
/// package's units and 12.2475 points is 16.33 of them, and the print job writes the ring as its
/// outline under the tiled brush where the probe asks for path brushes (ADR 5093).
#[must_use]
pub(crate) fn tiling_ring(step: f64) -> Vec<u8> {
    let (quarter, half) = (step / 4.0, step / 2.0);
    document(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] \
         /Resources << /Pattern << /P 5 0 R >> >> /Contents 4 0 R >>"
            .to_owned(),
        stream(
            "",
            "/Pattern cs /P scn 72 400 400 300 re 222 500 100 100 re f*",
        ),
        stream(
            &format!(
                "/Type /Pattern /PatternType 1 /PaintType 1 /TilingType 2 \
                 /BBox [0 0 {step} {step}] /XStep {step} /YStep {step} /Resources << >>"
            ),
            &format!(
                "0.6 0.1 0.1 rg 0 0 {step} {step} re f \
                 0.1 0.2 0.7 rg {quarter} {quarter} {half} {half} re f"
            ),
        ),
    ])
}

/// A page whose one annotation cannot be drawn: a `Stamp` with Table 167's Print flag and no
/// appearance stream, which §12.5.6.12 leaves this reader no artwork to construct (ADR 4337) — a
/// named loss.
#[must_use]
pub(crate) fn unprintable_stamp() -> Vec<u8> {
    document(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << >> \
         /Contents 5 0 R /Annots [6 0 R] >>"
            .to_owned(),
        HELVETICA.to_owned(),
        stream("", ""),
        "<< /Type /Annot /Subtype /Stamp /Rect [72 600 272 680] /F 4 /Name /Approved >>".to_owned(),
    ])
}

/// A 200 by 200 page with nothing on it but a fixed print watermark (§12.5.6.22, Tables 193 and
/// 194): `/Rect [0 0 20 20]`, the identity `/Matrix`, `/H 0.4` and `/V 0.45`, and a normal
/// appearance that fills its 10 by 10 `/BBox` black — so §12.5.5's algorithm draws it as a 20 by 20
/// square whose lower-left corner is 40 % of the target media's width and 45 % of its height from
/// the media's corner.
#[must_use]
pub(crate) fn fixed_print_watermark() -> Vec<u8> {
    document(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 200] /Resources << >> \
         /Contents 4 0 R /Annots [5 0 R] >>"
            .to_owned(),
        stream("", ""),
        "<< /Type /Annot /Subtype /Watermark /Rect [0 0 20 20] /F 4 /AP << /N 6 0 R >> \
         /FixedPrint << /Type /FixedPrint /H 0.4 /V 0.45 >> >>"
            .to_owned(),
        stream(
            "/Type /XObject /Subtype /Form /BBox [0 0 10 10]",
            "0 0 0 rg 0 0 10 10 re f",
        ),
    ])
}

/// The text [`type3_text`] shows: two codes whose glyph descriptions each paint one fill, then one
/// whose description paints two.
pub(crate) const TYPE3_LINE: &str = "aab";

/// A line in a Type 3 font (§9.6.4, Table 110): glyph `a` is one nonzero fill with a hole, under
/// `d1`, and glyph `b` two fills, under `d1`; both uncoloured, so each paints the text's fill
/// colour (§9.6.5). `/ToUnicode` names each code's text (§9.10.2).
#[must_use]
pub(crate) fn type3_text() -> Vec<u8> {
    type3_page("", "0 0 0.6 rg", &[])
}

/// [`type3_text`]'s line in the `ICCBased` colour [`iccbased_colour`] sets its line in, over the
/// same profile: each glyph's fills paint that colour (§9.6.5); `a`, one fill, is a glyph a
/// `<Glyphs>` run carries (ADR 4570), and `b`'s two fills are `<Path>` elements (ADR 4725).
#[must_use]
pub(crate) fn type3_iccbased() -> Vec<u8> {
    type3_page(
        "/ColorSpace << /P [/ICCBased 9 0 R] >>",
        "/P cs 0.1 0.5 0.2 sc",
        &[srgb_profile()],
    )
}

/// The Type 3 page under the page resources `resources` beside its font, its line painted after
/// `colour`, with `more` as objects 9 onward.
fn type3_page(resources: &str, colour: &str, more: &[String]) -> Vec<u8> {
    let to_unicode = "/CIDInit /ProcSet findresource begin 12 dict begin begincmap \
                      /CMapName /QuorraType3 def 1 begincodespacerange <00> <FF> \
                      endcodespacerange 2 beginbfchar <61> <0061> <62> <0062> endbfchar \
                      endcmap CMapName currentdict /CMap defineresource pop end end";
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] \
             /Resources << /Font << /T3 4 0 R >> {resources} >> /Contents 5 0 R >>"
        ),
        "<< /Type /Font /Subtype /Type3 /FontBBox [0 0 600 700] \
         /FontMatrix [0.001 0 0 0.001 0 0] /CharProcs << /a 6 0 R /b 7 0 R >> \
         /Encoding << /Type /Encoding /Differences [97 /a /b] >> /FirstChar 97 /LastChar 98 \
         /Widths [600 600] /Resources << >> /ToUnicode 8 0 R >>"
            .to_owned(),
        stream(
            "",
            &format!("{colour} BT /T3 72 Tf 72 600 Td ({TYPE3_LINE}) Tj ET"),
        ),
        stream(
            "",
            "600 0 50 0 550 700 d1 50 0 m 550 0 l 550 700 l 50 700 l h \
             150 100 m 150 600 l 450 600 l 450 100 l h f",
        ),
        stream(
            "",
            "600 0 50 0 550 700 d1 50 0 500 300 re f 50 400 500 300 re f",
        ),
        stream("", to_unicode),
    ];
    objects.extend_from_slice(more);
    document(&objects)
}

/// A shading stream of `dictionary`'s entries over `data`, in ASCII hexadecimal (§7.4.2), so that
/// the binary mesh data §8.7.4.5.5 packs travels as text.
fn mesh_stream(dictionary: &str, data: &[u8]) -> String {
    let mut hex = String::with_capacity(data.len().saturating_mul(2));
    for byte in data {
        let _ = write!(hex, "{byte:02X}");
    }
    format!(
        "<< {dictionary} /Filter /ASCIIHexDecode /Length {} >>\nstream\n{hex}>\nendstream",
        hex.len().saturating_add(1)
    )
}

/// A coordinate as 16 bits under a `/Decode` of `[0 612 0 792]`: `x` over 612 points, `y` over
/// 792, each the nearest of 65 536 levels (§8.7.4.5.5's `Decode`).
fn coordinate(out: &mut Vec<u8>, (x, y): (f32, f32)) {
    for (value, span) in [(x, 612.0_f32), (y, 792.0_f32)] {
        // `value` lies within its span, so the level lies in 0..=65535.
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "clamped to 0..=65535 first"
        )]
        let level = (value / span * 65535.0).round().clamp(0.0, 65535.0) as u16;
        out.extend_from_slice(&level.to_be_bytes());
    }
}

/// The decode array and bit depths a mesh of `DeviceRGB` colours states: coordinates over the
/// page, one 16-bit value per component.
const MESH_GEOMETRY: &str = "/BitsPerCoordinate 16 /BitsPerComponent 16 \
                             /Decode [0 612 0 792 0 1 0 1 0 1]";

/// The same for a mesh of one parameter each vertex, a `/Function`'s input.
const PARAMETRIC_GEOMETRY: &str = "/BitsPerCoordinate 16 /BitsPerComponent 16 \
                                   /Decode [0 612 0 792 0 1]";

/// A component as 16 bits under a `/Decode` of `[0 1]`.
fn component(out: &mut Vec<u8>, value: f32) {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "clamped to 0..=65535 first"
    )]
    let level = (value * 65535.0).round().clamp(0.0, 65535.0) as u16;
    out.extend_from_slice(&level.to_be_bytes());
}

/// Two meshes a job writes as linear gradient brushes on an aliased canvas (ADR 4702): a type 4
/// free-form mesh (§8.7.4.5.5) whose `/Function` stitches three colours (§7.10.4), two triangles
/// of parameters; and a type 5 lattice (§8.7.4.5.6) of greys, whose colours lie on one line in
/// colour space, so each triangle is one two-stop brush.
#[must_use]
pub(crate) fn triangle_mesh() -> Vec<u8> {
    let mut free_form = Vec::new();
    for (x, y, t) in [
        (72.0, 450.0, 0.0),
        (540.0, 450.0, 0.3),
        (540.0, 720.0, 1.0),
        (72.0, 450.0, 0.0),
        (540.0, 720.0, 1.0),
        (72.0, 720.0, 0.6),
    ] {
        free_form.push(0);
        coordinate(&mut free_form, (x, y));
        component(&mut free_form, t);
    }
    let mut lattice = Vec::new();
    for (x, y, grey) in [
        (72.0, 72.0, 0.1),
        (540.0, 72.0, 0.9),
        (72.0, 400.0, 0.4),
        (540.0, 400.0, 0.7),
    ] {
        coordinate(&mut lattice, (x, y));
        for _ in 0..3 {
            component(&mut lattice, grey);
        }
    }
    document(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] \
         /Resources << /Shading << /Free 5 0 R /Lattice 6 0 R >> >> /Contents 4 0 R >>"
            .to_owned(),
        stream("", "/Free sh /Lattice sh"),
        mesh_stream(
            &format!(
                "/ShadingType 4 /ColorSpace /DeviceRGB /BitsPerFlag 8 {PARAMETRIC_GEOMETRY} \
                 /Function << /FunctionType 3 /Domain [0 1] /Bounds [0.4] /Encode [0 1 0 1] \
                 /Functions [<< /FunctionType 2 /Domain [0 1] /C0 [0.9 0.1 0.2] \
                 /C1 [0.2 0.8 0.3] /N 1 >> << /FunctionType 2 /Domain [0 1] /C0 [0.2 0.8 0.3] \
                 /C1 [0.1 0.2 0.95] /N 1 >>] >>"
            ),
            &free_form,
        ),
        mesh_stream(
            &format!("/ShadingType 5 /ColorSpace /DeviceRGB /VerticesPerRow 2 {MESH_GEOMETRY}"),
            &lattice,
        ),
    ])
}

/// A type 4 triangle (§8.7.4.5.5) whose three corners are red, green and blue — colours on no line
/// — across most of the page, written as bands across the direction its colour changes least in,
/// each a two-stop linear brush (ADR 4846).
#[must_use]
pub(crate) fn gouraud_triangle() -> Vec<u8> {
    let mut free_form = Vec::new();
    for (x, y, colour) in [
        (72.0, 100.0, [1.0, 0.0, 0.0]),
        (540.0, 100.0, [0.0, 1.0, 0.0]),
        (306.0, 700.0, [0.0, 0.0, 1.0]),
    ] {
        free_form.push(0);
        coordinate(&mut free_form, (x, y));
        for channel in colour {
            component(&mut free_form, channel);
        }
    }
    document(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] \
         /Resources << /Shading << /Primaries 5 0 R >> >> /Contents 4 0 R >>"
            .to_owned(),
        stream("", "/Primaries sh"),
        mesh_stream(
            &format!("/ShadingType 4 /ColorSpace /DeviceRGB /BitsPerFlag 8 {MESH_GEOMETRY}"),
            &free_form,
        ),
    ])
}

/// A type 6 Coons patch (§8.7.4.5.7) with a `/Function`: flat, its edges straight at thirds, and
/// its four corners' parameters different, so it is tessellated where the job's pixels say, as
/// the oracle tessellates it, and each triangle written as a linear brush (ADR 4703).
#[must_use]
pub(crate) fn patch_mesh() -> Vec<u8> {
    let (x0, y0, x1, y1) = (72.0_f32, 200.0_f32, 540.0_f32, 600.0_f32);
    let along = |from: (f32, f32), to: (f32, f32), third: f32| {
        (
            (to.0 - from.0).mul_add(third / 3.0, from.0),
            (to.1 - from.1).mul_add(third / 3.0, from.1),
        )
    };
    let (lower_left, upper_left, upper_right, lower_right) =
        ((x0, y0), (x0, y1), (x1, y1), (x1, y0));
    let mut patch = vec![0];
    // §8.7.4.5.7's twelve boundary points, from the lower left up, across, down and back.
    for point in [
        lower_left,
        along(lower_left, upper_left, 1.0),
        along(lower_left, upper_left, 2.0),
        upper_left,
        along(upper_left, upper_right, 1.0),
        along(upper_left, upper_right, 2.0),
        upper_right,
        along(upper_right, lower_right, 1.0),
        along(upper_right, lower_right, 2.0),
        lower_right,
        along(lower_right, lower_left, 1.0),
        along(lower_right, lower_left, 2.0),
    ] {
        coordinate(&mut patch, point);
    }
    for t in [0.0, 0.25, 1.0, 0.5] {
        component(&mut patch, t);
    }
    document(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] \
         /Resources << /Shading << /Patch 5 0 R >> >> /Contents 4 0 R >>"
            .to_owned(),
        stream("", "/Patch sh"),
        mesh_stream(
            &format!(
                "/ShadingType 6 /ColorSpace /DeviceRGB /BitsPerFlag 8 {PARAMETRIC_GEOMETRY} \
                 /Function << /FunctionType 2 /Domain [0 1] /C0 [0.95 0.6 0.1] /C1 [0.1 0.3 0.7] \
                 /N 1 >>"
            ),
            &patch,
        ),
    ])
}

/// A rectangle painted under the blend mode `Multiply` (§11.3.5.2) over a filled one: ECMA-388
/// section 18.5 composes by the painter's model alone, so RFC 0017 section 3.5's row "blend mode
/// other than Normal" makes the overlap a fallback region the oracle draws.
#[must_use]
pub(crate) fn multiplied_page() -> Vec<u8> {
    document(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] \
         /Resources << /ExtGState << /M 4 0 R >> >> /Contents 5 0 R >>"
            .to_owned(),
        "<< /Type /ExtGState /BM /Multiply >>".to_owned(),
        stream(
            "",
            "0.2 0.4 0.8 rg 72 500 200 120 re f \
             /M gs 1 0.8 0 rg 172 540 200 120 re f",
        ),
    ])
}

/// ECMA-388 clause 18's three rules that part from ISO 32000-2's painting, each as the mark a
/// document makes of it, in black on white (review 2572 findings 1 to 3; ADRs 4781 to 4783 and
/// 4810): a rule of no height (`re` with a height of 0, §8.5.2.1's Table 59, filled), `m h S`
/// 12 points wide under each of §8.4.3.3's caps, and a rectangle `m l l l l h` stroked 24 points
/// wide under mitre joins and a limit of 10 (§8.4.3.4, §8.4.3.5). `rule_marks` says what each must
/// show.
#[must_use]
pub(crate) fn rendering_rules() -> Vec<u8> {
    document(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << >> \
         /Contents 4 0 R >>"
            .to_owned(),
        stream(
            "",
            "0 g 72 700 468 0 re f \
             0 G 12 w 0 J 150 600 m h S 1 J 300 600 m h S 2 J 450 600 m h S \
             0 J 0 j 10 M 24 w 150 300 m 450 300 l 450 500 l 150 500 l 150 300 l h S",
        ),
    ])
}

/// Two soft masks ECMA-388 cannot state (ADR 4927), each over a red rectangle on a pale page. The
/// upper is a luminosity mask (§11.6.5.2, Table 144 `/S /Luminosity`, `/BC` black) whose group
/// (§11.6.5.1, `DeviceRGB`) paints grey 0.25 and grey 0.75 overlapping: §11.5.3 makes the mask 0.25,
/// then 0.75 where the second covers the first, and 0 outside both. The lower is an alpha mask
/// whose `/TR` is §7.10.3's exponential function from 1 to 0, inverting the group's alpha: a 0.3
/// alpha shape is 0.7, and the page around it, which the group leaves at 0, is 1.
#[must_use]
pub(crate) fn soft_masks() -> Vec<u8> {
    let group = "/Type /XObject /Subtype /Form /BBox [0 0 612 792] \
                 /Group << /S /Transparency /CS /DeviceRGB >>";
    document(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] \
         /Resources << /ExtGState << /L 5 0 R /T 6 0 R >> >> /Contents 4 0 R >>"
            .to_owned(),
        stream(
            "",
            "0.9 0.95 1 rg 0 0 612 792 re f \
             q /L gs 0.8 0.1 0.1 rg 72 432 468 288 re f Q \
             q /T gs 0.8 0.1 0.1 rg 72 72 468 288 re f Q",
        ),
        "<< /Type /ExtGState /SMask << /Type /Mask /S /Luminosity /G 7 0 R /BC [0 0 0] >> >>"
            .to_owned(),
        "<< /Type /ExtGState /SMask << /Type /Mask /S /Alpha /G 8 0 R \
         /TR << /FunctionType 2 /Domain [0 1] /C0 [1] /C1 [0] /N 1 >> >> >>"
            .to_owned(),
        stream(
            group,
            "0.25 g 72 432 300 288 re f 0.75 g 240 432 300 288 re f",
        ),
        stream(
            &format!("{group} /Resources << /ExtGState << /A << /ca 0.3 >> >> >>"),
            "/A gs 0 g 180 144 252 144 re f",
        ),
    ])
}

/// RFC 0017 section 3.5's three constructions that print as markup rather than the oracle's region
/// (ADRs 4893 to 4895), in black and colour on white: a line of width 0 across the page, which
/// §8.4.3.2 draws "1 device pixel wide"; a polyline stroked 8 wide under mitre joins and a limit
/// of 10 whose right angle at (250, 300) §8.4.3.5 keeps and whose turn of all but 7.1° at
/// (250, 500), a ratio of 16, it bevels; and a non-isolated transparency group (§11.4.5, `/I
/// false`) of a red and a blue rectangle, painted at a constant alpha of one half over a green
/// band. The two stand apart inside the group's bounding box: the group's opacity is shape, and
/// a clip that two of its elements meet at one pixel is a region of its own (ADR 4469).
#[must_use]
pub(crate) fn stated_constructions() -> Vec<u8> {
    document(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] \
         /Resources << /ExtGState << /H 4 0 R >> /XObject << /X 5 0 R >> >> /Contents 6 0 R >>"
            .to_owned(),
        "<< /Type /ExtGState /ca 0.5 >>".to_owned(),
        stream(
            "/Type /XObject /Subtype /Form /BBox [-10 -10 160 110] \
             /Group << /S /Transparency /I false >>",
            "1 0 0 rg 0 0 60 100 re f 0 0 1 rg 90 0 60 100 re f",
        ),
        stream(
            "",
            "0 G 0 w 72 700 m 540 700 l S \
             8 w 0 J 0 j 10 M 100 300 m 250 300 l 250 500 l 275 300 l S \
             0 0.5 0 rg 300 350 240 100 re f \
             q 1 0 0 1 340 330 cm /H gs /X Do Q",
        ),
    ])
}
