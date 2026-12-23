# Q2715 — May every style of Times New Roman and Courier New be drawn from the carried face?

Source: round 3214; review 3203, finding F12. No ADR: the reading below is the whole of it.
Status: **open** — answered when `A2715-may-every-style-of-times-new-roman-be-drawn-from-the-carried-face.md` exists beside this file.

## What the round found

A document that names `TimesNewRomanPSMT` and embeds nothing is drawn from the face this program carries.
`TimesNewRomanPS-BoldMT`, `-ItalicMT` and `-BoldItalicMT` are drawn from whatever serif the machine has, and so are the
same three of `CourierNewPS`. One family on one page then comes from two sources, and what the page shows depends on
the machine. The cause is a list of names that knows `ps` and `psmt` and not a style after `ps`.

ISO 32000-2 §9.6.2.2 names fourteen fonts, Times New Roman and Courier New not among them, and says of the fourteen:
"These fonts, or their font metrics and suitable substitution fonts, shall be available to the PDF processor." So the
standard does not say which face answers `TimesNewRomanPS-BoldMT`. This program already chose to read the regular of
these two families, and every style of Arial, as the standard font it copies. The patch makes the same choice for the
other three styles. It is a choice made alike, not a requirement.

The patch reads past `PS` before it reads the style. Its test fails before and passes after. Two `raster_golden` lines
move, `issue12706.pdf` page 1 and `issue6127.pdf` page 1; the other 972 hold. Two pages that gate does not draw also
change: `issue6127.pdf` page 2 and `TAMReview.pdf` page 23. The round looked at all four before and after: the same text
in the same places, its bold and italic now in the carried face. `issue12418_reduced.pdf` and `issue17808.pdf` name such
a face too and do not move.

## The ask

**Take**: apply the patch and the digests below. Or **hold**, and say why. The round recommends taking it.

## The lines (old → new digests)

```diff
-issue12706.pdf p1	drawn	612x792	fd4d668ce98ca02d	7759c8e8bdb6aa03	4f53cda18c2baa0c
+issue12706.pdf p1	drawn	612x792	dfd04f326def613f	8c23318fe40c3369	4f53cda18c2baa0c
-issue6127.pdf p1	drawn	595x842	28108383cabfc4f9	a6b1fd96d6e36350	9d9d2899687260d0
+issue6127.pdf p1	drawn	595x842	7854d45158aeac5a	0e57a365712886f3	9d9d2899687260d0
```

## The patch (against round 3214's tree)

```diff
--- a/crates/pdf-font/src/substitute.rs
+++ b/crates/pdf-font/src/substitute.rs
@@ -582,6 +582,10 @@ fn width_named(folded: &str) -> Option<u16> {
 /// The three clones are here on the same argument [`crate::standard_metrics::StandardFont`]
 /// already makes for the metrics: Arial was drawn metric-compatible with Helvetica, and a
 /// document naming it without embedding it means Helvetica in practice.
+///
+/// Times New Roman's and Courier New's `PostScript` names put `PS` between the family and the style,
+/// `TimesNewRomanPS-BoldMT` as `TimesNewRomanPSMT`, so that is read past before the style is: the
+/// four faces of one family come from one source.
 fn names_a_standard_font(folded: &str) -> bool {
     const FAMILIES: &[&str] = &[
         "times",
@@ -596,22 +600,21 @@ fn names_a_standard_font(folded: &str) -> bool {
     ];
     FAMILIES.iter().any(|family| {
         folded.strip_prefix(family).is_some_and(|rest| {
-            rest.is_empty()
-                || matches!(
-                    rest,
-                    "roman"
-                        | "bold"
-                        | "italic"
-                        | "oblique"
-                        | "bolditalic"
-                        | "boldoblique"
-                        | "psmt"
-                        | "ps"
-                        | "mt"
-                        | "boldmt"
-                        | "italicmt"
-                        | "bolditalicmt"
-                )
+            // not a repair: most of these names carry no `PS`, and the style is then the whole rest.
+            let style = rest.strip_prefix("ps").unwrap_or(rest);
+            matches!(
+                style,
+                "" | "roman"
+                    | "bold"
+                    | "italic"
+                    | "oblique"
+                    | "bolditalic"
+                    | "boldoblique"
+                    | "mt"
+                    | "boldmt"
+                    | "italicmt"
+                    | "bolditalicmt"
+            )
         })
     })
 }
@@ -2560,6 +2563,24 @@ mod tests {
         assert!(!request.bold && request.standard);
     }
 
+    /// The four `PostScript` names of Times New Roman and of Courier New are one answer each: a page
+    /// setting a family's bold beside its regular draws both from the faces this program carries.
+    #[test]
+    fn every_face_of_a_clone_family_is_a_standard_one() {
+        let document = Document::empty();
+        for family in ["TimesNewRomanPS", "CourierNewPS"] {
+            for style in ["MT", "-BoldMT", "-ItalicMT", "-BoldItalicMT"] {
+                let name = format!("{family}{style}");
+                let request = Request::derive(&document, &font(&[("BaseFont", &name)]), None);
+                assert!(request.standard, "{name}");
+                assert_eq!(request.bold, style.contains("Bold"), "{name}");
+                assert_eq!(request.italic, style.contains("Italic"), "{name}");
+            }
+        }
+        let other = font(&[("BaseFont", "TimesNewRomanPS-Condensed")]);
+        assert!(!Request::derive(&document, &other, None).standard);
+    }
+
     /// `/FontWeight` is read on its nine classes, and outranked by a weight word in the name it is
     /// "the weight (thickness) component of".
     ///
```

With it, §9.6.2.2's ledger row gains the test `every_face_of_a_clone_family_is_a_standard_one`.
