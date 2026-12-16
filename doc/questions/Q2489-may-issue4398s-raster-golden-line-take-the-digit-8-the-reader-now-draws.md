# Q2489 — May `issue4398.pdf p1`'s `raster_golden` line take the digit 8 the reader now draws?

Source: round 2988; ADR 8109.
Status: **open** — answered when `A2489-may-issue4398s-raster-golden-line-take-the-digit-8-the-reader-now-draws.md` exists beside this file.

## What the round found

`issue4398.pdf`'s embedded TrueType program has its last `loca` entry two bytes past `glyf`'s stated
length, inside the zeros padding the table (ADR 8078). `skrifa` reads no glyph whose range runs past
its table, so page 1 drew without the "8" of its page number, and nothing was reported. ADR 8109
reads that entry as `glyf`'s length where the last glyph's own fields end inside the table, and
records the repair as `font/sfnt-loca-past-glyf`. With it the page draws its "8", as poppler draws it.

**The round landed without it**: a red `raster_golden` on `main` would fail every lane's gate. The
whole change — the reading in `sfnt.rs`, the class in `repair.rs` and `pdf-archive`'s `repairs.rs`, its
test and the moved line — is the patch under *The patch* below (`git apply`s on the round's tree); ADR
8109 stays `proposed` until the answer.

`raster_golden` holds the page's old digests, and the round may not regenerate them. An update walk
on the round's source moved exactly one line of 974, raster and display list, the reports unchanged:

```diff
-issue4398.pdf p1	drawn	596x842	8b5c8c3e62806c7b	7d47808a410d4467	4f53cda18c2baa0c
+issue4398.pdf p1	drawn	596x842	a4fda26ae068545e	d3d3cd3104cf2924	4f53cda18c2baa0c
```

## The ask

**Does the patch land with the line's new digests, or does the repair stay out until it is argued
further?** Take / hold.

*Recommendation: take.* The move is the one glyph the program's own fields describe whole inside
`glyf`, and the converter's restatement of the same program (ADR 8078) already draws it. Against it:
the reading is a repair, so a file this tree drew blank-for-blank with its bytes now draws a glyph
the record and the entry disagree about.

## The patch

````diff
diff --git a/crates/pdf-archive/src/repairs.rs b/crates/pdf-archive/src/repairs.rs
index da91981d1..54d05603d 100644
--- a/crates/pdf-archive/src/repairs.rs
+++ b/crates/pdf-archive/src/repairs.rs
@@ -286,6 +286,7 @@ pub static MAPPING: &[Mapped] = &[
     rows("font/sfnt-loca-extent", &[EMBEDDED]),
     rows("font/sfnt-loca-format", &[EMBEDDED]),
     rows("font/sfnt-loca-floor", &[EMBEDDED]),
+    rows("font/sfnt-loca-past-glyf", &[EMBEDDED]),
     rows("font/sfnt-loca-order", &[EMBEDDED]),
     rows("font/sfnt-cmap-order", &[EMBEDDED]),
     rows("font/sfnt-table-past-the-program", &[EMBEDDED]),
diff --git a/crates/pdf-font/src/repair.rs b/crates/pdf-font/src/repair.rs
index cd8817e49..cdf35f322 100644
--- a/crates/pdf-font/src/repair.rs
+++ b/crates/pdf-font/src/repair.rs
@@ -63,6 +63,11 @@ classes! {
     SFNT_LOCA_ORDER = "font/sfnt-loca-order", "ISO 32000-2 §9.9",
         "an embedded TrueType program whose loca offsets do not ascend was read with glyf and loca \
          rebuilt in ascending order";
+    /// A `loca` whose last entry reaches past `glyf`'s length into the zeros that pad it (ADR 8109).
+    SFNT_LOCA_PAST_GLYF = "font/sfnt-loca-past-glyf", "ISO 32000-2 §9.9",
+        "an embedded TrueType program whose last loca entry reached past the glyf table's stated \
+         length into the zero padding after it was read with that entry as the table's length, \
+         the last glyph's own data ending inside the table";
     /// A format 4 `cmap` subtable whose segments are not in increasing `endCode` order.
     SFNT_CMAP_ORDER = "font/sfnt-cmap-order", "ISO 32000-2 §9.9",
         "an embedded TrueType program whose format 4 cmap subtable lists its segments out of \
diff --git a/crates/pdf-font/src/sfnt.rs b/crates/pdf-font/src/sfnt.rs
index 9d0dcde27..c32d7bbc7 100644
--- a/crates/pdf-font/src/sfnt.rs
+++ b/crates/pdf-font/src/sfnt.rs
@@ -479,14 +479,16 @@ pub(crate) fn repaired_loca_extent(data: &[u8]) -> Option<Vec<u8>> {
     Some(repaired)
 }
 
-/// Applies the four sfnt repairs to a font program, returning the bytes to load.
+/// Applies the sfnt repairs to a font program, returning the bytes to load.
 ///
 /// They are `repaired_loca_extent` — a `loca` record shorter than the table it names —
-/// `repaired_loca_format` — a byte-swapped `indexToLocFormat` — `repaired_loca_order`
-/// — a `loca` whose offsets do not ascend — and `repaired_cmap_order` — a format 4 `cmap`
-/// subtable whose segments are out of order. The first three compose in that order because each
-/// reads what the one before it corrects: the format repair measures the record's length, and the
-/// order repair refuses a record too short to hold its entries. The format is asked once before
+/// `repaired_loca_format` — a byte-swapped `indexToLocFormat` — `repaired_loca_past_glyf` — a
+/// last `loca` entry reaching into `glyf`'s padding — `repaired_loca_floor` — halved odd glyph
+/// starts — `repaired_loca_order` — a `loca` whose offsets do not ascend — and
+/// `repaired_cmap_order` — a format 4 `cmap` subtable whose segments are out of order. The `loca`
+/// repairs compose in that order because each reads what the one before it corrects: the format
+/// repair measures the record's length, the last entry is read in the format corrected, and the
+/// floor and order repairs read every glyph's range inside `glyf`. The format is asked once before
 /// the extent as well, because the extent repair reads the stated width: a `head` naming the
 /// wrong one of 0 and 1 over a whole `loca` is a format to correct, not a record to lengthen.
 /// The `cmap` repair reads no table the others write. Returns the input unchanged where none
@@ -495,9 +497,9 @@ pub(crate) fn repaired_loca_extent(data: &[u8]) -> Option<Vec<u8>> {
 /// # Why this is public when `LoadedFont::load` is the only caller in the tree
 ///
 /// **A font program is untrusted input and this is a parser over it**, which `CLAUDE.md`
-/// principle 3 says gets fuzzed from its first commit. All four repairs walk a table
-/// directory and a table taken from bytes a document supplied, and all four
-/// *rewrite* an sfnt — so the door they need is one a fuzz target can knock on, and
+/// principle 3 says gets fuzzed from its first commit. All the repairs walk a table
+/// directory and a table taken from bytes a document supplied, and every one
+/// *rewrites* an sfnt — so the door they need is one a fuzz target can knock on, and
 /// `fuzz/fuzz_targets/sfnt.rs` is what knocks. The alternative, fuzzing through
 /// `LoadedFont::load`, would need a whole `Document` around every input and would spend nearly
 /// all its budget in the parser it already has a target for.
@@ -535,6 +537,14 @@ pub(crate) fn repaired_font_program_noting(
         }
         None => extended,
     };
+    // Before the floor and the order repairs, which read every glyph's range inside `glyf`.
+    let formatted = match repaired_loca_past_glyf(&formatted) {
+        Some(ended) => {
+            made.push(&repair::SFNT_LOCA_PAST_GLYF);
+            Cow::Owned(ended)
+        }
+        None => formatted,
+    };
     let formatted = match repaired_loca_floor(&formatted) {
         Some(restored) => {
             made.push(&repair::SFNT_LOCA_FLOOR);
@@ -559,6 +569,117 @@ pub(crate) fn repaired_font_program_noting(
     (repaired, made)
 }
 
+/// Writes `loca`'s last entry as `glyf`'s length where it reaches past that length only into the
+/// zeros padding the table, returning the corrected bytes (ADR 8109).
+///
+/// # What the program states twice
+///
+/// ISO 32000-2 §9.9 Table 124 sends a `/FontFile2` to the TrueType Reference Manual and an
+/// OpenType program to ISO/IEC 14496-22, and the OpenType `loca` page gives "the length of each
+/// glyph description" as "the difference between two consecutive entries: loca\[n+1] - loca\[n]",
+/// with "an extra entry in the offsets array after the entry for the last valid glyph ID" to
+/// end the last one. Its font file chapter has every table begin on a four-byte boundary with
+/// "any remaining space between tables" "padded with zeros", and "\[t]he length of each table
+/// should be recorded in the table record with the actual length of data, not the padded
+/// length". So the extra entry and `glyf`'s record both state where the glyph data ends. In
+/// `issue4398.pdf` and `issue1249.pdf` they disagree by two: the entry reaches two bytes past
+/// the record into the two zero bytes that pad `glyf` to its boundary, the program's last.
+///
+/// `skrifa` reads no glyph whose range runs past its table, so the last glyph drew nothing —
+/// the digit 8 of `issue4398.pdf`'s page number — and nothing was reported.
+///
+/// # Why the record is the one believed
+///
+/// **A glyph description is self-describing** ([`glyph_length`]): the last glyph's own fields
+/// say where its data ends, and the entry is corrected only where they end inside `glyf`'s
+/// stated length, so the record is the reading the glyph confirms and the entry the one it
+/// contradicts. The bytes the entry reached for are zero, no other table's, inside the program
+/// and no further than the four-byte boundary after `glyf` — the padding the font file chapter
+/// lays there, which the record says is not the table's. Every other entry must ascend and lie
+/// inside `glyf`; a short `loca` is written only where it can state the length. Anything else
+/// is left as it is, and `skrifa`'s answer stands.
+///
+/// Returns `None` for a `loca` whose last entry is `glyf`'s length, which is every well-formed
+/// font and costs one comparison past the directory read.
+pub(crate) fn repaired_loca_past_glyf(data: &[u8]) -> Option<Vec<u8>> {
+    /// Offset of `numGlyphs` within `maxp`.
+    const MAXP_GLYPHS: usize = 4;
+
+    let tables = sfnt_tables(data)?;
+    let (head, head_length) = *tables.get(b"head".as_slice())?;
+    let (maxp, _) = *tables.get(b"maxp".as_slice())?;
+    let (loca_at, loca_length) = *tables.get(b"loca".as_slice())?;
+    let (glyf_at, glyf_length) = *tables.get(b"glyf".as_slice())?;
+    if head_length < INDEX_TO_LOC_IN_HEAD.checked_add(2)? {
+        return None;
+    }
+    let long = match be16(data, head.checked_add(INDEX_TO_LOC_IN_HEAD)?)? {
+        0 => false,
+        1 => true,
+        _ => return None,
+    };
+    let glyphs = usize::from(be16(data, maxp.checked_add(MAXP_GLYPHS)?)?);
+    let last = glyphs.checked_sub(1)?;
+    let width = if long { 4 } else { 2 };
+    let loca = data.get(loca_at..loca_at.checked_add(loca_length)?)?;
+    let (start, stated) = located(loca, long, last)?;
+    if stated <= glyf_length {
+        return None;
+    }
+    // Every other entry ascends inside `glyf`: the last glyph's start is the greatest of them.
+    let mut previous = 0usize;
+    for index in 0..glyphs {
+        let (at, _) = located(loca, long, index)?;
+        if at < previous || at > glyf_length {
+            return None;
+        }
+        previous = at;
+    }
+    let padding_at = glyf_at.checked_add(glyf_length)?;
+    let reached = glyf_at.checked_add(stated)?;
+    if stated > glyf_length.checked_next_multiple_of(4)?
+        || !data.get(padding_at..reached)?.iter().all(|&byte| byte == 0)
+        || (!long && glyf_length % 2 != 0)
+    {
+        return None;
+    }
+    let others_clear = tables.iter().all(|(tag, &(offset, length))| {
+        tag.as_slice() == b"glyf"
+            || offset >= reached
+            || offset
+                .checked_add(length)
+                .is_some_and(|end| end <= padding_at)
+    });
+    // The last glyph's own fields end inside the table's stated length, or it has none.
+    let glyf = data.get(glyf_at..padding_at)?;
+    let whole = start == glyf_length
+        || glyph_length(glyf, start)
+            .and_then(|length| start.checked_add(length))
+            .is_some_and(|end| end <= glyf_length);
+    if !others_clear || !whole {
+        return None;
+    }
+    let value = if long {
+        u32::try_from(glyf_length)
+            // not a repair: a length past the entry's width is not written, and the entry stands.
+            .ok()?
+            .to_be_bytes()
+            .to_vec()
+    } else {
+        u16::try_from(glyf_length / 2)
+            // not a repair: as above, for the short format's halved length.
+            .ok()?
+            .to_be_bytes()
+            .to_vec()
+    };
+    let entry = loca_at.checked_add(glyphs.checked_mul(width)?)?;
+    let mut repaired = data.to_vec();
+    repaired
+        .get_mut(entry..entry.checked_add(width)?)?
+        .copy_from_slice(&value);
+    Some(repaired)
+}
+
 /// Whether the table directory of `data` names a table that runs past the program's last byte.
 ///
 /// [`truncation`] refuses the one table without which nothing draws; any other one cut short is
--- a/crates/pdf-font/src/sfnt_followed_tests.rs
+++ b/crates/pdf-font/src/sfnt_followed_tests.rs
@@ -783,6 +783,40 @@
     ));
 }
 
+/// The reader's side of the same program: the OpenType `loca` page ends the last glyph's data at
+/// the extra entry and its font file chapter records a table's length "not the padded length", so
+/// the entry is read as `glyf`'s length where the last glyph's own fields end inside it, and the
+/// glyph draws as the program written to both texts draws it; past the padding, or where a short
+/// `loca` cannot state the length, the program is read as written (ADR 8109).
+#[test]
+fn the_reader_draws_a_last_glyph_whose_loca_entry_reaches_into_glyf_padding() {
+    use crate::as_read::{Apart, sfnt_draws_alike_or_newly};
+    use crate::repair::SFNT_LOCA_PAST_GLYF;
+    use crate::sfnt::repaired_font_program_noting;
+    use pdf_syntax::RepairClass;
+
+    let written = program(&with_last_glyph(3, 62), |_| {});
+    let font = program(&with_last_glyph(3, 64), |_| {});
+    assert!(matches!(
+        sfnt_draws_alike_or_newly(&written, &font),
+        Err(Apart::Glyph(2))
+    ));
+    let (read, made) = repaired_font_program_noting(&font);
+    assert_eq!(made, [&SFNT_LOCA_PAST_GLYF]);
+    assert!(sfnt_draws_alike_or_newly(&written, &read).is_ok());
+    assert_eq!(
+        repaired_font_program_noting(&read).1,
+        [] as [&RepairClass; 0]
+    );
+    for (instructions, stated) in [(3, 66), (4, 64)] {
+        let font = program(&with_last_glyph(instructions, stated), |_| {});
+        assert_eq!(
+            repaired_font_program_noting(&font).1,
+            [] as [&RepairClass; 0]
+        );
+    }
+}
+
 /// OpenType's directory holds "one for each top-level table in the font", and every byte of a tag
 /// lies in 0x20 to 0x7E. A `numTables` one past the records, so that the last "record" is the
 /// first table's first sixteen bytes — a tag beginning 0x00 and a range past the program's end —
diff --git a/crates/pdf-model/tests/raster_golden.tsv b/crates/pdf-model/tests/raster_golden.tsv
index f53247999..678f7f93b 100644
--- a/crates/pdf-model/tests/raster_golden.tsv
+++ b/crates/pdf-model/tests/raster_golden.tsv
@@ -681,7 +681,7 @@ issue4246.pdf p1	drawn	595x842	daa700bf9baf92b8	b24a70d9d0c90b32	4f53cda18c2baa0
 issue4260_reduced.pdf p1	drawn	842x596	5cc85d9fc2324c2c	cba813e09a774c9e	4f53cda18c2baa0c
 issue4304.pdf p1	drawn	200x50	df41ee4b8b5fb7eb	97b18807eb2a1434	4f53cda18c2baa0c
 issue4379.pdf p1	drawn	595x842	7a34f6e7f8ba0dce	25bd9b9c2faa6ea2	4f53cda18c2baa0c
-issue4398.pdf p1	drawn	596x842	8b5c8c3e62806c7b	7d47808a410d4467	4f53cda18c2baa0c
+issue4398.pdf p1	drawn	596x842	a4fda26ae068545e	d3d3cd3104cf2924	4f53cda18c2baa0c
 issue4402_reduced.pdf p1	drawn	215x29	8f70a2fe7a28e98b	33d39386eab003a4	4f53cda18c2baa0c
 issue4436r.pdf p1	drawn	200x50	2be4d2e00d517fd9	813a597b8d9bb002	4f53cda18c2baa0c
 issue4461.pdf p1	drawn	30x20	50ee3bf5d25a296b	a78a9bdd04ef86e2	4f53cda18c2baa0c
````
