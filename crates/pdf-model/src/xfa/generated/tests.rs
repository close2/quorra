//! The conversion, each expected position derived from the XFA 3.3 page that places it and the
//! width §9.2.4 gives the glyph: a `draw` at `x="1in" y="1in"` (pages 266 and 662) on a letter
//! medium (pages 780–781), its one line's baseline the line's ascent below the top of its content
//! region (page 52), each glyph after the last by its width at the font's size, and every
//! position turned from XFA's y-down page into user space's y-up (page 267, §8.3.2.3).
//!
//! The face is §9.6.2.2's Helvetica, stated by name in `/DR`: `H` is 722 wide and `i` 222, and a
//! font with no descriptor reaches one em above the baseline and none below (§9.2.2's nominal
//! line, `pdf_font::LoadedFont::extent`), so a 10-point line's baseline is 10 points below its top.

use super::{Unconverted, page_one};
use crate::xfa::tests_support::document;
use pdf_render::{Color, Command, Paint};

/// Points in an inch (page 37).
const IN: f32 = 72.0;

/// A document whose XFA stream holds a template with `page_area`'s medium and `body` in its root
/// subform, and whose `/DR` holds Helvetica as `/Helv`.
pub(super) fn form(medium: &str, body: &str) -> pdf_syntax::Document {
    let xdp = format!(
        "<xdp:xdp xmlns:xdp=\"http://ns.adobe.com/xdp/\"><template><subform name=\"A\">\
         <pageSet><pageArea name=\"P\">{medium}<contentArea w=\"8in\" h=\"10in\"/></pageArea>\
         </pageSet>{body}</subform></template></xdp:xdp>"
    );
    let stream = format!("<< /Length {} >>\nstream\n{xdp}\nendstream", xdp.len());
    document(&[
        "<< /Type /Catalog /Pages 2 0 R /NeedsRendering true /AcroForm << /Fields [] /XFA 3 0 R \
         /DR << /Font << /Helv 4 0 R >> >> >> >>",
        "<< /Type /Pages /Kids [] /Count 0 >>",
        &stream,
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>",
    ])
}

const LETTER: &str = "<medium short=\"8.5in\" long=\"11in\"/>";

/// Each glyph's fill: where its origin lies, at what size, in what colour.
fn glyphs(list: &pdf_render::DisplayList) -> Vec<(f32, f32, f32, Color)> {
    list.commands()
        .iter()
        .filter_map(|command| match command {
            Command::Fill {
                transform,
                paint: Paint::Solid(colour),
                ..
            } => Some((transform.e, transform.f, transform.a, *colour)),
            _ => None,
        })
        .collect()
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-3
}

/// Pages 266, 52 and 734, and §9.2.4: "Hi" in 10-point Helvetica at one inch from the top-left
/// corner of an 8.5 × 11 inch page is an `H` at (72, 792 − 82) and an `i` 7.22 points after it,
/// both black, on a page the medium's size.
#[test]
fn a_draw_s_text_is_its_glyphs_where_the_layout_placed_them() {
    let document = form(
        LETTER,
        "<draw name=\"D\" x=\"1in\" y=\"1in\"><font typeface=\"Helvetica\" size=\"10pt\"/>\
         <value><text>Hi</text></value></draw>",
    );
    let generated = page_one(&document)
        .expect("an XFA resource")
        .expect("page one");
    assert_eq!(
        (
            generated.list.page_size.width,
            generated.list.page_size.height
        ),
        (8.5 * IN, 11.0 * IN)
    );
    let glyphs = glyphs(&generated.list);
    assert_eq!(glyphs.len(), 2, "{glyphs:?}");
    let baseline = 11.0 * IN - (IN + 10.0);
    assert!(
        near(glyphs[0].0, IN) && near(glyphs[0].1, baseline),
        "{glyphs:?}"
    );
    assert!(
        near(glyphs[1].0, IN + 7.22) && near(glyphs[1].1, baseline),
        "{glyphs:?}"
    );
    assert!(near(glyphs[0].2, 10.0));
    assert_eq!(glyphs[0].3, Color::BLACK);
    assert_eq!(generated.unsupplied, []);
    assert_eq!(generated.declined, []);
}

/// Page 742's `kerningMode="pair"`, by the pairs Adobe published for §9.6.2.2's Helvetica (ADR
/// 1916): `A` is 667 wide and `A V` kerns by −70, so `V` is drawn 6.67 − 0.70 points after `A`,
/// where the layout measured it, and nothing is declined (ADR 8445).
#[test]
fn a_pair_kerned_run_is_drawn_as_it_was_measured() {
    let document = form(
        LETTER,
        "<draw name=\"D\" x=\"1in\" y=\"1in\"><font typeface=\"Helvetica\" size=\"10pt\" \
         kerningMode=\"pair\"/><value><text>AV</text></value></draw>",
    );
    let generated = page_one(&document)
        .expect("an XFA resource")
        .expect("page one");
    let glyphs = glyphs(&generated.list);
    assert_eq!(glyphs.len(), 2, "{glyphs:?}");
    assert!(near(glyphs[0].0, IN), "{glyphs:?}");
    assert!(near(glyphs[1].0, IN + 6.67 - 0.70), "{glyphs:?}");
    assert_eq!(generated.declined, []);
}

/// A run read right to left (page 57: three U+2019s in a Hebrew draw resolve to its level 1) has
/// each pair's room displayed before the glyph whose pair it is: Helvetica's `quoteright` is 222
/// wide and kerns by −57 against the next, so the logically last glyph, drawn leftmost, stands a
/// full 2.22 points from the middle one only where the room went before it — 2.22 − 0.57 apart
/// both (ADR 8445).
#[test]
fn a_right_to_left_run_is_kerned_before_each_glyph_as_displayed() {
    let document = form(
        LETTER,
        "<draw name=\"D\" x=\"1in\" y=\"1in\" w=\"2in\" locale=\"he_IL\"><font \
         typeface=\"Helvetica\" size=\"10pt\" kerningMode=\"pair\"/><value><text>\
         \u{2019}\u{2019}\u{2019}</text></value></draw>",
    );
    let generated = page_one(&document)
        .expect("an XFA resource")
        .expect("page one");
    let glyphs = glyphs(&generated.list);
    assert_eq!(glyphs.len(), 3, "{glyphs:?}");
    assert!(near(glyphs[1].0 - glyphs[0].0, 2.22 - 0.57), "{glyphs:?}");
    assert!(near(glyphs[2].0 - glyphs[1].0, 2.22 - 0.57), "{glyphs:?}");
    // The run ends at the draw's right edge (page 282), the logically first glyph's room after
    // it being the pair it makes with nothing.
    assert!(near(glyphs[2].0 + 2.22, 3.0 * IN), "{glyphs:?}");
    assert_eq!(generated.declined, []);
}

/// Page 732: an `invisible` object takes its space and is not drawn; page 734: a font's `fill`
/// colours its text; page 58: a typeface `/DR` does not hold is set in a stand-in, named.
#[test]
fn an_invisible_draw_is_not_drawn_and_a_stand_in_is_named() {
    let document = form(
        LETTER,
        "<draw x=\"1in\" y=\"1in\" presence=\"invisible\"><font typeface=\"Helvetica\"/>\
         <value><text>Hidden</text></value></draw>\
         <draw x=\"1in\" y=\"2in\"><font typeface=\"Helvetica\" weight=\"bold\">\
         <fill><color value=\"255,0,0\"/></fill></font><value><text>R</text></value></draw>",
    );
    let generated = page_one(&document)
        .expect("an XFA resource")
        .expect("page one");
    let glyphs = glyphs(&generated.list);
    assert_eq!(glyphs.len(), 1, "{glyphs:?}");
    assert!(near(glyphs[0].0, IN));
    assert_eq!(
        glyphs[0].3,
        Color {
            r: 1.0,
            g: 0.0,
            b: 0.0,
            a: 1.0
        }
    );
    let unsupplied: Vec<_> = generated
        .unsupplied
        .iter()
        .map(|unsupplied| (unsupplied.font.typeface.as_str(), unsupplied.font.bold))
        .collect();
    assert_eq!(unsupplied, [("Helvetica", true)]);
}

/// Page 781: a medium naming only its stock states no size, and the page is not converted.
#[test]
fn a_page_with_no_medium_size_is_not_converted() {
    let document = form("<medium stock=\"letter\"/>", "");
    let refused = page_one(&document).expect("an XFA resource").map(|_| ());
    assert_eq!(refused, Err(Unconverted::NoSize.into()));
}

/// A document stating no XFA resource has no generated page.
#[test]
fn a_document_without_a_resource_generates_nothing() {
    let document = document(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [] /Count 0 >>",
    ]);
    assert!(page_one(&document).is_none());
}

/// Page 38: a draw's border is drawn under its text, its fill first and then its edges and
/// corners; pages 768–769: a `draw` holding a `line` is a stroke across its content region.
#[test]
fn a_border_and_a_figure_are_drawn_from_the_layout() {
    let document = form(
        LETTER,
        "<draw name=\"D\" x=\"1in\" y=\"1in\" w=\"2in\" h=\"1in\"><border><edge/><fill>\
         <color value=\"0,0,255\"/></fill></border><font typeface=\"Helvetica\" size=\"10pt\"/>\
         <value><text>Hi</text></value></draw>\
         <draw name=\"L\" x=\"1in\" y=\"3in\" w=\"1in\" h=\"1in\"><value><line/></value></draw>",
    );
    let generated = page_one(&document)
        .expect("an XFA resource")
        .expect("page one");
    let kinds: Vec<&str> = generated
        .list
        .commands()
        .iter()
        .map(|command| match command {
            Command::Fill {
                paint: Paint::Solid(colour),
                ..
            } if colour.b > 0.5 => "fill",
            Command::Fill { .. } => "glyph",
            Command::Stroke { .. } => "stroke",
            _ => "other",
        })
        .collect();
    let mut expected = vec!["fill"];
    expected.extend(["stroke"; 8]);
    expected.extend(["glyph"; 2]);
    expected.push("stroke");
    assert_eq!(kinds, expected);
}

/// Page 1208: rich text's underline and line through are drawn in the text's colour after its
/// glyphs, as wide as the run. Where each lies is the program's choice (ADR 7845, the constants
/// of [`crate::rich_text`]'s layout): "Hi" in 10-point Helvetica, 9.44 points wide (§9.2.4), is
/// underlined from a point below its baseline (a tenth of an em) to half a point below that (a
/// twentieth), and struck through from 2.8 points above the baseline (0.28 em).
#[test]
fn rich_text_s_decoration_is_drawn_under_and_through_its_run() {
    let document = form(
        LETTER,
        "<draw name=\"D\" x=\"1in\" y=\"1in\"><font typeface=\"Helvetica\" size=\"10pt\"/>\
         <value><exData contentType=\"text/html\"><body xmlns=\"http://www.w3.org/1999/xhtml\">\
         <p><span style=\"text-decoration:underline line-through\">Hi</span></p></body>\
         </exData></value></draw>",
    );
    let generated = page_one(&document)
        .expect("an XFA resource")
        .expect("page one");
    assert_eq!(generated.declined, []);
    let rules: Vec<pdf_render::Rect> = generated
        .list
        .commands()
        .iter()
        .filter_map(|command| match command {
            Command::Fill {
                path,
                transform,
                paint: Paint::Solid(colour),
                ..
            } if near(transform.a, 1.0) => {
                assert_eq!(*colour, Color::BLACK);
                path.bounds(*transform)
            }
            _ => None,
        })
        .collect();
    let baseline = 11.0 * IN - (IN + 10.0);
    let expected = [
        (baseline - 1.5, baseline - 1.0),
        (baseline + 2.8, baseline + 3.3),
    ];
    assert_eq!(rules.len(), expected.len(), "{rules:?}");
    for (rule, (bottom, top)) in rules.iter().zip(expected) {
        assert!(
            near(rule.min.x, IN) && near(rule.max.x, IN + 9.44),
            "{rule:?}"
        );
        assert!(
            near(rule.min.y, bottom) && near(rule.max.y, top),
            "{rule:?}"
        );
    }
}

/// Pages 742 to 744's lines of a `font`, where ADR 9579 puts them: "H H" in 10-point Helvetica
/// (§9.2.4: an `H` 7.22 points wide, a space 2.78) under a double underline broken at the word
/// boundary, through a double line and under one overline, both along the whole run. The words
/// are the stretches 0 to 7.22 and 10 to 17.22; each second line lies a point from the first.
#[test]
fn a_font_s_lines_are_drawn_by_their_count_and_period() {
    let document = form(
        LETTER,
        "<draw name=\"D\" x=\"1in\" y=\"1in\"><font typeface=\"Helvetica\" size=\"10pt\" \
         underline=\"2\" underlinePeriod=\"word\" lineThrough=\"2\" overline=\"1\"/>\
         <value><text>H H</text></value></draw>",
    );
    let generated = page_one(&document)
        .expect("an XFA resource")
        .expect("page one");
    assert_eq!(generated.declined, []);
    let lines: Vec<[f64; 4]> = generated
        .list
        .commands()
        .iter()
        .filter_map(|command| match command {
            Command::Fill {
                path, transform, ..
            } if near(transform.a, 1.0) => path.bounds(*transform),
            _ => None,
        })
        .map(|line| [line.min.x, line.max.x, line.min.y, line.max.y].map(f64::from))
        .collect();
    let baseline = 11.0 * 72.0 - 82.0;
    let expected = [
        (0.0, 7.22, -1.5),
        (10.0, 17.22, -1.5),
        (0.0, 7.22, -2.5),
        (10.0, 17.22, -2.5),
        (0.0, 17.22, 2.8),
        (0.0, 17.22, 3.8),
        (0.0, 17.22, 8.5),
    ];
    assert_eq!(lines.len(), expected.len(), "{lines:?}");
    for (line, (from, to, above)) in lines.iter().zip(expected) {
        let bottom = baseline + above;
        for (drawn, stated) in line
            .iter()
            .zip([72.0 + from, 72.0 + to, bottom, bottom + 0.5])
        {
            assert!((drawn - stated).abs() < 1e-3, "{line:?}");
        }
    }
}

/// Page 63's rule leader, drawn by ADR 1660's choices: "H\tH" in 10-point Helvetica with a stop
/// at one inch (page 61) leaves the room from the first `H`'s end, 7.22 points in (§9.2.4), to the
/// stop; `rule(solid 1pt)` fills it with one bar centred on the baseline, a point thick, in the
/// text's colour, and `rule(dashed 1pt)` with dashes two points long in cycles of four, whole
/// ones only, counted from the margin: the first at 8 points in (the first cycle that starts past
/// 7.22) and the last at 68, its cycle ending at the stop. Neither page states an example with a
/// rule; this is Example 2.17's form with a rule as its leader.
#[test]
fn a_rule_leader_is_drawn_across_its_room_in_the_text_s_colour() {
    let draw = |name: &str, y: &str, rule: &str| {
        format!(
            "<draw name=\"{name}\" x=\"1in\" y=\"{y}\"><font typeface=\"Helvetica\" \
             size=\"10pt\"/><para tabStops=\"left leader({rule}) 1in\"/><value><text>H\tH\
             </text></value></draw>"
        )
    };
    let document = form(
        LETTER,
        &(draw("S", "1in", "rule(solid 1pt)") + &draw("D", "2in", "rule(dashed 1pt)")),
    );
    let generated = page_one(&document)
        .expect("an XFA resource")
        .expect("page one");
    assert_eq!(generated.declined, []);
    let bars: Vec<pdf_render::Rect> = generated
        .list
        .commands()
        .iter()
        .filter_map(|command| match command {
            Command::Fill {
                path,
                transform,
                paint: Paint::Solid(colour),
                ..
            } if near(transform.a, 1.0) => {
                assert_eq!(*colour, Color::BLACK);
                path.bounds(*transform)
            }
            _ => None,
        })
        .collect();
    let solid_baseline = 11.0 * IN - (IN + 10.0);
    let dashed_baseline = 11.0 * IN - (2.0 * IN + 10.0);
    let mut expected = vec![(IN + 7.22, 2.0 * IN, solid_baseline)];
    expected.extend((2..18_u8).map(|cycle| {
        let at = IN + 4.0 * f32::from(cycle);
        (at, at + 2.0, dashed_baseline)
    }));
    assert_eq!(bars.len(), expected.len(), "{bars:?}");
    for (bar, (from, to, baseline)) in bars.iter().zip(expected) {
        assert!(
            near(bar.min.x, from)
                && near(bar.max.x, to)
                && near(bar.min.y, baseline - 0.5)
                && near(bar.max.y, baseline + 0.5),
            "{bar:?} is not {from}..{to} about {baseline}"
        );
    }
}

/// A rule leader aligned to the page (page 65: "aligned as though it started at the right edge of
/// the page"): the dashed rule of the test above, in a draw whose margin lies at 73, so that its
/// room runs from 80.22 to the stop at 145. The letter page's right edge, 612, is a multiple of
/// the four-point cycle, so the whole cycles start at 84 to 140 — where the margin's grid would
/// start them at 81 to 141 (ADR 8013).
#[test]
fn a_rule_leader_aligned_to_the_page_counts_its_dashes_from_the_page_s_edge() {
    let document = form(
        LETTER,
        "<draw name=\"D\" x=\"73pt\" y=\"1in\"><font typeface=\"Helvetica\" size=\"10pt\"/>\
         <para tabStops=\"left leader(rule(dashed 1pt) page) 1in\"/><value><text>H\tH</text>\
         </value></draw>",
    );
    let generated = page_one(&document)
        .expect("an XFA resource")
        .expect("page one");
    assert_eq!(generated.declined, []);
    let starts: Vec<f32> = generated
        .list
        .commands()
        .iter()
        .filter_map(|command| match command {
            Command::Fill {
                path,
                transform,
                paint: Paint::Solid(_),
                ..
            } if near(transform.a, 1.0) => path.bounds(*transform).map(|bar| bar.min.x),
            _ => None,
        })
        .collect();
    let expected: Vec<f32> = (21..36_u8).map(|cycle| 4.0 * f32::from(cycle)).collect();
    assert_eq!(starts.len(), expected.len(), "{starts:?}");
    assert!(
        starts
            .iter()
            .zip(&expected)
            .all(|(at, want)| near(*at, *want)),
        "{starts:?} is not {expected:?}"
    );
}

/// XFA 3.3 pages 55 and 732: a `draw` turned a quarter counterclockwise about its top-left
/// anchor at (1, 3) inches draws its border and its text turned. Its 2-by-1-inch extent covers x
/// 72–144 and y 72–216 on the layout's y-down page, so its fill covers y 576–720 in user space;
/// the `H` on its first baseline, 10 points below the top unturned, starts 10 points right of the
/// anchor and at its height, (82, 792 − 216), its advance running up the page, and the `i` 7.22
/// points above it (§9.2.4).
#[test]
fn a_turned_draw_is_drawn_turned_about_its_anchor() {
    let document = form(
        LETTER,
        "<draw name=\"D\" rotate=\"90\" x=\"1in\" y=\"3in\" w=\"2in\" h=\"1in\"><border>\
         <fill><color value=\"0,0,255\"/></fill></border><font typeface=\"Helvetica\" \
         size=\"10pt\"/><value><text>Hi</text></value></draw>",
    );
    let generated = page_one(&document)
        .expect("an XFA resource")
        .expect("page one");
    assert_eq!(generated.declined, []);
    let commands = generated.list.commands();
    let fill = commands
        .iter()
        .find(|command| {
            matches!(command, Command::Fill { paint: Paint::Solid(colour), .. } if colour.b > 0.5)
        })
        .and_then(|command| command.device_bounds(pdf_render::Transform::IDENTITY))
        .expect("the border's fill");
    assert!(
        near(fill.min.x, IN)
            && near(fill.max.x, 2.0 * IN)
            && near(fill.min.y, 8.0 * IN)
            && near(fill.max.y, 10.0 * IN),
        "{fill:?}"
    );
    let turned: Vec<(f32, f32, f32, f32, f32, f32)> = commands
        .iter()
        .filter_map(|command| match command {
            Command::Fill {
                transform,
                paint: Paint::Solid(colour),
                ..
            } if colour.b < 0.5 => Some((
                transform.a,
                transform.b,
                transform.c,
                transform.d,
                transform.e,
                transform.f,
            )),
            _ => None,
        })
        .collect();
    assert_eq!(turned.len(), 2, "{turned:?}");
    let top = 11.0 * IN - 3.0 * IN;
    for ((a, b, c, d, e, f), up) in turned.iter().zip([0.0, 7.22]) {
        assert!(
            near(*a, 0.0) && near(*b, 10.0) && near(*c, -10.0) && near(*d, 0.0),
            "{turned:?}"
        );
        assert!(near(*e, IN + 10.0) && near(*f, top + up), "{turned:?}");
    }
}

/// A form whose one signature widget is page one's, beside the signature field `field` (object 5,
/// with a signature dictionary as object 6 and, where `widget` is given, a widget kid as object 7):
/// the remarks page one declines.
fn signed_with(field: &str, widget: Option<&str>) -> Vec<String> {
    let xdp = "<xdp:xdp xmlns:xdp=\"http://ns.adobe.com/xdp/\"><template><subform name=\"A\">\
               <pageSet><pageArea name=\"P\"><medium short=\"8.5in\" long=\"11in\"/>\
               <contentArea w=\"8in\" h=\"10in\"/></pageArea></pageSet><field name=\"S\" \
               w=\"2in\" h=\"0.5in\"><ui><signature/></ui></field></subform></template></xdp:xdp>";
    let stream = format!("<< /Length {} >>\nstream\n{xdp}\nendstream", xdp.len());
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R /NeedsRendering true /AcroForm << /Fields [5 0 R] \
         /XFA 3 0 R /DR << /Font << /Helv 4 0 R >> >> >> >>"
            .to_owned(),
        "<< /Type /Pages /Kids [] /Count 0 >>".to_owned(),
        stream,
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>"
            .to_owned(),
        field.to_owned(),
        "<< /Type /Sig /Filter /Adobe.PPKLite /Contents <00> >>".to_owned(),
    ];
    objects.extend(widget.map(str::to_owned));
    let objects: Vec<&str> = objects.iter().map(String::as_str).collect();
    let generated = page_one(&document(&objects))
        .expect("an XFA resource")
        .expect("page one");
    generated
        .declined
        .iter()
        .map(|remark| remark.object.clone())
        .collect()
}

/// ISO 32000-2 §12.7.5.5: a signed field's widget appearance "defines the field's visual
/// appearance on the page", and "\[s]ignature fields that are not intended to be visible shall have
/// an annotation rectangle that has zero height and width. PDF processors shall treat such
/// signatures as not visible", nor where `/F` sets `Hidden` or `NoView`. Only a visible signed signature has a
/// signed appearance for XFA 3.3's signature widget to display (pages 496 and 567), which page one
/// does not draw and so declines; an invisible one leaves the widget its frame (ADR 8750).
#[test]
fn only_a_visible_signed_signature_holds_back_a_signature_widget() {
    let merged = |rect: &str, flags: u8| {
        format!(
            "<< /FT /Sig /T (S) /V 6 0 R /Type /Annot /Subtype /Widget /Rect {rect} /F {flags} >>"
        )
    };
    assert_eq!(
        signed_with(&merged("[0 0 0 0]", 4), None),
        Vec::<String>::new()
    );
    assert_eq!(signed_with(&merged("[10 10 154 46]", 4), None), ["S"]);
    // A zero width alone is not §12.7.5.5's "zero height and width".
    assert_eq!(signed_with(&merged("[10 10 10 46]", 4), None), ["S"]);
    assert_eq!(
        signed_with(&merged("[10 10 154 46]", 2), None),
        Vec::<String>::new()
    );
    assert_eq!(
        signed_with(&merged("[10 10 154 46]", 32), None),
        Vec::<String>::new()
    );
    let parent = "<< /FT /Sig /T (S) /V 6 0 R /Kids [7 0 R] >>";
    let kid =
        |rect: &str| format!("<< /Type /Annot /Subtype /Widget /Parent 5 0 R /Rect {rect} >>");
    assert_eq!(signed_with(parent, Some(&kid("[10 10 154 46]"))), ["S"]);
    assert_eq!(
        signed_with(parent, Some(&kid("[0 0 0 0]"))),
        Vec::<String>::new()
    );
    // Unsigned: no signature dictionary, nothing to display.
    assert_eq!(
        signed_with("<< /FT /Sig /T (S) /Rect [10 10 154 46] >>", None),
        Vec::<String>::new()
    );
}
