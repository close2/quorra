//! Which embedded Type 1 and CFF programs state a charstring point that is not a whole unit, and
//! how far the dependency's drawing moved it.
//!
//! The instrument behind ADR 7837. `read-fonts`' `TransformSink` keeps every charstring point only
//! in whole units, rounded toward negative infinity, before it applies any matrix; a Type 2
//! charstring's operands are 16.16 fixed-point or real numbers (Adobe Technical Note #5177, section
//! 3.2) and a Type 1 charstring reaches a fraction through `div` (Adobe Type 1 Font Format, section
//! 6.4), so a point the program states at 100.5 was drawn at 100. This draws every glyph of every
//! embedded Type 1, bare CFF and OpenType CFF program under the roots given twice — through the
//! dependency's own drawing and through the tree's — and prints, for each program where the two
//! differ, how many glyphs and points moved and the largest distance one moved: in the program's
//! units, in ems, and in device pixels at 12 point and 150 dots per inch (an em of 25 pixels).
//! A program is read by what its bytes are, as the tree reads it, whatever `/Subtype` says.
//!
//! ```sh
//! cargo run --release -p pdf-font --example fractional_point_census -- doc
//! ```

#![expect(
    clippy::print_stdout,
    reason = "an example whose whole product is a census"
)]

use pdf_syntax::{Document, FileBytes, Object};
use skrifa::outline::{DrawSettings, OutlinePen};
use skrifa::prelude::{LocationRef, Size};
use skrifa::raw::ps::cff::CffFontRef;
use skrifa::raw::ps::type1::Type1Font;
use skrifa::raw::types::GlyphId;
use skrifa::raw::{FontRef, TableProvider};

/// Every point a glyph's outline visits, in order, control points included.
#[derive(Default)]
struct Points(Vec<(f32, f32)>);

impl OutlinePen for Points {
    fn move_to(&mut self, x: f32, y: f32) {
        self.0.push((x, y));
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.0.push((x, y));
    }
    fn quad_to(&mut self, cx: f32, cy: f32, x: f32, y: f32) {
        self.0.extend([(cx, cy), (x, y)]);
    }
    fn curve_to(&mut self, cx0: f32, cy0: f32, cx1: f32, cy1: f32, x: f32, y: f32) {
        self.0.extend([(cx0, cy0), (cx1, cy1), (x, y)]);
    }
    fn close(&mut self) {}
}

/// One program's census: its kind, units per em, and what moved between the dependency's drawing
/// and the tree's.
struct Census {
    kind: &'static str,
    units_per_em: f64,
    glyphs: usize,
    glyphs_moved: usize,
    /// Glyphs whose two drawings visit a different number of points: a degenerate segment the
    /// dependency's filter dropped at whole units and the stated points keep, or the reverse.
    glyphs_reshaped: usize,
    points: usize,
    points_moved: usize,
    /// The largest distance a point moved along either axis, in the program's units.
    farthest: f64,
}

impl Census {
    fn new(kind: &'static str, units_per_em: f64) -> Self {
        Self {
            kind,
            units_per_em,
            glyphs: 0,
            glyphs_moved: 0,
            glyphs_reshaped: 0,
            points: 0,
            points_moved: 0,
            farthest: 0.0,
        }
    }

    /// One glyph, as the dependency drew it and as the tree draws it.
    fn glyph(&mut self, dependency: &Points, tree: &Points) {
        self.glyphs = self.glyphs.saturating_add(1);
        if dependency.0.len() != tree.0.len() {
            self.glyphs_reshaped = self.glyphs_reshaped.saturating_add(1);
            return;
        }
        let mut moved = false;
        for (&(ax, ay), &(bx, by)) in dependency.0.iter().zip(&tree.0) {
            self.points = self.points.saturating_add(1);
            let distance = f64::from((ax - bx).abs().max((ay - by).abs()));
            if distance > 0.0 {
                moved = true;
                self.points_moved = self.points_moved.saturating_add(1);
                self.farthest = self.farthest.max(distance);
            }
        }
        if moved {
            self.glyphs_moved = self.glyphs_moved.saturating_add(1);
        }
    }

    fn moved(&self) -> bool {
        self.glyphs_moved > 0 || self.glyphs_reshaped > 0
    }
}

/// A Type 1 program: the dependency's `Type1Font::draw` against `pdf_font::type1::Program::draw`.
/// A program whose matrix the tree restates (ADR 7813) moves by more than the rounding; the
/// largest distance says which.
fn type1(data: &[u8]) -> Option<Census> {
    let font = Type1Font::new(data).ok()?;
    let program = pdf_font::type1::Program::parse(data).ok()?;
    let mut census = Census::new("Type1", f64::from(font.upem()));
    for glyph in 0..font.num_glyphs() {
        let Ok(id) = u16::try_from(glyph) else {
            break;
        };
        let (mut dependency, mut tree) = (Points::default(), Points::default());
        if font
            .draw(GlyphId::new(glyph), None, &mut dependency)
            .is_err()
            || program.draw(id, &mut tree).is_err()
        {
            continue;
        }
        census.glyph(&dependency, &tree);
    }
    Some(census)
}

/// A bare CFF program, or an OpenType font's `CFF ` table read at `units_per_em`: the dependency's
/// drawing (`CffFontRef::draw`, or `skrifa`'s outline for an OpenType font) against
/// `pdf_font::cff::draw`.
fn cff(data: &[u8], sfnt: Option<&FontRef<'_>>) -> Option<Census> {
    let (table, units_per_em, kind) = match sfnt {
        Some(font) => (
            font.cff().ok()?.offset_data().as_bytes(),
            font.head().ok().map(|head| i32::from(head.units_per_em())),
            "OpenType CFF",
        ),
        None => (data, None, "CFF"),
    };
    let font = CffFontRef::new_cff(table, 0, units_per_em).ok()?;
    // The tree's bare reader opens the table at the CFF's own units per em; where the face's `head`
    // states another, the two drawings are in different units and are not compared.
    if units_per_em.is_some_and(|upem| upem != font.upem()) {
        println!(
            "# {kind} at head units per em {units_per_em:?}, the CFF's {}: not compared",
            font.upem()
        );
        return None;
    }
    let mut census = Census::new(kind, f64::from(font.upem()));
    let outlines = sfnt.map(skrifa::MetadataProvider::outline_glyphs);
    for glyph in 0..font.num_glyphs() {
        let Ok(id) = u16::try_from(glyph) else {
            break;
        };
        let gid = GlyphId::new(glyph);
        let mut dependency = Points::default();
        let drawn = match &outlines {
            Some(outlines) => outlines.get(gid).is_some_and(|outline| {
                outline
                    .draw(
                        DrawSettings::unhinted(Size::unscaled(), LocationRef::default()),
                        &mut dependency,
                    )
                    .is_ok()
            }),
            None => font
                .subfont_index(gid)
                .and_then(|index| font.subfont(index, &[]).ok())
                .is_some_and(|subfont| {
                    font.draw(&subfont, gid, &[], None, &mut dependency).is_ok()
                }),
        };
        let mut tree = Points::default();
        if !drawn || pdf_font::cff::draw(table, id, &mut tree).is_err() {
            continue;
        }
        census.glyph(&dependency, &tree);
    }
    Some(census)
}

fn main() {
    let roots: Vec<String> = std::env::args().skip(1).collect();
    let roots = if roots.is_empty() {
        vec!["doc".to_owned()]
    } else {
        roots
    };
    let mut files = Vec::new();
    for root in &roots {
        collect(std::path::Path::new(root), &mut files);
    }
    files.sort();

    let mut documents = 0usize;
    let mut programs = 0usize;
    let mut fractional_programs = 0usize;
    let mut fractional_documents = 0usize;
    for path in &files {
        let Ok(bytes) = FileBytes::on_disk(path) else {
            continue;
        };
        let Ok(document) = Document::open(bytes) else {
            continue;
        };
        documents = documents.saturating_add(1);
        let mut this_document = false;
        for number in document.xref().object_numbers() {
            let object = document.get(pdf_syntax::ObjectId::new(number, 0));
            let Some(stream) = object.as_stream() else {
                continue;
            };
            // ISO 32000-2 §9.9's Table 125: `/Length1` marks a bare Type 1 program (and a TrueType
            // one, which does not read as Type 1); a `/FontFile3` states its format as `/Subtype`,
            // but a program is read by what its bytes are, as the tree reads it: an `sfnt` under
            // `/CIDFontType0C` is an OpenType font.
            let type1_program = !matches!(document.get_key(&stream.dict, "Length1"), Object::Null);
            let font_file3 = document
                .get_key(&stream.dict, "Subtype")
                .as_name()
                .is_some();
            if !type1_program && !font_file3 {
                continue;
            }
            let Some(data) = document.decoded_stream_data(stream) else {
                continue;
            };
            let census = match data.get(..4) {
                Some(b"OTTO" | b"true" | [0, 1, 0, 0]) => {
                    let Ok(font) = FontRef::new(&data) else {
                        continue;
                    };
                    cff(&data, Some(&font))
                }
                Some([1, _, _, _]) => cff(&data, None),
                _ if type1_program => type1(&data),
                _ => None,
            };
            let Some(census) = census else {
                continue;
            };
            programs = programs.saturating_add(1);
            if !census.moved() {
                continue;
            }
            fractional_programs = fractional_programs.saturating_add(1);
            this_document = true;
            let em = census.farthest / census.units_per_em;
            println!(
                "{}\t{number}\t{}\tupem {}\tglyphs moved {}/{}\treshaped {}\tpoints {}/{}\tmax {:.4} units\t{:.6} em\t{:.3} px",
                path.display(),
                census.kind,
                census.units_per_em,
                census.glyphs_moved,
                census.glyphs,
                census.glyphs_reshaped,
                census.points_moved,
                census.points,
                census.farthest,
                em,
                em * 25.0,
            );
        }
        if this_document {
            fractional_documents = fractional_documents.saturating_add(1);
        }
    }
    println!(
        "# {} files, {documents} opened, {programs} Type 1 and CFF programs; \
         {fractional_programs} programs in {fractional_documents} documents draw differently from the dependency",
        files.len()
    );
}

/// Every `.pdf` under `dir`, recursively.
fn collect(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "pdf") {
            out.push(path);
        }
    }
}
