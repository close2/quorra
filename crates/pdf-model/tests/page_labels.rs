//! ISO 32000-2 §12.4.2's page labels, over the corpus and over the clause's own example.
//!
//! Two tests with two different jobs, which is trap 4 and trap 8 in one file. The corpus test
//! says the number tree is walked and the ranges are found in documents somebody else wrote;
//! the constructed test says the *labels* are the ones the clause's example states, which no
//! corpus document happens to exercise all of.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use pdf_model::page_label::PageLabels;
use pdf_syntax::Document;

/// The pdf.js corpus, or `None` when the submodule is not checked out.
fn corpus() -> Option<Vec<PathBuf>> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../doc/pdf.js/test/pdfs");
    let mut files: Vec<_> = std::fs::read_dir(dir)
        .ok()?
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .filter(|path| path.extension().is_some_and(|ext| ext == "pdf"))
        .collect();
    files.sort();
    Some(files)
}

/// Every document that states page labels produces one for its first page.
///
/// §12.4.2 says "[t]he tree shall include a value for page index 0". So a document with a
/// `/PageLabels` that answers nothing for page zero has either a tree this reader cannot walk
/// or a file that breaks that sentence, and the two are worth telling apart — which is why the
/// assertion is about the *count* of documents rather than about any one of them, and why the
/// failures are named.
#[test]
fn every_document_stating_labels_labels_its_first_page() {
    let Some(files) = corpus() else {
        panic!("doc/pdf.js is absent: run `git submodule update --init doc/pdf.js`");
    };

    let mut stating = 0usize;
    let mut silent_at_zero = Vec::new();
    let mut examples = Vec::new();
    for path in &files {
        let Ok(bytes) = std::fs::read(path) else {
            continue;
        };
        let Ok(document) = Document::open(bytes) else {
            continue;
        };
        let labels = PageLabels::read(&document);
        if labels.is_empty() {
            continue;
        }
        stating = stating.saturating_add(1);
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        match labels.label(0) {
            Some(label) => {
                if examples.len() < 8 {
                    let mut line = String::new();
                    let _ = write!(line, "{name}: ");
                    for index in 0..4 {
                        let _ = write!(line, "{:?} ", labels.label(index));
                    }
                    examples.push(line);
                }
                assert!(
                    label.len() < 1024,
                    "{name}: a page label of {} bytes is not a label",
                    label.len()
                );
            }
            None => silent_at_zero.push(name.into_owned()),
        }
    }

    println!("{stating} of {} documents state page labels", files.len());
    for line in &examples {
        println!("  {line}");
    }
    assert!(stating > 0, "the corpus has documents with /PageLabels");
    assert!(
        silent_at_zero.is_empty(),
        "these documents state labels and label no first page: {silent_at_zero:?}"
    );
}

/// §12.4.2's own worked example, built as a file.
///
/// > The following example shows a document with pages labelled i, ii, iii, iv, 1, 2, 3, A-8, A-
///
/// Three ranges: lowercase Roman from page 0, decimal from page 4, and decimal with the prefix
/// `A-` and `/St 8` from page 7. The corpus cannot check this — no document in it uses all
/// three forms — which is trap 8's argument, and the example is the one place the standard
/// states the answers rather than the rules.
#[test]
fn the_clauses_own_example_produces_the_labels_it_states() {
    // A page for every label asked for: object 3 and objects 5 onwards, so each index the
    // assertion reads names a page the document has.
    let mut objects = vec![
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R /PageLabels 4 0 R >>\nendobj\n".to_owned(),
        pages_object(9),
        "3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>\nendobj\n".to_owned(),
        "4 0 obj\n<< /Nums [0 << /S /r >> 4 << /S /D >> 7 << /S /D /P (A-) /St 8 >>] >>\nendobj\n"
            .to_owned(),
    ];
    objects.extend(more_pages(9));

    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for object in &objects {
        offsets.push(out.len());
        out.push_str(object);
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

    let document = Document::open(out.into_bytes()).expect("a valid file");
    assert!(!document.was_recovered(), "exact offsets");
    assert_eq!(
        pdf_model::Pages::new(&document).len(),
        objects.len() - 3,
        "every queried index is a page of the document"
    );
    let labels = PageLabels::read(&document);
    let shown: Vec<String> = (0..9)
        .map(|index| labels.label(index).unwrap_or_default())
        .collect();

    assert_eq!(
        shown,
        ["i", "ii", "iii", "iv", "1", "2", "3", "A-8", "A-9"],
        "the clause states these nine labels for this tree"
    );
}

/// A two-range tree whose second range is a prefix on the default `/St`.
///
/// Pages 0–3 are lowercase Roman (`/S /r`) and pages 4 onward are decimal with the prefix `A-`
/// and no `/St`, so the numeric portion begins at Table 161's default — "Default value: 1." —
/// and the first page of that range is `A-1`. This calibrates two things the clause's own
/// nine-label example does not put at a range boundary: that a range's numbering restarts at
/// `/St` at the page its key names ("[p]ages within a range shall be numbered sequentially in
/// ascending order"), and that a prefix with the default start produces `A-1` at the boundary
/// rather than carrying the previous range's count.
#[test]
fn a_prefix_on_the_default_start_labels_the_ranges_boundary_a_one() {
    // A page for every label asked for: object 3 and objects 5 onwards, so each index the
    // assertion reads names a page the document has.
    let mut objects = vec![
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R /PageLabels 4 0 R >>\nendobj\n".to_owned(),
        pages_object(7),
        "3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>\nendobj\n".to_owned(),
        "4 0 obj\n<< /Nums [0 << /S /r >> 4 << /S /D /P (A-) /St 1 >>] >>\nendobj\n".to_owned(),
    ];
    objects.extend(more_pages(7));

    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for object in &objects {
        offsets.push(out.len());
        out.push_str(object);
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

    let document = Document::open(out.into_bytes()).expect("a valid file");
    assert!(!document.was_recovered(), "exact offsets");
    assert_eq!(
        pdf_model::Pages::new(&document).len(),
        objects.len() - 3,
        "every queried index is a page of the document"
    );
    let labels = PageLabels::read(&document);
    let shown: Vec<String> = (0..7)
        .map(|index| labels.label(index).unwrap_or_default())
        .collect();

    assert_eq!(
        shown,
        ["i", "ii", "iii", "iv", "A-1", "A-2", "A-3"],
        "pages 0-3 are lowercase Roman and page 4 is the A- range's first, A-1"
    );
}

/// The `/Pages` object of a fixture with `count` pages: object 3, then objects 5 onwards.
fn pages_object(count: usize) -> String {
    let kids: Vec<String> = std::iter::once(3)
        .chain((5..).take(count.saturating_sub(1)))
        .map(|number| format!("{number} 0 R"))
        .collect();
    format!(
        "2 0 obj\n<< /Type /Pages /Count {count} /Kids [{}] >>\nendobj\n",
        kids.join(" ")
    )
}

/// The pages after the first of a fixture with `count` pages, objects 5 onwards.
fn more_pages(count: usize) -> Vec<String> {
    (5..)
        .take(count.saturating_sub(1))
        .map(|number| {
            format!(
                "{number} 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>\nendobj\n"
            )
        })
        .collect()
}

/// A file of `objects` in order, numbered from 1, with an exact cross-reference table.
fn file_of(objects: &[String]) -> pdf_syntax::SyntaxResult<Document> {
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for object in objects {
        offsets.push(out.len());
        out.push_str(object);
    }
    let xref_at = out.len();
    let size = objects.len().saturating_add(1);
    let _ = write!(out, "xref\n0 {size}\n0000000000 65535 f \n");
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
    );
    Document::open(out.into_bytes())
}

/// The opening page's label is one descent of the number tree, and it is the whole read's label.
///
/// §12.4.2 keys each range at "the page index of the first page in a labelling range", and
/// §7.9.7's `/Limits` and ascending keys say which leaf holds a page's range, so labelling one
/// page reads one range (review 2309's P09, ADR 9351). The fixture states a range a page, in two
/// leaves under `/Limits`, and every range but page zero's writes `/St 0`, which Table 161
/// forbids ("shall be greater than or equal to 1") and which the reader logs as
/// `model/page-label-entry-unusable` when it reads that range. So the descent for page zero logs
/// nothing, the whole read logs it, and the two agree on every page.
#[test]
fn one_page_is_labelled_by_one_descent_and_as_the_whole_read_labels_it() {
    const PAGES: usize = 40;
    let range = |page: usize| {
        if page == 0 {
            "0 << /S /D >>".to_owned()
        } else {
            format!("{page} << /S /D /P (p{page}-) /St 0 >>")
        }
    };
    let leaf = |pages: std::ops::Range<usize>| {
        let (least, greatest) = (pages.start, pages.end - 1);
        let nums = pages.map(range).collect::<Vec<_>>().join(" ");
        format!("<< /Limits [{least} {greatest}] /Nums [{nums}] >>")
    };
    let mut objects = vec![
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R /PageLabels 4 0 R >>\nendobj\n".to_owned(),
        pages_object(PAGES),
        "3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>\nendobj\n".to_owned(),
        format!(
            "4 0 obj\n<< /Kids [{} {}] >>\nendobj\n",
            leaf(0..20),
            leaf(20..PAGES)
        ),
    ];
    objects.extend(more_pages(PAGES));
    let document = file_of(&objects).expect("a valid file");
    assert!(!document.was_recovered(), "exact offsets");

    assert_eq!(
        PageLabels::label_of_one(&document, 0),
        Some("1".to_owned()),
        "page zero's range is decimal from Table 161's default start"
    );
    assert!(
        document.repairs().is_empty(),
        "labelling page zero read no other range: {:?}",
        document.repairs()
    );

    let whole = PageLabels::read(&document);
    assert!(
        !document.repairs().is_empty(),
        "the whole read reads the ranges whose /St is 0"
    );
    for index in 0..PAGES {
        assert_eq!(
            PageLabels::label_of_one(&document, index),
            whole.label(index),
            "page {index}"
        );
    }
}

/// A tree that does not state its order is labelled as the whole read labels it.
///
/// The descent trusts `/Limits` and ascending keys only where it has checked them; a leaf whose
/// keys are out of order is answered by the whole read, which sorts the ranges because their
/// order "is the only thing that decides which one a page falls in".
#[test]
fn a_tree_out_of_order_is_labelled_as_the_whole_read_labels_it() {
    let mut objects = vec![
        "1 0 obj\n<< /Type /Catalog /Pages 2 0 R /PageLabels 4 0 R >>\nendobj\n".to_owned(),
        pages_object(6),
        "3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>\nendobj\n".to_owned(),
        "4 0 obj\n<< /Nums [3 << /S /D /P (B-) >> 0 << /S /r >>] >>\nendobj\n".to_owned(),
    ];
    objects.extend(more_pages(6));
    let document = file_of(&objects).expect("a valid file");
    assert!(!document.was_recovered(), "exact offsets");
    let whole = PageLabels::read(&document);
    let shown: Vec<Option<String>> = (0..6)
        .map(|index| PageLabels::label_of_one(&document, index))
        .collect();
    assert_eq!(
        shown,
        (0..6).map(|index| whole.label(index)).collect::<Vec<_>>()
    );
    assert_eq!(shown.get(4).cloned().flatten().as_deref(), Some("B-2"));
}

/// §7.9.7 types a number tree's keys as integers, and a producer that writes every number as a real
/// writes them so too: `0.0` is page index 0, as the page's own numbers are read (ADR 9716).
#[test]
fn a_range_whose_page_index_is_a_real_labels_its_pages() {
    let labels_of = |tree: &str| -> Vec<Option<String>> {
        let mut objects = vec![
            "1 0 obj\n<< /Type /Catalog /Pages 2 0 R /PageLabels 4 0 R >>\nendobj\n".to_owned(),
            pages_object(4),
            "3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>\nendobj\n".to_owned(),
            format!("4 0 obj\n{tree}\nendobj\n"),
        ];
        objects.extend(more_pages(4));
        let document = file_of(&objects).expect("a valid file");
        let labels = PageLabels::read(&document);
        (0..4).map(|index| labels.label(index)).collect()
    };
    let stated = labels_of("<< /Nums [0 << /S /r >> 2 << /S /D >>] >>");
    assert_eq!(
        stated,
        ["i", "ii", "1", "2"].map(|label| Some(label.to_owned()))
    );
    assert_eq!(
        labels_of("<< /Nums [0.0 << /S /r >> 2.0 << /S /D >>] >>"),
        stated
    );
}
