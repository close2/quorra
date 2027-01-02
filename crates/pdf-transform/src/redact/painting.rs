//! Path construction and painting under a redaction region, ISO 32000-2 §8.5 and §12.5.6.23.
//!
//! The construction operators (§8.5.2) build a [`PathObject`] a subpath at a time; the painting
//! operator (§8.5.3) decides whether the object is kept, dropped or cut to the complement of the
//! region ([`super::paths`]), and a stroke is restated as the outline it paints (§8.5.3.2).

use pdf_syntax::object::{Dictionary, Name, Object};

use super::located::{Built, Category, Key};
use super::{
    ARC_TOLERANCE, GraphicsState, Operand, PathObject, Walk, admits_a_cut, cut_to_complement,
    mapping, overlaps, paths, paths_again, plain_numbers, split_open, split_subpaths,
};

/// How far two areas of the page may be apart, in square points, and be reckoned one. It is a rounding of the
/// sums and no mark: a line this area would be as thin as a hundred-thousandth of a point over a tenth of one.
const SAME_AREA: f64 = 1e-6;

/// Which transparency group §11.7.4.4 encloses a combined fill and stroke in.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Group {
    /// "In all other cases, a non-isolated knockout group shall be established."
    Knockout,
    /// Where both overprint parameters are true and the two alpha constants equal: "a
    /// non-isolated, non-knockout transparency group".
    Overprinting,
}

impl GraphicsState {
    /// The group a fill and a stroke painted in this state have to be written in to composite as
    /// one object, or `None` where painting one after the other marks the same.
    ///
    /// An opaque stroke under the Normal blend mode replaces the fill it covers, with or without
    /// a group; any other shows it, and so does one a soft mask thins.
    fn fill_and_stroke_group(&self) -> Option<Group> {
        let opaque = self.fill_alpha >= 1.0 && self.stroking_alpha >= 1.0;
        if opaque && self.blend.is_none() && !self.soft_masked {
            return None;
        }
        let equal = (self.fill_alpha - self.stroking_alpha).abs() <= 0.0;
        Some(if self.fill_overprint && self.stroke_overprint && equal {
            Group::Overprinting
        } else {
            Group::Knockout
        })
    }
}

/// A box around every piece, or `None` where there is none.
fn bounds(pieces: &[paths::SubPath]) -> Option<kurbo::Rect> {
    pieces
        .iter()
        .map(kurbo::Shape::bounding_box)
        .reduce(|whole, piece| whole.union(piece))
}

/// A box around both, where either is stated.
fn union(one: Option<kurbo::Rect>, other: Option<kurbo::Rect>) -> Option<kurbo::Rect> {
    match (one, other) {
        (Some(one), Some(other)) => Some(one.union(other)),
        (one, other) => one.or(other),
    }
}

/// One operator whose operand is a resource name.
pub(super) fn named_operator(name: &[u8], keyword: &str) -> Vec<u8> {
    let mut out = b"/".to_vec();
    out.extend_from_slice(name);
    out.push(b' ');
    out.extend_from_slice(keyword.as_bytes());
    out.push(b'\n');
    out
}

impl Walk<'_> {
    /// `m` (§8.5.2.1): begins a new subpath at the given point.
    pub(super) fn begin_subpath(&mut self, operands: &[(Operand, usize)]) {
        self.open_path(operands);
        let numbers = plain_numbers(operands);
        if let Some(path) = self.path.as_mut()
            && let [x, y] = numbers.as_slice()
        {
            path.begin(*x, *y);
        }
    }

    /// `l` (§8.5.2.1): appends a straight segment to the subpath under construction.
    pub(super) fn extend_subpath(&mut self, operands: &[(Operand, usize)]) {
        self.open_path(operands);
        let numbers = plain_numbers(operands);
        if let Some(path) = self.path.as_mut()
            && let [x, y] = numbers.as_slice()
        {
            path.line(*x, *y);
        }
    }

    /// `c`, `v`, `y` (§8.5.2.2): a cubic Bézier, in the three spellings the clause gives it.
    ///
    /// `c` states all three remaining control points, and the curve runs from the current point
    /// to the last of them.
    /// `v` states two pairs and uses the current point as its first control point; `y` states two
    /// pairs and uses the final point as its second. All three are one curve, and the cut splits
    /// it at the parameter where it crosses the region's edge rather than flattening it
    /// (`paths::crossings`, ADR 1236).
    pub(super) fn curve_subpath(&mut self, keyword: &[u8], operands: &[(Operand, usize)]) {
        self.open_path(operands);
        let numbers = plain_numbers(operands);
        let Some(path) = self.path.as_mut() else {
            return;
        };
        match (keyword, numbers.as_slice()) {
            (b"c", [x1, y1, x2, y2, x3, y3]) => path.curve(
                kurbo::Point::new(*x1, *y1),
                kurbo::Point::new(*x2, *y2),
                kurbo::Point::new(*x3, *y3),
            ),
            (b"v", [x2, y2, x3, y3]) => {
                // With no current point the curve is not drawn, so its first control point is any.
                let current = path
                    .current_point
                    .unwrap_or_else(|| kurbo::Point::new(*x2, *y2));
                path.curve(
                    current,
                    kurbo::Point::new(*x2, *y2),
                    kurbo::Point::new(*x3, *y3),
                );
            }
            (b"y", [x1, y1, x3, y3]) => {
                let end = kurbo::Point::new(*x3, *y3);
                path.curve(kurbo::Point::new(*x1, *y1), end, end);
            }
            _ => {}
        }
    }

    /// `re` (§8.5.2.1): a complete rectangular subpath, which closes itself.
    pub(super) fn add_rectangle(&mut self, operands: &[(Operand, usize)]) {
        self.open_path(operands);
        let numbers = plain_numbers(operands);
        if let Some(path) = self.path.as_mut()
            && let [x, y, w, h] = numbers.as_slice()
        {
            path.rectangle(*x, *y, *w, *h);
        }
    }

    /// `h` (§8.5.2.1): closes the subpath under construction.
    pub(super) fn close_subpath(&mut self) {
        if let Some(path) = self.path.as_mut() {
            path.close();
        }
    }

    /// Opens a path object if none is open, remembering where its first operand starts — the
    /// offset a cut's replacement bytes begin at.
    fn open_path(&mut self, operands: &[(Operand, usize)]) {
        if self.path.is_none() {
            let start = operands.first().map_or(0, |(_, at)| *at);
            self.path = Some(PathObject::new(start, self.ctm));
        }
    }

    /// A painted path that meets the region has the region's share of its marks **cut out**
    /// (§12.5.6.23: the content is removed, not covered), or the page is refused by name where
    /// the cut cannot be taken exactly (trap 5, principle 1).
    ///
    /// The surviving geometry replaces the whole path object — its construction operators and
    /// its painting operator — so the coordinates that described the removed marks are gone from
    /// the file rather than clipped away. [`paths`] is the construction and its exactness
    /// argument; what is decided here is which paths it may be applied to.
    ///
    /// **A painting operator states up to two marks and each is cut on its own.** §8.5.3 gives
    /// `B` and its three relatives a fill *and* a stroke, and the two are different regions in
    /// different colours: the fill is the path's interior with §8.5.3.1's implicit close, the
    /// stroke is the outline §8.5.3.2 marks along it. So the replacement is the cut fill painted
    /// first and the cut outline second, which is the clause's own order — "\[f]ill and then
    /// stroke the path". ADR 1236.
    pub(super) fn paint_path(
        &mut self,
        keyword: &[u8],
        keyword_start: usize,
    ) -> Result<(), String> {
        let Some(mut path) = self.path.take() else {
            return Ok(());
        };
        path.finish();
        self.cut_path(&path, keyword, keyword_start)?;
        // §8.5.4: "[a]fter the path has been painted, the clipping path in the graphics state shall
        // be set to the intersection", so the marks are asked about under the clip in force before.
        self.narrow_clip(&path);
        Ok(())
    }

    /// The marks of one painting operator, cut where they meet a region ([`Self::paint_path`]).
    fn cut_path(
        &mut self,
        path: &PathObject,
        keyword: &[u8],
        keyword_start: usize,
    ) -> Result<(), String> {
        let Some(bbox) = path.bbox else {
            return Ok(());
        };
        self.painted = self.painted.saturating_add(1);
        if self.reading_back
            && !self.in_cell
            && let Some(bytes) = path.bytes.as_deref()
        {
            paths_again::record(
                &mut self.painted_again,
                (bytes, keyword),
                path.ctm,
                &self.graphics,
            );
        }
        // §8.5.3.1 and §8.5.3.2: which of the two marks this operator makes, and whether it
        // closes the current subpath first ("s … the same effect as the sequence h S").
        let (fill, stroked, closes) = match keyword {
            b"f" | b"F" => (Some("f"), false, false),
            b"f*" => (Some("f*"), false, false),
            b"S" => (None, true, false),
            b"s" => (None, true, true),
            b"B" => (Some("f"), true, false),
            b"B*" => (Some("f*"), true, false),
            b"b" => (Some("f"), true, true),
            b"b*" => (Some("f*"), true, true),
            _ => return Ok(()),
        };
        // A stroke's marks reach past the path's own points by half the line width and by what a
        // join adds, so the box the region is tested against is widened by that much first.
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a line width carried into device space is a page coordinate, inside f32"
        )]
        let reach = if stroked {
            (self.graphics.stroke_reach().abs() * mapping(path.ctm).norm()) as f32
        } else {
            0.0
        };
        let widened = [
            bbox[0] - reach,
            bbox[1] - reach,
            bbox[2] + reach,
            bbox[3] + reach,
        ];
        if !self.regions.iter().any(|region| overlaps(*region, widened))
            || !self.paints_under_a_region(path, fill.is_some(), stroked.then_some(closes))
        {
            // The path is nowhere near a redaction: its bytes cross the output untouched, and a
            // pattern it paints in is drawn as the producer wrote it.
            if fill.is_some()
                && let Some(selected) = self.graphics.fill_pattern.clone()
            {
                self.pattern_drawn_unasked(&selected, widened);
            }
            if stroked && let Some(selected) = self.graphics.stroke_pattern.clone() {
                self.pattern_drawn_unasked(&selected, widened);
            }
            return Ok(());
        }
        self.clip_filled(widened, self.graphics.fill_look());
        admits_a_cut(path)?;
        if fill.is_some()
            && let Some(selected) = self.graphics.fill_pattern.clone()
        {
            let certain = self.certainly_filled(path, reach);
            self.pattern_admits_a_cut(&selected, widened, &certain)?;
        }
        if stroked && let Some(selected) = self.graphics.stroke_pattern.clone() {
            let certain = self.certainly_stroked(path);
            self.pattern_admits_a_cut(&selected, widened, &certain)?;
        }
        let mut replacement = self.cut_marks(path, fill, stroked.then_some(closes))?;
        self.took_whole(replacement.is_empty());
        // §8.5.4's boundary, stated after the marks the producer stated it with: the marks above were
        // painted under the clip already in force, and this sets the clip to its intersection with
        // the path the producer constructed — which is the order the clause states and the same
        // clip every later mark on the page is held to (ADR 1248). A shape is stated without its
        // part under the regions, and what is not cut is the producer's own bytes, then `n`.
        if path.clips.is_some() {
            if let Some(boundary) = self.cut_clip(path) {
                replacement.extend_from_slice(&boundary);
            } else if let Some(bytes) = path.bytes.as_ref() {
                replacement.extend_from_slice(bytes);
                replacement.extend_from_slice(b"\nn\n");
            }
        }
        self.paths_cut = self.paths_cut.saturating_add(1);
        self.edits.push((
            path.start,
            keyword_start.saturating_add(keyword.len()),
            replacement,
        ));
        Ok(())
    }

    /// Whether any mark of a path, or the clip it sets, may lie under a region: decided by the box around each
    /// subpath of the area and of the stroke's own outline. The box the caller tests first counts every join as the
    /// longest mitre, which for a wide line is many times what it paints.
    fn paints_under_a_region(&self, path: &PathObject, fills: bool, stroke: Option<bool>) -> bool {
        // A line of no width has no outline, and a mapping onto a line is for `admits_a_cut` to refuse.
        let to_display = mapping(path.ctm);
        if (stroke.is_some() && self.graphics.width <= 0.0) || to_display.norm() <= 0.0 {
            return true;
        }
        let mut painted = Vec::new();
        if fills || path.clips.is_some() {
            painted.extend(path.filled_rings());
        }
        if let Some(closes) = stroke {
            painted.extend(self.stroke_outline(path, closes));
        }
        self.region_bounds()
            .iter()
            .any(|region| (painted.iter()).any(|one| paths::reaches(one, *region, to_display)))
    }

    /// What the regions leave of a path's marks, as the operators that paint it: the interior by
    /// the operator `fill`, and the outline where `stroke` says it is stroked, whether its current
    /// subpath is closed first.
    fn cut_marks(
        &mut self,
        path: &PathObject,
        fill: Option<&str>,
        stroke: Option<bool>,
    ) -> Result<Vec<u8>, String> {
        let regions = self.region_bounds();
        let to_display = mapping(path.ctm);
        let mut replacement: Vec<u8> = Vec::new();
        let mut marked: Option<kurbo::Rect> = None;
        if let Some(fill) = fill {
            let cut = cut_to_complement(&path.filled_rings(), &regions, to_display)?;
            if !cut.is_empty() {
                marked = bounds(&cut);
                let mut text = String::new();
                paths::write_polygons(&mut text, &cut);
                text.push_str(fill);
                text.push('\n');
                replacement.extend_from_slice(text.as_bytes());
            }
        }
        // What is left of the fill, and whether the stroke over it composites with it as one object.
        let filled = (!replacement.is_empty() && stroke.is_some())
            .then(|| self.graphics.fill_and_stroke_group())
            .flatten()
            .map(|group| (group, replacement.len()));
        // The states the stroke is restated with belong to the group's own resources then.
        let outer = filled.map(|_| std::mem::take(&mut self.added_states));
        if let Some(closes) = stroke
            && self.graphics.width <= 0.0
        {
            let (bytes, along) = self.cut_hairline(path, closes, &regions, to_display)?;
            replacement.extend_from_slice(&bytes);
            marked = union(marked, along);
        } else if let Some(closes) = stroke {
            let outline = self.stroke_outline(path, closes);
            let cut = cut_to_complement(&outline, &regions, to_display)?;
            let as_lines = (filled.is_none() && !cut.is_empty())
                .then(|| self.cut_as_lines(path, closes, &cut))
                .flatten();
            if let Some(lines) = as_lines {
                replacement.extend_from_slice(&lines);
            } else if !cut.is_empty() {
                if !self.stroking_colour_is_nameable() {
                    return Err(
                        "§8.10.1: a stroke meets the region in a colour an enclosing content \
                         stream selected by a name of its own resources, which the stream the \
                         stroke stands in cannot restate; the page is refused"
                            .to_owned(),
                    );
                }
                marked = union(marked, bounds(&cut));
                let colour = self.graphics.non_stroking_colour();
                let restated = self.restate_stroke();
                let mut text = String::new();
                paths::write_polygons(&mut text, &cut);
                // Balanced inside the replacement (§8.4.2), so the fill colour, alpha and
                // overprint the producer set for whatever comes next are the ones that come back.
                replacement.extend_from_slice(b"q\n");
                replacement.extend_from_slice(&restated);
                replacement.extend_from_slice(&colour);
                replacement.extend_from_slice(text.as_bytes());
                // §8.5.3.2's marks are the region the outline encloses, and `kurbo::stroke` winds
                // every contour of that outline the same way — so the nonzero rule is the one
                // that paints it, and `f*` would put holes where the outline overlaps itself.
                replacement.extend_from_slice(b"f\nQ\n");
            }
        }
        if let Some(outer) = outer {
            let inner = std::mem::replace(&mut self.added_states, outer);
            if let Some((group, fill_ends)) = filled
                && replacement.len() > fill_ends
                && let Some(marked) = marked
            {
                // The group's box clips (§8.10.2), so it stands an inch of the page clear of the
                // marks: a zero-width line is a device pixel wide whatever the device, and an edge
                // the box fell on would be covered in part twice over.
                let inch = to_display.reach_of(72.0);
                let clear = marked.inflate(inch, inch);
                replacement = self.as_one_object(group, &replacement, clear, inner)?;
            }
        }
        Ok(replacement)
    }

    /// The `gs` that gives a fill of a surviving outline the stroke's own alpha and overprint, or
    /// nothing where the fill's already are.
    ///
    /// A fill takes the non-stroking members of two pairs Table 51 keeps apart — §11.6.4.4's two
    /// alpha constants, one for strokes and one for everything else, and the two overprint
    /// parameters "one for stroking and one for all other painting operations" —
    /// and no operator sets either, so where a stroke's differ from the fill's they are restated
    /// by a graphics state parameter dictionary holding the stroke's values under the fill's keys,
    /// `/ca` and `/op`. The dictionary states the producer's own numbers and nothing else, so
    /// the outline composites exactly as the stroke did; the stream's resources gain it under a
    /// name no entry already has (ADR 1351).
    fn restate_stroke(&mut self) -> Vec<u8> {
        let mut state = Dictionary::new();
        if (self.graphics.stroking_alpha - self.graphics.fill_alpha).abs() > 0.0 {
            state.insert(
                Name::new(&b"ca"[..]),
                Object::Real(self.graphics.stroking_alpha),
            );
        }
        if self.graphics.stroke_overprint != self.graphics.fill_overprint {
            state.insert(
                Name::new(&b"op"[..]),
                Object::Boolean(self.graphics.stroke_overprint),
            );
        }
        if state.is_empty() {
            return Vec::new();
        }
        state.insert(
            Name::new(&b"Type"[..]),
            Object::Name(Name::new(&b"ExtGState"[..])),
        );
        self.named_state("RedactStroke", state)
    }

    /// The `gs` that sets a graphics state parameter dictionary this stream's resources gain,
    /// under the name it already has there or a new one of `stem`.
    fn named_state(&mut self, stem: &str, state: Dictionary) -> Vec<u8> {
        let earlier = self
            .added_states
            .iter()
            .find(|(_, earlier)| *earlier == state);
        let name = if let Some((name, _)) = earlier {
            name.clone()
        } else {
            let name = self.free_name("ExtGState", stem, |candidate| {
                self.added_states.iter().any(|(name, _)| name == candidate)
            });
            self.added_states.push((name.clone(), state));
            name
        };
        named_operator(&name, "gs")
    }

    /// The name this stream's resources give a transparency group an edit draws, which the page
    /// holds once however many edits build it.
    fn group_named(&mut self, built: Built) -> Vec<u8> {
        let index = self
            .groups
            .iter()
            .position(|earlier| *earlier == built)
            .unwrap_or_else(|| {
                self.groups.push(built);
                self.groups.len().saturating_sub(1)
            });
        let key = Key::Group(index);
        let named = self
            .added_overrides
            .iter()
            .find(|(_, _, known)| *known == key)
            .map(|(_, name, _)| name.clone());
        named.unwrap_or_else(|| {
            let fresh = self.free_name("XObject", "RedactGroup", |candidate| {
                let mut overrides = self.added_overrides.iter();
                overrides.any(|(_, name, _)| name == candidate)
            });
            self.added_overrides
                .push((Category::Group, fresh.clone(), key));
            fresh
        })
    }

    /// What is left of a fill and of the stroke over it, painted as the one object they were.
    ///
    /// §11.7.4.4, of the operators that fill and stroke in one:
    ///
    /// > For transparency compositing purposes, the combined fill and stroke shall be treated as a
    /// > single graphics object, as if they were enclosed in a transparency group.
    ///
    /// Written back as two painting operators they are two objects, and a stroke that is not opaque
    /// shows the fill under its inner half. The clause's own note names the way to state the
    /// effect with separate path objects, "an explicit transparency group", so `marks`, the two
    /// cuts and the states between them, becomes the content of one, whose kind `group` says:
    ///
    /// - The knockout group's elements are painted with the alpha constants and blend mode in
    ///   force, which Table 51 resets on entry and the group's content therefore restates, and the
    ///   group itself with an alpha of 1.0 and the Normal blend mode.
    /// - The overprinting one's elements are painted at the 1.0 the reset gives, and the group with
    ///   the alpha and blend mode in force, which the `Do` finds as they were.
    ///
    /// A soft mask is reset inside either and applied to the group (§11.6.4.3). The colours are the
    /// ones in force at the `Do`. A pattern is the exception: §8.7.3.1 places it against its
    /// parent content stream, which the group's would be, so a path painted in one is refused by
    /// name rather than have its pattern move (ADR 9667).
    fn as_one_object(
        &mut self,
        group: Group,
        marks: &[u8],
        marked: kurbo::Rect,
        inner: Vec<(Vec<u8>, Dictionary)>,
    ) -> Result<Vec<u8>, String> {
        if self.graphics.fill_pattern.is_some() || self.graphics.stroke_pattern.is_some() {
            return Err(
                "§11.7.4.4: a path filled and stroked in one operator meets the region, is not \
                 opaque and is painted in a pattern, and the transparency group the two cuts are \
                 one object in would move the pattern; the page is refused"
                    .to_owned(),
            );
        }
        let real = |value: f64| Object::Real(value);
        let mut content = Vec::new();
        let mut inside: Vec<(Name, Built)> = inner
            .into_iter()
            .map(|(name, state)| {
                (
                    Name::new(name.as_slice()),
                    Built::Source(Object::Dictionary(state)),
                )
            })
            .collect();
        let mut around = Vec::new();
        if group == Group::Knockout {
            let (fill, stroke) = (self.graphics.fill_alpha, self.graphics.stroking_alpha);
            let normal = Object::Name(Name::new(&b"Normal"[..]));
            let mode = self
                .graphics
                .blend
                .clone()
                .unwrap_or_else(|| normal.clone());
            let state = |fill: f64, stroke: f64, mode: Object| {
                let mut state = Dictionary::new();
                state.insert(
                    Name::new(&b"Type"[..]),
                    Object::Name(Name::new(&b"ExtGState"[..])),
                );
                state.insert(Name::new(&b"ca"[..]), real(fill));
                state.insert(Name::new(&b"CA"[..]), real(stroke));
                state.insert(Name::new(&b"BM"[..]), mode);
                state
            };
            inside.push((
                Name::new(&b"RedactFill"[..]),
                Built::Source(Object::Dictionary(state(fill, stroke, mode))),
            ));
            content = named_operator(b"RedactFill", "gs");
            around = self.named_state("RedactWhole", state(1.0, 1.0, normal));
        }
        content.extend_from_slice(marks);
        let mut resources = vec![(Name::new(&b"ExtGState"[..]), Built::Dict(inside))];
        // The stroke's colour is set again inside, in the colour space the stream's resources
        // name or, for a device space, the default one they give it (§8.6.5.6).
        if let Some(spaces) = self.resources.get("ColorSpace") {
            resources.push((Name::new(&b"ColorSpace"[..]), Built::Source(spaces.clone())));
        }
        let name = |value: &'static [u8]| Built::Source(Object::Name(Name::new(value)));
        let flag = |value: bool| Built::Source(Object::Boolean(value));
        let entries = vec![
            (Name::new(&b"Type"[..]), name(b"XObject")),
            (Name::new(&b"Subtype"[..]), name(b"Form")),
            (
                Name::new(&b"BBox"[..]),
                Built::Array(
                    [marked.x0, marked.y0, marked.x1, marked.y1]
                        .map(|value| Built::Source(real(value)))
                        .to_vec(),
                ),
            ),
            (
                Name::new(&b"Group"[..]),
                Built::Dict(vec![
                    (Name::new(&b"S"[..]), name(b"Transparency")),
                    (Name::new(&b"I"[..]), flag(false)),
                    (Name::new(&b"K"[..]), flag(group == Group::Knockout)),
                ]),
            ),
            (Name::new(&b"Resources"[..]), Built::Dict(resources)),
        ];
        let named = self.group_named(Built::New(Box::new(Built::Stream(entries, content))));
        let mut out = b"q\n".to_vec();
        out.extend_from_slice(&around);
        out.extend_from_slice(&named_operator(&named, "Do"));
        out.extend_from_slice(b"Q\n");
        Ok(out)
    }

    /// A zero-width stroke cut as the path it is drawn along, and restroked at the same width
    /// (ADR 1363).
    ///
    /// §8.4.3.2 states the width in the device's terms — "\[a] line width of 0 shall denote the
    /// thinnest line that can be rendered at device resolution: 1 device pixel wide" — so the
    /// marks are the path at whatever resolution draws it, and no outline in user space states
    /// them. The path is therefore cut as a line ([`paths::subtract_along`]): the stretches inside
    /// the region go, the rest are stroked again by the same `S` under the same graphics state,
    /// whose width is still 0. A dash pattern is applied first, as it is for a wide stroke, since
    /// it decides which stretches are marked at all; the dashes are written out as subpaths of
    /// their own and stroked solid, inside a §8.4.2-balanced `q`/`Q`, because a pattern restarted
    /// at each surviving piece would mark different stretches.
    fn cut_hairline(
        &self,
        path: &PathObject,
        closes: bool,
        regions: &[[f64; 4]],
        to_display: paths::Mapping,
    ) -> Result<(Vec<u8>, Option<kurbo::Rect>), String> {
        let subpaths = self.lines_of(path, closes);
        let cut = paths::subtract_along(&subpaths, regions, to_display).ok_or_else(|| {
            "§12.5.6.23: cutting a zero-width stroke against these regions exceeds this build's \
             bound on the surviving pieces; the page is refused rather than truncated"
                .to_owned()
        })?;
        if !cut.margin_holds() {
            return Err(
                "§7.3.3: a coordinate of the cut path is large enough that writing it back and \
                 reading it as a single-precision real could move the cut end inside the region; \
                 the page is refused rather than leave a sliver of the removed marks"
                    .to_owned(),
            );
        }
        if cut.polygons.is_empty() {
            return Ok((Vec::new(), None));
        }
        let along = bounds(&cut.polygons);
        Ok((self.stroked_again(&cut.polygons), along))
    }

    /// The lines a stroke follows, each dash one of its own.
    fn lines_of(&self, path: &PathObject, closes: bool) -> Vec<paths::SubPath> {
        let source = path.stroked_path(closes);
        if self.graphics.dashes.is_empty() {
            return split_open(&source);
        }
        let dashed: kurbo::BezPath = kurbo::dash(
            source.elements().iter().copied(),
            self.graphics.dash_phase,
            &self.graphics.dashes,
        )
        .collect();
        split_open(&dashed)
    }

    /// `lines` stroked under the state in force, and solid: where that has dashes, each of them is a line here.
    fn stroked_again(&self, lines: &[paths::SubPath]) -> Vec<u8> {
        let mut text = String::new();
        let dashed = !self.graphics.dashes.is_empty();
        if dashed {
            text.push_str("q\n[] 0 d\n");
        }
        paths::write_open(&mut text, lines);
        text.push_str("S\n");
        if dashed {
            text.push_str("Q\n");
        }
        text.into_bytes()
    }

    /// What is left of a stroke as strokes, where lines cut off at the regions' edges mark exactly `cut`, which
    /// is what is left of its outline: a rule or a frame a region goes across. `None` for the rest, whose cut runs
    /// along the line or slants through it.
    ///
    /// The outline filled marks the same area, and is not drawn the same: §10.7.5's stroke adjustment gives
    /// every line of one width the same dots, and a filled area has none of it, so that one rule of a table
    /// would stand grey and twice as wide beside the others (ADR 11742).
    fn cut_as_lines(
        &self,
        path: &PathObject,
        closes: bool,
        cut: &[paths::SubPath],
    ) -> Option<Vec<u8>> {
        let (regions, to_display) = (self.region_bounds(), mapping(path.ctm));
        let lines = paths::subtract_along(&self.lines_of(path, closes), &regions, to_display)
            .filter(paths::Cut::margin_holds)?
            .polygons;
        let solid = self.graphics.stroke_style().with_dashes(0.0, [0.0; 0]);
        let tolerance = ARC_TOLERANCE / to_display.norm();
        let options = kurbo::StrokeOpts::default();
        let marked: Vec<paths::SubPath> = (lines.iter())
            .flat_map(|line| {
                let line = line.elements().iter().copied();
                split_subpaths(&kurbo::stroke(line, &solid, &options, tolerance))
            })
            .collect();
        let clear = paths::subtract(&marked, &regions, to_display)?.polygons;
        let scale = to_display.norm() * to_display.norm();
        let area = |all: &[paths::SubPath]| all.iter().map(kurbo::Shape::area).sum::<f64>() * scale;
        let same = |one: f64, other: f64| (one - other).abs() < SAME_AREA;
        (same(area(&marked), area(&clear)) && same(area(&clear), area(cut)))
            .then(|| self.stroked_again(&lines))
    }

    /// The outline §8.5.3.2's stroke marks, as the subpaths a fill of it would paint.
    ///
    /// > The S operator shall paint a line along the current path.
    ///
    /// That line is the region a pen of the current width sweeps along the path, closed off by
    /// §8.4.3.3's caps and turned by §8.4.3.4's joins, with §8.4.3.6's dash pattern deciding
    /// which stretches are marked at all. `kurbo::stroke` computes it, dashes included, and what
    /// comes back is geometry the cut takes exactly as it takes a fill's.
    ///
    /// Offsetting a straight segment and closing it with a butt or projecting-square cap and a
    /// miter or bevel join is computed in closed form. A round cap, a round join and the offset of
    /// a curved segment are arcs no path can state, so they come back as cubics within
    /// [`ARC_TOLERANCE`] of the arc and are cut at their roots like any §8.5.2.2 curve: the
    /// outline outside the region is the producer's mark re-expressed to that bound, and the
    /// one inside it is gone. ADR 1324.
    fn stroke_outline(&self, path: &PathObject, closes: bool) -> Vec<paths::SubPath> {
        let source = path.stroked_path(closes);
        // `admits_a_cut` has refused a singular transform, so the norm is positive.
        let tolerance = ARC_TOLERANCE / mapping(path.ctm).norm();
        let outline = kurbo::stroke(
            source.elements().iter().copied(),
            &self.graphics.stroke_style(),
            &kurbo::StrokeOpts::default(),
            tolerance,
        );
        split_subpaths(&outline)
    }
}
