//! A lattice of a hundred thousand sites and more is painted whole (ISO 32000-2 §8.7.3.1).
//!
//! > When performing painting operations such as S (stroke) or f (fill), the PDF processor shall
//! > paint the cell on the current page as many times as necessary to fill an area.
//!
//! An A4 page at a step of two points is 125 000 sites and at half a point two million. Every
//! fixture below fills such a page, or most of it, with one tiling, and asks two things of the
//! raster: that the interpretation refuses nothing, and that each half of the page holds the ink the cell's own
//! geometry states — the share of the cell its marks cover, whatever the step. A tiling cut at a
//! count of sites leaves the upper half short (ADR 10202).

#![expect(
    clippy::arithmetic_side_effects,
    clippy::cast_precision_loss,
    reason = "test code: the figures are a page's own, and none is near what a float loses"
)]

use std::fmt::Write as _;

use pdf_render::{Rasterizer as _, TargetSpec};
use pdf_syntax::Document;
use render_cpu::CpuRasterizer;

/// The page's width and height, in points and in device pixels.
const PAGE: (f32, f32) = (595.0, 842.0);

/// The whole page painted with the pattern.
const WHOLE_PAGE: &str = "/Pattern cs /P0 scn 0 0 595 842 re f";

/// The steps every tiling is drawn at, and how far a half's mean may be from the geometry's there,
/// in levels of 255.
///
/// At half a point a pixel sums four cells whose marks are an eighth of it wide at the narrowest, and
/// each edge is rounded to the rasteriser's own grid within the pixel, always inwards.
const STEPS: [(f32, f32); 3] = [(2.0, 3.0), (1.0, 3.0), (0.5, 8.0)];

/// One tiling: a cell for a step, the page content that paints it, and the ink they state.
struct Tiling {
    name: &'static str,
    /// The pattern dictionary's own entries besides the steps, for a step.
    entries: fn(f32) -> String,
    /// The cell's content stream, for a step.
    cell: fn(f32) -> String,
    content: &'static str,
    /// The finest step the ink is stated for.
    finest: f32,
    /// The mean darkness of the upper and the lower half of the page, of 1.
    ink: (f32, f32),
}

/// A cell whose box is one step, coloured.
fn one_step(step: f32) -> String {
    format!("/PaintType 1 /BBox [0 0 {step} {step}]")
}

const TILINGS: [Tiling; 11] = [
    Tiling {
        name: "a rectangle over half the cell",
        entries: one_step,
        cell: |s| format!("0 g 0 0 {} {s} re f", s / 2.0),
        content: WHOLE_PAGE,
        finest: 0.5,
        ink: (0.5, 0.5),
    },
    // Table 74's box leaves nothing of the second mark, whatever the page holds past it.
    Tiling {
        name: "a rectangle over half the cell and one past its box",
        entries: one_step,
        cell: |s| format!("0 g 0 0 {} {s} re f {} 0 {s} {s} re f", s / 2.0, s * 2.0),
        content: WHOLE_PAGE,
        finest: 0.5,
        ink: (0.5, 0.5),
    },
    Tiling {
        name: "a ruled line",
        entries: one_step,
        cell: |s| format!("{} w 0 G 0 {} m {s} {} l S", s / 5.0, s / 2.0, s / 2.0),
        content: WHOLE_PAGE,
        finest: 0.5,
        ink: (0.2, 0.2),
    },
    Tiling {
        name: "a ring under the even-odd rule",
        entries: one_step,
        cell: |s| {
            format!(
                "0 g 0 0 {s} {s} re {q} {q} {h} {h} re f*",
                q = s / 4.0,
                h = s / 2.0
            )
        },
        content: WHOLE_PAGE,
        finest: 0.5,
        ink: (0.75, 0.75),
    },
    Tiling {
        name: "a ground and a mark on it",
        entries: one_step,
        cell: |s| {
            format!(
                "0.5 g 0 0 {s} {s} re f 0 g {q} {q} {h} {h} re f",
                q = s / 4.0,
                h = s / 2.0
            )
        },
        content: WHOLE_PAGE,
        // Half of 255 is 127 or 128, and a quarter of the cell is the black mark.
        finest: 0.5,
        ink: (0.625, 0.625),
    },
    Tiling {
        name: "an uncoloured cell",
        entries: |s| format!("/PaintType 2 /BBox [0 0 {s} {s}]"),
        cell: |s| format!("0 0 {} {s} re f", s / 2.0),
        content: "/CS cs 0 0 0 /P0 scn 0 0 595 842 re f",
        finest: 0.5,
        ink: (0.5, 0.5),
    },
    Tiling {
        name: "marks over the next cell's",
        entries: |s| format!("/PaintType 1 /BBox [0 0 {} {s}]", s * 1.5),
        cell: |s| format!("0 g 0 0 {} {} re f", s * 1.5, s / 2.0),
        content: WHOLE_PAGE,
        // Finer than a pixel, two sites that overlap composite their shares in it as two copies
        // of the cell do, and the union is not what either form leaves.
        finest: 2.0,
        ink: (0.5, 0.5),
    },
    // §11.6.7: the constant is the painted object's and its portions do not composite with one
    // another, so where two cells' marks meet the page is no darker.
    Tiling {
        name: "a translucent fill of marks over the next cell's",
        entries: |s| format!("/PaintType 1 /BBox [0 0 {} {s}]", s * 1.5),
        cell: |s| format!("0 g 0 0 {} {s} re f", s * 1.5),
        content: "/Half gs /Pattern cs /P0 scn 0 0 595 842 re f",
        finest: 1.0,
        ink: (0.5, 0.5),
    },
    Tiling {
        name: "a fill its box cuts on every side",
        entries: |s| format!("/PaintType 1 /BBox [0 0 {} {s}]", s / 2.0),
        cell: |s| format!("0 g {} {} {} {} re f", -s, s / 4.0, s * 3.0, s / 2.0),
        content: WHOLE_PAGE,
        finest: 0.5,
        ink: (0.25, 0.25),
    },
    // A quarter of the page's width is clipped off either side, and the matrix turns the lattice
    // by the angle of the 3-4-5 triangle.
    Tiling {
        name: "a turned lattice under a clip",
        entries: |s| format!("{} /Matrix [0.8 0.6 -0.6 0.8 7 3]", one_step(s)),
        cell: |s| format!("0 g 0 0 {} {s} re f", s / 2.0),
        content: "119 0 357 842 re W n /Pattern cs /P0 scn 0 0 595 842 re f",
        finest: 0.5,
        ink: (0.3, 0.3),
    },
    Tiling {
        name: "a bitmap that fills the cell",
        entries: one_step,
        cell: |s| format!("q {s} 0 0 {s} 0 0 cm BI /W 2 /H 2 /BPC 1 /CS /G /F /AHx ID 8040> EI Q"),
        content: WHOLE_PAGE,
        finest: 0.5,
        ink: (0.5, 0.5),
    },
];

/// A one-page document whose content paints with `tiling`'s pattern at `step`.
fn document(tiling: &Tiling, step: f32) -> Vec<u8> {
    let cell = (tiling.cell)(step);
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Contents 4 0 R /Resources << \
         /Pattern << /P0 5 0 R >> /ColorSpace << /CS [/Pattern /DeviceRGB] >> \
         /ExtGState << /Half << /ca 0.5 >> >> >> >>"
            .to_owned(),
        format!(
            "<< /Length {} >>\nstream\n{}\nendstream",
            tiling.content.len(),
            tiling.content
        ),
        format!(
            "<< /PatternType 1 /TilingType 1 {} /XStep {step} /YStep {step} /Resources << >> \
             /Length {} >>\nstream\n{cell}\nendstream",
            (tiling.entries)(step),
            cell.len()
        ),
    ];
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (index, object) in objects.iter().enumerate() {
        offsets.push(out.len());
        let _ = write!(out, "{} 0 obj\n{object}\nendobj\n", index + 1);
    }
    let xref_at = out.len();
    let _ = write!(out, "xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1);
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n",
        objects.len() + 1
    );
    out.into_bytes()
}

/// The mean darkness of the rows of `raster` from `first` up to `last`, of 1.
fn ink(raster: &pdf_render::Raster, first: usize, last: usize) -> f32 {
    let row = raster.width as usize * 4;
    let levels: f64 = raster.data[first * row..last * row]
        .as_chunks::<4>()
        .0
        .iter()
        .map(|pixel| f64::from(255 - pixel[1]))
        .sum();
    let mean = levels / ((last - first) * raster.width as usize) as f64 / 255.0;
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a share between nought and one, compared to the nearest hundredth"
    )]
    {
        mean as f32
    }
}

/// §8.7.3.1: the whole area is filled, at every step and for every kind of cell.
#[test]
fn a_fine_lattice_fills_the_page() {
    for tiling in &TILINGS {
        for (step, tolerance) in STEPS.into_iter().filter(|(step, _)| *step >= tiling.finest) {
            let document = Document::open(document(tiling, step)).expect("the fixture opens");
            let page = pdf_model::Pages::new(&document).get(0).expect("page one");
            let interpretation = pdf_model::interpret(&document, &page);
            assert!(
                interpretation.is_complete(),
                "{} every {step}: {:?}",
                tiling.name,
                interpretation.unsupported
            );
            let list = interpretation.display_list;
            let target = TargetSpec::for_page(&list, 1.0, 1 << 26).expect("an A4 page");
            assert_eq!((target.width as f32, target.height as f32), PAGE);
            let raster = CpuRasterizer::new()
                .rasterize(&list, target)
                .expect("the page is drawn");
            let half = raster.height as usize / 2;
            for (which, drawn, stated) in [
                ("upper", ink(&raster, 0, half), tiling.ink.0),
                ("lower", ink(&raster, half, 2 * half), tiling.ink.1),
            ] {
                assert!(
                    (drawn - stated).abs() * 255.0 <= tolerance,
                    "{} every {step}: the {which} half is {drawn:.3} dark and its cells {stated}",
                    tiling.name
                );
            }
        }
    }
}
