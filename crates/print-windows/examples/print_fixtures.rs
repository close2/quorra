//! Writes the documents CI prints on Windows (ADR 4528; the Type 3 line, ADR 4570; the `ICCBased`
//! page, ADR 4626; the two `DeviceCMYK` pages, ADR 4621; the two mesh pages, ADRs 4702 and 4703),
//! and the one whose loss it must refuse, into the directory named, from the same source the Linux
//! tests open (`tests/support/fixtures.rs`).
//!
//! The page with a `Multiply` blend, whose overlap is a fallback region `--no-fallback` refuses
//! (ADR 4710), is written beside them, and so are ADR 4725's two other text routes under native
//! colour, a Type 3 line in an `ICCBased` colour and a line filled with a shading pattern, and the
//! page of review 2572's findings 1 to 3, the marks clause 18 draws otherwise (ADR 4810), and the
//! page of the thinnest line, mixed mitres and a non-isolated group (ADRs 4893 to 4895), and a line
//! filled with a tiling pattern and a ring filled with one (ADRs 4981 and 5031).
//!
//! ```text
//! cargo run -p print-windows --example print_fixtures -- <directory>
//! ```
#![expect(
    clippy::expect_used,
    clippy::print_stdout,
    reason = "a CI step: a fixture that cannot be written must stop it loudly, and what it wrote \
              is its output"
)]

#[path = "../tests/support/fixtures.rs"]
mod fixtures;

fn main() {
    let directory = std::env::args()
        .nth(1)
        .expect("usage: print_fixtures <directory>");
    let directory = std::path::Path::new(&directory);
    std::fs::create_dir_all(directory).expect("the directory is made");
    std::fs::write(directory.join("filled-form.pdf"), fixtures::filled_form())
        .expect("the form is written");
    paper_pages(directory);
    // A fixed print watermark, placed in its page's cell (ADR 4902).
    std::fs::write(
        directory.join("fixed-print-watermark.pdf"),
        fixtures::fixed_print_watermark(),
    )
    .expect("the fixed print watermark is written");
    std::fs::write(directory.join("vector-page.pdf"), fixtures::vector_page())
        .expect("the vector page is written");
    std::fs::write(directory.join("type3-text.pdf"), fixtures::type3_text())
        .expect("the Type 3 line is written");
    std::fs::write(
        directory.join("iccbased-colour.pdf"),
        fixtures::iccbased_colour(),
    )
    .expect("the ICCBased page is written");
    std::fs::write(
        directory.join("devicecmyk-intent.pdf"),
        fixtures::devicecmyk_intent(),
    )
    .expect("the DeviceCMYK page under an output intent is written");
    std::fs::write(
        directory.join("defaultcmyk-colour.pdf"),
        fixtures::defaultcmyk_colour(),
    )
    .expect("the DefaultCMYK page is written");
    std::fs::write(
        directory.join("triangle-mesh.pdf"),
        fixtures::triangle_mesh(),
    )
    .expect("the triangle meshes are written");
    std::fs::write(directory.join("patch-mesh.pdf"), fixtures::patch_mesh())
        .expect("the patch mesh is written");
    std::fs::write(
        directory.join("gouraud-triangle.pdf"),
        fixtures::gouraud_triangle(),
    )
    .expect("the three-coloured triangle is written");
    std::fs::write(
        directory.join("unprintable-stamp.pdf"),
        fixtures::unprintable_stamp(),
    )
    .expect("the stamp is written");
    std::fs::write(
        directory.join("multiplied.pdf"),
        fixtures::multiplied_page(),
    )
    .expect("the multiplied page is written");
    std::fs::write(
        directory.join("type3-iccbased.pdf"),
        fixtures::type3_iccbased(),
    )
    .expect("the Type 3 line in an ICCBased colour is written");
    std::fs::write(directory.join("pattern-text.pdf"), fixtures::pattern_text())
        .expect("the pattern-filled line is written");
    std::fs::write(directory.join("tiling-text.pdf"), fixtures::tiling_text())
        .expect("the tiling-filled line is written");
    std::fs::write(directory.join("tiling-fill.pdf"), fixtures::tiling_fill())
        .expect("the tiling-filled ring is written");
    probe_rings(directory);
    std::fs::write(directory.join("stroked-text.pdf"), fixtures::stroked_text())
        .expect("the stroked line is written");
    std::fs::write(
        directory.join("rendering-rules.pdf"),
        fixtures::rendering_rules(),
    )
    .expect("the rendering rules page is written");
    std::fs::write(directory.join("soft-masks.pdf"), fixtures::soft_masks())
        .expect("the soft masks page is written");
    std::fs::write(
        directory.join("stated-constructions.pdf"),
        fixtures::stated_constructions(),
    )
    .expect("the stated constructions page is written");
    println!(
        "filled-form.pdf holds the field values {:?}; vector-page.pdf sets {:?}; \
         type3-text.pdf shows {:?} in a Type 3 font; iccbased-colour.pdf sets {:?} in an \
         ICCBased colour; devicecmyk-intent.pdf and defaultcmyk-colour.pdf set {:?} in \
         DeviceCMYK under a stated profile; triangle-mesh.pdf, patch-mesh.pdf and \
         gouraud-triangle.pdf hold mesh shadings; unprintable-stamp.pdf holds a loss; multiplied.pdf holds a region \
         --no-fallback refuses; type3-iccbased.pdf and pattern-text.pdf set text in an ICCBased \
         colour by a Type 3 font and by a pattern; tiling-text.pdf sets {:?} in a tiling pattern and tiling-fill.pdf fills a ring with one, and tiling-ring-16.pdf and tiling-ring-16.33.pdf at two steps; stroked-text.pdf sets {:?} only stroked; rendering-rules.pdf holds the three marks \
         ECMA-388 clause 18 draws otherwise than ISO 32000-2 paints them; soft-masks.pdf holds a \
         luminosity mask and a mask with /TR; stated-constructions.pdf holds a line of width 0, \
         mixed mitres and a non-isolated group, each printed as markup",
        fixtures::VALUES,
        fixtures::LINE,
        fixtures::TYPE3_LINE,
        fixtures::ICC_LINE,
        fixtures::CMYK_LINE,
        fixtures::TILING_LINE,
        fixtures::STROKED_LINE
    );
}

/// The pages printed for where they land, the paper a job asks for and the way it lies.
fn paper_pages(directory: &std::path::Path) {
    // A Letter page and a turned one, two to a sheet in CI's placement run (ADR 4869).
    std::fs::write(directory.join("two-sizes.pdf"), fixtures::two_sizes(""))
        .expect("the two page sizes are written");
    // A Letter page and an A5 one, each on paper of its own size, and a turned Letter page for a
    // queue whose paper lies on its long side (ADRs 9669 and 9670).
    std::fs::write(
        directory.join("two-papers.pdf"),
        fixtures::framed_pages(&[(612, 792), (420, 595)]),
    )
    .expect("the two papers are written");
    std::fs::write(
        directory.join("turned-page.pdf"),
        fixtures::framed_pages(&[(792, 612)]),
    )
    .expect("the turned page is written");
}

/// ADR 5093's probe rings: steps of 16 and 16.33 of the package's units.
fn probe_rings(directory: &std::path::Path) {
    for (name, step) in [
        ("tiling-ring-16.pdf", 12.0),
        ("tiling-ring-16.33.pdf", 12.2475),
    ] {
        std::fs::write(directory.join(name), fixtures::tiling_ring(step))
            .expect("a probe ring is written");
    }
}
