//! The `sh` operator under a redaction region, ISO 32000-2 §8.7.4.2 and §12.5.6.23.
//!
//! Table 76's `sh` paints "the shape and colour shading described by a shading dictionary,
//! subject to the current clipping path", so where its marks fall is the clip and nothing in the
//! content stream names them one by one: there is no code to delete and no path to cut. What
//! bounds the marks is the clip, and the clip is what is cut — the painted area becomes the
//! current clip intersected with the region's complement, built by the same nine-cell construction
//! [`super::paths`] applies to a painted path, so the edge the marks stop at is the one whose
//! rounding [`super::paths::Cut::margin_holds`] proves cannot reach back into the region.
//!
//! **A clip hides marks, and the clause forbids that for image data**: "clipping or image masks
//! shall not be used to hide that data". So the clip is cut for the marks, and whatever the shading
//! holds of its own located in the region alone — a mesh's vertices, a radial shading's inner
//! circles, a function-based shading's samples — is destroyed where it is stated
//! ([`super::located`], ADR 1363). ADR 1351 is the clip's construction.

use pdf_render::Transform;
use pdf_render::geom::Point;
use pdf_syntax::object::{Name, Object};

use super::certain::one_rectangle;
use super::located::Category;
use super::painting::named_operator;
use super::selected::Selected;
use super::{Operand, Walk, admits_a_cut, cut_to_complement, holds, mapping, overlaps, paths};

impl Walk<'_> {
    /// `n`, which ends at `end` the path that paints nothing: a boundary it states loses its part under
    /// the regions ([`Self::cut_clip`]) and narrows the clip.
    pub(super) fn end_path(&mut self, end: usize) {
        let Some(mut path) = self.path.take() else {
            return;
        };
        path.finish();
        if let Some(boundary) = self.cut_clip(&path) {
            self.edits.push((path.start, end, boundary));
        }
        self.narrow_clip(&path);
    }

    /// The clipping boundary `path` sets, stated without its part under the regions; `None` where it
    /// stands as the producer wrote it.
    ///
    /// What is painted through an outline has its shape, so an outline that stays is a trace of the
    /// marks it shaped, and §12.5.6.23 has a removal leave none. Nothing painted under a region is
    /// left, so nothing that is left is seen through the part that goes. A rectangle says where
    /// something was and not what: it stands, and is counted where it shaped a mark
    /// ([`Walk::clip_filled`]).
    ///
    /// An outline stands whole, and is named, where the cut cannot be taken exactly and in a tiling
    /// pattern's cell, whose one stream is every tile's (ADR 11181).
    pub(super) fn cut_clip(&mut self, path: &super::PathObject) -> Option<Vec<u8>> {
        let rule = path.clips?;
        let bounds = path.bbox?;
        let region = *self
            .regions
            .iter()
            .find(|region| overlaps(**region, bounds))?;
        if one_rectangle(path).is_some() {
            return None;
        }
        let cut = (!self.in_cell && admits_a_cut(path).is_ok())
            .then(|| {
                cut_to_complement(
                    &path.filled_rings(),
                    &self.region_bounds(),
                    mapping(path.ctm),
                )
            })
            // not a repair: the outline then stays as it was, which `clip_kept` has the report say.
            .and_then(Result::ok);
        let (Some(cut), Some(inverse)) = (cut, path.ctm.invert()) else {
            self.left.clip_kept();
            return None;
        };
        let mut boundary = String::new();
        paths::write_polygons(&mut boundary, &cut);
        if cut.is_empty() {
            // A boundary that encloses nothing may still let one device pixel through (§10.7.4's
            // scan conversion), so it stands in the region, where no mark is left.
            let middle = Point::new(region[0].midpoint(region[2]), region[1].midpoint(region[3]));
            let at = inverse.apply(middle);
            let at = kurbo::Point::new(f64::from(at.x), f64::from(at.y));
            paths::write_polygons(
                &mut boundary,
                &[paths::SubPath::from_vec(vec![
                    kurbo::PathEl::MoveTo(at),
                    kurbo::PathEl::LineTo(at),
                    kurbo::PathEl::ClosePath,
                ])],
            );
        }
        boundary.push_str(rule);
        boundary.push_str(" n\n");
        Some(boundary.into_bytes())
    }

    /// Narrows the clip bound by a path that §8.5.4's `W` or `W*` made a clipping boundary.
    ///
    /// The path's box contains the path, so the intersection contains the clip it sets. A
    /// clipping path with no points names no area, and nothing is painted through it.
    pub(super) fn narrow_clip(&mut self, path: &super::PathObject) {
        if path.clips.is_none() {
            return;
        }
        let bounds = path.bbox.unwrap_or([0.0, 0.0, 0.0, 0.0]);
        self.graphics.clip = Some(match self.graphics.clip {
            Some(clip) => [
                clip[0].max(bounds[0]),
                clip[1].max(bounds[1]),
                clip[2].min(bounds[2]).max(clip[0].max(bounds[0])),
                clip[3].min(bounds[3]).max(clip[1].max(bounds[1])),
            ],
            None => bounds,
        });
        self.graphics.narrow_certain_clip(path);
    }

    /// `sh` (§8.7.4.2): left alone where its marks cannot reach the region, painted through the
    /// clip intersected with the region's complement where they can and the shading holds no
    /// data of its own there, and refused by name otherwise.
    pub(super) fn shade(
        &mut self,
        content: &[u8],
        operands: &[(Operand, usize)],
        keyword_start: usize,
    ) -> Result<(), String> {
        let Some((name, start)) = operands.iter().find_map(|(operand, start)| match operand {
            Operand::Name(bytes) => Some((bytes.clone(), *start)),
            _ => None,
        }) else {
            return Ok(());
        };
        let shown = String::from_utf8_lossy(&name).into_owned();
        let shadings = self.document.get_key(&self.resources, "Shading");
        let entry = shadings
            .as_dict()
            .and_then(|dict| dict.get_by_name(&Name::new(name.as_slice())))
            .cloned();
        let shading = entry.as_ref().map(|entry| self.document.resolve(entry));
        let Some(dict) = shading.as_ref().and_then(Object::as_dict) else {
            return Err(format!(
                "§8.7.4.2: the content paints /{shown}, which /Resources /Shading does not \
                 define; the page is refused"
            ));
        };
        let extent = self.shading_extent(dict);
        if let Some(extent) = extent
            && !self.regions.iter().any(|region| overlaps(*region, extent))
        {
            self.drawn_unasked(Category::Shading, &name);
            if let Some(entry) = entry.as_ref()
                && let Some(copy) = self.shading_copy(&name, entry)
            {
                let end = keyword_start.saturating_add(2);
                self.edits.push((start, end, named_operator(&copy, "sh")));
            }
            return Ok(());
        }
        // Without an extent the shading fills whatever the clip lets through (§8.7.4.2).
        let everywhere = [f32::MIN, f32::MIN, f32::MAX, f32::MAX];
        self.clip_filled(
            extent.unwrap_or(everywhere),
            [&b"sh "[..], name.as_slice()].concat(),
        );
        // The data the shading locates in the region alone are destroyed where they are stated
        // (ADR 1363); the clip below removes the marks.
        if let Some(entry) = entry.as_ref() {
            self.request_shading(&name, entry);
        }
        if self.ctm.determinant() == 0.0 {
            return Err(
                "§8.3.4: the transform in force where sh meets the region is singular; the page \
                 is refused"
                    .to_owned(),
            );
        }
        // The window reaches past the extent, so an extent one region holds whole is asked first:
        // cutting the window would leave a frame around marks that are all gone.
        let whole =
            extent.is_some_and(|extent| self.regions.iter().any(|region| holds(*region, extent)));
        let cut = if whole {
            Vec::new()
        } else {
            let window = self.painted_window(extent)?;
            cut_to_complement(&[window], &self.region_bounds(), mapping(self.ctm))?
        };
        let end = keyword_start.saturating_add(2);
        // Balanced inside the replacement (§8.4.2), so the clip every later mark is held to is
        // the producer's. An extent a region takes whole leaves nothing to paint, and the
        // operator goes with its marks.
        let mut bytes = Vec::new();
        if !cut.is_empty() {
            let mut replacement = String::from("q\n");
            paths::write_polygons(&mut replacement, &cut);
            replacement.push_str("W n\n");
            bytes.extend_from_slice(replacement.as_bytes());
            let copy = entry
                .as_ref()
                .and_then(|entry| self.shading_copy(&name, entry));
            match copy {
                Some(copy) => bytes.extend_from_slice(&named_operator(&copy, "sh")),
                None => bytes.extend_from_slice(content.get(start..end).unwrap_or_default()),
            }
            bytes.extend_from_slice(b"\nQ\n");
        }
        // Counted with the painted paths: the report's count is of marks removed geometrically,
        // and a shading's are cut at the same edge a path's are.
        self.paths_cut = self.paths_cut.saturating_add(1);
        self.edits.push((start, end, bytes));
        Ok(())
    }

    /// A box in the display list's space enclosing what `sh` can paint: the clip, narrowed by
    /// Table 77's `/BBox` — "a temporary clipping boundary when the shading is painted" — where
    /// the shading states one. `None` where neither bounds it.
    fn shading_extent(&self, dict: &pdf_syntax::object::Dictionary) -> Option<[f32; 4]> {
        let mut extent = self.graphics.clip;
        if let Some([x0, y0, x1, y1]) = super::stated::leading_box(self.document, dict, "BBox") {
            let corners = [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]
                .map(|(x, y)| self.ctm.apply(Point::new(x, y)));
            let flat: Vec<f32> = corners
                .iter()
                .flat_map(|point| [point.x, point.y])
                .collect();
            let bbox = super::bbox_of_points(&flat);
            extent = Some(extent.map_or(bbox, |extent| {
                [
                    extent[0].max(bbox[0]),
                    extent[1].max(bbox[1]),
                    extent[2].min(bbox[2]),
                    extent[3].min(bbox[3]),
                ]
            }));
        }
        extent
    }

    /// The area `sh` paints as a polygon in the content stream's user space: the extent, widened
    /// by one unit and by the regions so the cut has a whole window to take them out of, mapped
    /// back through the inverse of the transform in force. Where nothing clips the page, the
    /// page's media box stands for the clip, being the most any mark on it can be seen through.
    fn painted_window(&self, extent: Option<[f32; 4]>) -> Result<paths::SubPath, String> {
        let page = {
            let media = self.page.media_box;
            let base = pdf_model::content::base_transform(self.page);
            let corners = [
                (media[0], media[1]),
                (media[2], media[1]),
                (media[2], media[3]),
                (media[0], media[3]),
            ]
            .map(|(x, y)| base.apply(Point::new(x, y)));
            let flat: Vec<f32> = corners
                .iter()
                .flat_map(|point| [point.x, point.y])
                .collect();
            super::bbox_of_points(&flat)
        };
        let mut window = extent.unwrap_or(page);
        for region in self.regions.iter() {
            window = [
                window[0].min(region[0]),
                window[1].min(region[1]),
                window[2].max(region[2]),
                window[3].max(region[3]),
            ];
        }
        let window = [
            window[0] - 1.0,
            window[1] - 1.0,
            window[2] + 1.0,
            window[3] + 1.0,
        ];
        let inverse: Transform = self.ctm.invert().ok_or_else(|| {
            "§8.3.4: the transform in force where sh meets the region has no inverse; the page \
             is refused"
                .to_owned()
        })?;
        let corners = [
            (window[0], window[1]),
            (window[2], window[1]),
            (window[2], window[3]),
            (window[0], window[3]),
        ]
        .map(|(x, y)| inverse.apply(Point::new(x, y)));
        let mut polygon = paths::SubPath::new();
        for (index, corner) in corners.iter().enumerate() {
            let point = kurbo::Point::new(f64::from(corner.x), f64::from(corner.y));
            if index == 0 {
                polygon.move_to(point);
            } else {
                polygon.line_to(point);
            }
        }
        polygon.close_path();
        Ok(polygon)
    }

    /// A painted path whose colour is a §8.7.4 shading pattern meets the region: the pattern's
    /// shading has its located data destroyed at the pattern's placement, as `sh`'s are (ADR 1363).
    ///
    /// The cut removes the path's marks in the region, and the pattern goes on being named by the
    /// marks that survive, so what the pattern carries past the cut is its shading with the
    /// region's own data gone. A §8.7.3 tiling pattern's cell is entered at the tiles the region
    /// meets ([`super::tiling`], ADR 3946); `painted` is the path's box in the display list's space,
    /// and `certain` the rectangles in it that are painted for certain ([`super::certain`]).
    pub(super) fn pattern_admits_a_cut(
        &mut self,
        selected: &Selected,
        painted: [f32; 4],
        certain: &[[f32; 4]],
    ) -> Result<(), String> {
        let shown = String::from_utf8_lossy(&selected.name);
        let entry = selected.entry.as_ref();
        let pattern = entry.map(|entry| self.document.resolve(entry));
        let (Some(entry), Some(pattern)) = (entry, pattern.as_ref().and_then(Object::as_dict))
        else {
            return Err(format!(
                "§8.7.2: marks painted in the pattern /{shown} meet the region, and \
                 /Resources /Pattern does not define it; the page is refused"
            ));
        };
        match self.document.integer_key(pattern, "PatternType") {
            Some(2) => self.ask_of_pattern(selected, entry),
            Some(1) => self.enter_tiling_cell(selected, entry, (painted, certain))?,
            kind => {
                return Err(format!(
                    "§8.7: marks painted in the pattern /{shown} meet the region, and its \
                     /PatternType {} is none Table 74 or Table 75 states, so what it holds under \
                     the region cannot be found; the page is refused",
                    kind.map_or_else(|| "absent".to_owned(), |kind| kind.to_string())
                ));
            }
        }
        Ok(())
    }
}
