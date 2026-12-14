//! A radial shading whose two circles are the same circle, drawn by the processor's oracle and by
//! the graphics device's two coverage lanes, end to end from a page's `sh`.
//!
//! ISO 32000-2 §8.7.4.5.4 builds a radial shading from blend circles — "[t]he appearance of the
//! shading shall be as if an infinite number of such circles are painted in turn, each with an
//! infinitely narrow stroke" — and with `c0 = c1` and `r0 = r1` every blend circle, for every `s`
//! and under either extension, is that one circle. The shading is one infinitely narrow ring, an
//! area of zero, so no pixel of the page is painted (`pdf_render::Shading::paints_nothing`). A
//! gradient library's own convention for the case — a disc in the first colour and the rest in
//! the last — is another library's answer and not the clause's; the processor's backend handed
//! the case to one, which is what this file holds every backend away from.
//!
//! Each mark is asked three ways, because the processor reaches a radial ramp by three doors: an
//! opaque `sh` it evaluates per pixel, one under `/ca 0.5` it hands to the gradient library, and
//! a shading pattern's stroke. Each control moves one number of the same dictionary by one unit,
//! so a backend that painted nothing for every radial shading would fail here too.

#![expect(
    clippy::expect_used,
    reason = "test code: a backend that cannot draw one shading onto a 100 x 100 page is the \
              failure this file exists to report, and it reports it by name"
)]

use std::fmt::Write as _;

use pdf_render::{Raster, Rasterizer, TargetSpec};
use pdf_syntax::Document;
use render_raster::QuorraRasterizer;

#[path = "../../../tools/conformance/test-support/gpu_lock.rs"]
mod gpu_lock;
#[path = "../../../tools/conformance/test-support/gpu_lock_hook.rs"]
mod gpu_lock_hook;

/// The three marks, each with the page's resources: an opaque `sh`, the same `sh` under a
/// constant alpha of one half (§11.6.4.4), and a ten-unit stroke in the shading as a pattern.
const MARKS: [(&str, &str); 3] = [
    (
        "q 0 0 100 100 re W n /Sh0 sh Q",
        "/Shading << /Sh0 5 0 R >>",
    ),
    (
        "q /Half gs 0 0 100 100 re W n /Sh0 sh Q",
        "/Shading << /Sh0 5 0 R >> /ExtGState << /Half << /ca 0.5 >> >>",
    ),
    (
        "/Pattern CS /P0 SCN 10 w 10 10 80 80 re S",
        "/Pattern << /P0 << /PatternType 2 /Shading 5 0 R >> >>",
    ),
];

/// A one-page document whose content is `content` over `resources`, `5 0 R` being `shading`, at
/// exact offsets.
fn fixture((content, resources): (&str, &str), shading: &str) -> Vec<u8> {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] \
             /Resources << {resources} >> /Contents 4 0 R >>"
        ),
        format!(
            "<< /Length {} >>\nstream\n{content}\nendstream",
            content.len().saturating_add(1)
        ),
        shading.to_owned(),
    ];
    let header = "%PDF-1.7\n";
    let mut body = String::new();
    let mut offsets = Vec::new();
    for (index, object) in objects.iter().enumerate() {
        offsets.push(header.len().saturating_add(body.len()));
        let _ = writeln!(body, "{} 0 obj\n{object}\nendobj", index.saturating_add(1));
    }
    let xref = header.len().saturating_add(body.len());
    let size = offsets.len().saturating_add(1);
    let mut out = format!("{header}{body}xref\n0 {size}\n0000000000 65535 f \n");
    for offset in offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n"
    );
    out.into_bytes()
}

/// A type 3 shading of `coords`, red at the first circle and blue at the second.
fn radial(coords: &str, extend: &str) -> String {
    format!(
        "<< /ShadingType 3 /ColorSpace /DeviceRGB /Coords [{coords}] /Extend [{extend}] \
         /Function << /FunctionType 2 /Domain [0 1] /C0 [1 0 0] /C1 [0 0 1] /N 1 >> >>"
    )
}

/// The page's display list for `mark`, which the interpreter must have read whole.
fn display_list(mark: (&str, &str), shading: &str) -> pdf_render::DisplayList {
    let document = Document::open(fixture(mark, shading)).expect("a valid exact-xref PDF");
    assert!(!document.was_recovered(), "the single xref is exact");
    let page = pdf_model::Pages::new(&document).get(0).expect("one page");
    let interpretation = pdf_model::interpret(&document, &page);
    assert!(
        interpretation.is_complete(),
        "the shading is read whole: {:?}",
        interpretation.unsupported
    );
    interpretation.display_list
}

/// How many pixels of `raster` carry the shading's paint: neither transparent nor the white a
/// backend may lay down as the page before the content, since every colour the shading's
/// function makes, from red to blue, has a zero green.
fn painted(raster: &Raster) -> usize {
    raster
        .data
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|rgba| rgba[3] != 0 && **rgba != [255; 4])
        .count()
}

type Backend = (
    &'static str,
    Box<dyn FnMut(&pdf_render::DisplayList) -> Raster>,
);

/// The processor's oracle, then the graphics device under each of its two coverage lanes.
fn backends() -> Vec<Backend> {
    let mut cpu = render_cpu::CpuRasterizer::new();
    gpu_lock_hook::install();
    let device = |coverage| {
        QuorraRasterizer::with_options(&raster_gpu::Options {
            coverage,
            ..render_raster::options()
        })
        .expect("the requested coverage is available")
        .with_medium(pdf_render::Medium::NONE)
    };
    let mut gpu = device(raster_gpu::Coverage::Gpu);
    let mut compute = device(raster_gpu::Coverage::Compute);
    let target = |list: &pdf_render::DisplayList| {
        TargetSpec::for_page(list, 1.0, 1 << 20).expect("a small page target")
    };
    vec![
        (
            "processor",
            Box::new(move |list| cpu.rasterize(list, target(list)).expect("a cpu raster")),
        ),
        (
            "gpu",
            Box::new(move |list| gpu.rasterize(list, target(list)).expect("a gpu raster")),
        ),
        (
            "compute",
            Box::new(move |list| {
                compute
                    .rasterize(list, target(list))
                    .expect("a compute raster")
            }),
        ),
    ]
}

#[test]
fn two_identical_circles_paint_nothing_on_every_backend_under_every_extension() {
    let mut backends = backends();
    for mark in MARKS {
        for extend in ["false false", "true false", "false true", "true true"] {
            let identical = display_list(mark, &radial("50 50 20 50 50 20", extend));
            for (name, draw) in &mut backends {
                assert_eq!(
                    painted(&draw(&identical)),
                    0,
                    "{name}, {:?} under /Extend [{extend}]: one blend circle is a ring of no area",
                    mark.0
                );
            }
        }
    }
}

#[test]
fn a_circle_one_unit_away_or_one_unit_larger_paints() {
    let mut backends = backends();
    // Extended at both ends, either family has an interior: a radius one unit larger grows past
    // the page, and a centre one unit away sweeps a band forty units tall as `s` runs both ways.
    for mark in MARKS {
        for coords in ["50 50 20 50 50 21", "50 50 20 51 50 20"] {
            let list = display_list(mark, &radial(coords, "true true"));
            for (name, draw) in &mut backends {
                assert!(
                    painted(&draw(&list)) > 0,
                    "{name}, {:?}, draws the family [{coords}]",
                    mark.0
                );
            }
        }
    }
}
