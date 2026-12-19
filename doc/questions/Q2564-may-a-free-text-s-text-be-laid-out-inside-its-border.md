# Q2564 — May a synthesised FreeText's text be laid out inside its border, though one first page draws differently?

Source: round 3064, finding 2367-E05 (ADR 8713, held). The brief's rule: a moved `raster_golden` digest is not taken.

## What the tree does now

`free_text` draws the border inside Table 177's inner rectangle (`/RD`) and lays the text out in that same
rectangle, so left-justified glyphs begin on the border's stroke. Table 177 gives the one rectangle to both —
"The inner rectangle is where the annotation's text should be displayed. Any border styles and/or border effects
specified by BS and BE entries, respectively, shall be applied to the border of the inner rectangle" — and §12.5.4
puts a border "completely inside the annotation rectangle". The widget path already gives text what the border
leaves (`frame`, `Border::thickness`); the FreeText path neither does nor says why not.

## The ask

Take the patch below: `free_text_box` is the inner rectangle less the border's thickness (for a cloud, the cusps'
rectangle less half the stroke), used by `free_text` and by `free_text_frame` so that the caret agrees. With it,
`raster_golden` moves exactly one first page: `poppler-395-0-fuzzed.pdf` p1, "raster and list (an interpreter change)" —
a page with two `/FreeText` annotations stating `/Border`, which is the case the finding names. 973 others hold.
*Recommendation: yes*, and regenerate that row with `PDFVIEWER_RASTER_GOLDEN=update` in the same commit.

## Meanwhile

The patch is held out; the tree draws as before. ADR 8713 is written with status **proposed**.

## The patch

```diff
--- a/crates/pdf-model/src/appearance.rs
+++ b/crates/pdf-model/src/appearance.rs
@@ -5411,7 +5411,40 @@
     // not a repair: an absent or malformed `/Rect` is refused as `Refusal::Missing("/Rect")` where
     // the appearance is built, and this query has no frame to answer with.
     let rect = rectangle(document, annotation).ok()?;
-    Some((differences(document, annotation, rect), Transform::IDENTITY))
+    let box_ = differences(document, annotation, rect);
+    Some((
+        free_text_box(document, annotation, box_),
+        Transform::IDENTITY,
+    ))
+}
+
+/// The part of Table 177's inner rectangle `box_` that §12.5.6.6's text is laid out in: the
+/// rectangle less what its border paints.
+///
+/// Table 177 names the one rectangle for both: "\[t]he inner rectangle is where the annotation's
+/// text should be displayed", and "\[a]ny border styles and/or border effects specified by BS and
+/// BE entries, respectively, shall be applied to the border of the inner rectangle". §12.5.4 puts
+/// a border "completely inside" the rectangle it borders, so the band the border paints is inside
+/// the rectangle the text is given, and text laid out to the rectangle's edge would begin on the
+/// border's stroke. The text is given what the border leaves, as a widget's is ([`frame`],
+/// [`Border::thickness`]); the table states no clearance beyond that, and none is added (ADR 8713).
+///
+/// A cloudy border's scallops bulge outward from cusps set `radius` inside the stroke's centre
+/// line, so what it leaves is the cusps' rectangle less half the stroke. A border too wide to leave
+/// anything is the one case where the rectangle is returned whole: §12.7.4.3's layout needs a box,
+/// and the text then sits over a border that covers the whole note, as it would over a fill.
+fn free_text_box(document: &Document, annotation: &Dictionary, box_: [f32; 4]) -> [f32; 4] {
+    let border = Border::geometry(document, annotation, BLACK);
+    if !border.strokes() || border.fills(box_) {
+        return box_;
+    }
+    match cloudy(document, annotation, border.width) {
+        Some(radius) => inset(
+            Border::inset_by(border.inset(box_), radius),
+            border.width * 0.5,
+        ),
+        None => inset(box_, border.thickness()),
+    }
 }
 
 /// The layout itself, in the box [`frame`] chose.
@@ -5735,14 +5768,21 @@
     let border = free_text_border(document, annotation, stream, box_);
     let drawn_already = callout.drawn || border.drawn;
     let decoration = border.report;
-    let laid_out =
-        match free_text_layout(document, annotation, box_, retyped, Asked::default(), fonts) {
-            Ok(laid_out) => laid_out,
-            // ADR 0075's rule, one subtype over: an entry that cannot be read is a reason to draw
-            // the part that can be rather than a reason to decline the whole annotation.
-            Err(refusal) if drawn_already => return Ok(Painted::partly(refusal)),
-            Err(refusal) => return Err(refusal),
-        };
+    let text_box = free_text_box(document, annotation, box_);
+    let laid_out = match free_text_layout(
+        document,
+        annotation,
+        text_box,
+        retyped,
+        Asked::default(),
+        fonts,
+    ) {
+        Ok(laid_out) => laid_out,
+        // ADR 0075's rule, one subtype over: an entry that cannot be read is a reason to draw
+        // the part that can be rather than a reason to decline the whole annotation.
+        Err(refusal) if drawn_already => return Ok(Painted::partly(refusal)),
+        Err(refusal) => return Err(refusal),
+    };
     let Some(laid_out) = laid_out else {
         // An empty note with a border is still a mark on the page: `drawn` is what decides
         // whether the stream this function has been writing into reaches the display list.
```
