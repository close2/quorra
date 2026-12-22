# Q2721 — May a wrapped line of a field be placed without the space it was broken after?

Source: round 3220; ADR 9728 decision 1; finding 3211-I10.
Status: **open** — answered when `A2721-may-a-wrapped-line-be-placed-without-its-last-space.md` exists beside this file.

## What the round found

A plain multiline value is broken after the space that ends a line, and the line is placed by Table 228's `/Q` with that
space counted. A right-justified line ends 2.78 points short of the edge at 10 points of Helvetica, and a centred one is
off by half of that. A left-justified line that reads from right to left begins a space in from the left edge, and its
neighbours do not. The rich text layout of this program counts no such space. §12.7.4.3 gives the layout to the
processor, so where a line's space goes is a choice, and the patch makes the two layouts choose alike.

The patch places a broken line by what it shows and lets its last spaces stand outside. Its test fails before and passes
after, and `pdf-model`'s other tests pass with it. One `raster_golden` line moves: `freetext_no_appearance.pdf` page 1, a
free text annotation in Arabic, left-justified. Its wrapped lines began one space in; with the patch every line begins at
the same edge. No other of the 974 lines moves.

## The ask

**Take**: apply the patch and the digest below, and ADR 9728's first decision becomes accepted. Or **hold**, and say why.
The round recommends taking it.

## The line (old → new digests)

```diff
-freetext_no_appearance.pdf p1	drawn	612x792	7fe84d9750573c54	7503f49000afde7a	4f53cda18c2baa0c
+freetext_no_appearance.pdf p1	drawn	612x792	8c599fd832c751a5	72160738a026cf4d	4f53cda18c2baa0c
```

## The patch (against round 3220's tree)

```diff
--- a/crates/pdf-model/src/variable_text.rs
+++ b/crates/pdf-model/src/variable_text.rs
@@ -3129,7 +3129,8 @@
         // the chord is a different length on every line (ADR 1247). The two readings are the same
         // arithmetic wherever the chord does not vary, which is every matrix but that one.
         let held = lines.iter().enumerate().all(|(index, line)| {
-            measure.width(line_codes(codes, line), size) <= stack.at(size, lines.len(), index).1
+            let (seen, _) = line_codes(codes, line).split_at(seen_of(codes, &lines, index));
+            measure.width(seen, size) <= stack.at(size, lines.len(), index).1
         });
         let tall = rows.map_or(lines.len(), |rows| rows.min(lines.len()));
         let height = leading.map_or_else(
@@ -3184,7 +3185,8 @@
         let codes = line_codes(written.codes, line);
         let order = Order::of(codes, line, written);
         let shown = order.shown(codes);
-        let advance = measure.width(codes, size);
+        let (seen, hanging) = codes.split_at(seen_of(written.codes, lines, index));
+        let advance = measure.width(seen, size);
         marks.advance = marks.advance.max(advance);
         let baseline = stack.baseline(size, lines.len(), index);
         // Where the box leaves this line room, and how much. A shear slides the start along the
@@ -3200,6 +3202,15 @@
             Quadding::Centred => start + (width - advance) * 0.5,
             Quadding::Right => start + width - advance,
         };
+        // The spaces the line was broken after are shown past the end it reads to, outside the
+        // width it was placed by: at its right, or at its left where the paragraph reads right to
+        // left (UAX #9 rule L1).
+        let last = codes.len().saturating_sub(1);
+        let x = if !seen.is_empty() && !hanging.is_empty() && order.visual.first() == Some(&last) {
+            x - measure.width(hanging, size)
+        } else {
+            x
+        };
         // The caret sits on the first line the offset reaches the end of, which decides the one
         // case the offset alone cannot: a soft wrap puts the same position at the end of one line
         // and the start of the next, and this is the end of the earlier one. A hard break is not
@@ -3626,6 +3637,32 @@
     lines
 }
 
+/// How many codes of line `index` are placed by `/Q` and measured against the room: all of them,
+/// but for the spaces at the end of a line [`wrap`] broke.
+///
+/// The break stands for those spaces, so a line quadded with them ends short of the edge its
+/// neighbours reach by what nobody can see, and `crate::rich_text`'s layout keeps none at a line's
+/// end either. They stay in the line's codes, which is what the caret and the selection count by.
+/// Spaces before a line break of the value's own, and at the value's end, are what was typed and
+/// are measured.
+fn seen_of(codes: &[Placed], lines: &[std::ops::Range<usize>], index: usize) -> usize {
+    let Some(line) = lines.get(index) else {
+        return 0;
+    };
+    let codes = line_codes(codes, line);
+    // A line break occupies an index of its own, so only a broken line meets the next one.
+    let broken = lines
+        .get(index.saturating_add(1))
+        .is_some_and(|next| next.start == line.end);
+    if !broken {
+        return codes.len();
+    }
+    codes
+        .iter()
+        .rposition(|code| !matches!(code, Placed::Space(_)))
+        .map_or(0, |last| last.saturating_add(1))
+}
+
 /// Breaks a run of codes at its line breaks and nowhere else.
 ///
 /// [`wrap`] without the width, and the difference is the whole of what a list is: §12.7.5.4's
--- a/crates/pdf-model/tests/variable_text.rs
+++ b/crates/pdf-model/tests/variable_text.rs
@@ -480,6 +480,51 @@
     lines
 }
 
+/// The left and right edge of what a line shows, the spaces it ends in left out.
+fn seen_edges(line: &[ShownCode]) -> (f32, f32) {
+    let first = line.first().expect("a line shows something");
+    let last = line
+        .iter()
+        .rfind(|(text, _)| text != " ")
+        .expect("a line shows a letter");
+    (first.1[0], last.1[2])
+}
+
+/// Table 228's `/Q` places what a line of a wrapped value shows, not the space it was broken after.
+///
+/// `1` is centred and `2` right-justified, of a text whose line ends are this processor's own
+/// layout (§12.7.4.3 gives it no rule). The space at a break is nothing a person sees, so the
+/// lines of one value reach one right edge, and share one middle, with or without it.
+#[test]
+fn a_wrapped_lines_last_space_is_not_quadded() {
+    let edges = |quadding: u8| -> Vec<(f32, f32)> {
+        let lines = shown_lines(pdf_with(
+            "",
+            &format!(
+                "<< /Type /Annot /Subtype /Widget /Rect [20 10 100 90] /F 4 /FT /Tx /Ff 4096 \
+                 /T (field) /V (alpha beta gamma) /Q {quadding} /DA (/Helv 10 Tf 0 g) >>"
+            ),
+        ));
+        lines.iter().map(|line| seen_edges(line)).collect()
+    };
+    let right = edges(2);
+    let [first, second] = right.as_slice() else {
+        panic!("the value wraps once: {right:?}");
+    };
+    assert!(
+        (first.1 - second.1).abs() < 0.01,
+        "both lines end at one edge: {right:?}"
+    );
+    let centred = edges(1);
+    let [first, second] = centred.as_slice() else {
+        panic!("the value wraps once: {centred:?}");
+    };
+    assert!(
+        ((first.0 + first.1) - (second.0 + second.1)).abs() < 0.02,
+        "both lines have one middle: {centred:?}"
+    );
+}
+
 /// A size this processor chooses fits the lines at the leading the `/DA` states.
 ///
 /// §12.7.4.3 leaves a size of zero to "an implementation dependent function"; the lines it is
```
