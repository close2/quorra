//! `repair`: a damaged file saved whole, and what was lost of it said (ADR 11220).
//!
//! What is expected of each file is read off how it was damaged. The clauses are ISO 32000-2
//! §7.5.4's table, §7.5.5's end of a file, §7.3.8's streams and §7.7.3's page tree.

#![expect(
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    reason = "test code: a fixture that cannot exercise the rule must fail loudly, and its \
              offsets are counted over a file built here"
)]

use pdf_model::Pages;
use pdf_syntax::serialize::{ObjectStreams, Streams};
use pdf_syntax::{Document, Object};
use pdf_transform::optimize::OptimizePlan;
use pdf_transform::repair::{
    Account, COMPARE_FOR, Mending, PageState, Picture, RepairPlan, Written,
};
use pdf_transform::{
    Budget, Exit, Listed, MemorySinks, Plan, Policy, Protect, Refusal, Report, Secret, Source,
    apply, apply_protected,
};

mod support;

use support::{file_of, file_structure_faults};

/// The painting of page `number`: a bar as wide as ten times its number, so that no two pages look
/// alike.
fn bar(number: usize) -> String {
    format!("0 0 {} 50 re f", number * 10)
}

/// A stream of this text.
fn stream(text: &str) -> String {
    format!("<< /Length {} >>\nstream\n{text}\nendstream", text.len())
}

/// A page under `parent`, painted by `contents`.
fn page(parent: u32, contents: u32) -> String {
    format!(
        "<< /Type /Page /Parent {parent} 0 R /MediaBox [0 0 200 100] /Resources << >> \
         /Contents {contents} 0 R >>"
    )
}

/// Three pages, whose order is the reverse of their object numbers'.
fn three_pages() -> Vec<u8> {
    file_of(&[
        "<< /Type /Catalog /Pages 2 0 R /PageMode /UseOutlines >>".to_owned(),
        "<< /Type /Pages /Kids [5 0 R 4 0 R 3 0 R] /Count 3 >>".to_owned(),
        page(2, 6),
        page(2, 7),
        page(2, 8),
        stream(&bar(3)),
        stream(&bar(2)),
        stream(&bar(1)),
    ])
}

/// Two nodes of two pages each, and a page in the file that its node does not list.
fn two_nodes() -> Vec<u8> {
    file_of(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 4 >>".to_owned(),
        "<< /Type /Pages /Parent 2 0 R /Kids [5 0 R 6 0 R] /Count 2 >>".to_owned(),
        "<< /Type /Pages /Parent 2 0 R /Kids [7 0 R 8 0 R] /Count 2 >>".to_owned(),
        page(3, 10),
        page(3, 11),
        page(4, 12),
        page(4, 13),
        page(4, 10),
        stream(&bar(1)),
        stream(&bar(2)),
        stream(&bar(3)),
        stream(&bar(4)),
    ])
}

/// Where `what` starts.
fn at(bytes: &[u8], what: &str) -> usize {
    bytes
        .windows(what.len())
        .position(|window| window == what.as_bytes())
        .expect("the text is in the file")
}

/// The file with `what` written over by zero bytes, which move nothing after it.
fn hole(mut bytes: Vec<u8>, what: &str) -> Vec<u8> {
    let start = at(&bytes, what);
    bytes[start..start + what.len()].fill(0);
    bytes
}

/// The plan of a repair that writes.
fn mend() -> RepairPlan {
    RepairPlan {
        source: 0,
        names: Some("out.pdf".parse().expect("a pattern")),
        whole_too: false,
        compare_for: COMPARE_FOR,
    }
}

/// The plan of a check.
fn check() -> RepairPlan {
    RepairPlan {
        names: None,
        ..mend()
    }
}

/// Runs `plan` over `source`: the account, the report and what was written.
fn run_on(
    plan: RepairPlan,
    source: &Source,
    protect: Option<&Protect>,
) -> Result<(Account, Report, Vec<Vec<u8>>), Refusal> {
    let sinks = MemorySinks::new();
    let report = apply_protected(
        &Plan::Repair(plan),
        &[source],
        &sinks,
        &Policy::default(),
        &Budget::default(),
        protect,
    )?;
    let Some(Listed::Repair(account)) = report.listed.first().cloned() else {
        unreachable!("a repair lists its account");
    };
    let written = sinks.into_outputs().into_iter().map(|(_, bytes)| bytes);
    Ok((*account, report, written.collect()))
}

/// The same for a file no password protects, which is mended.
fn mended(bytes: Vec<u8>) -> (Account, Vec<u8>) {
    let (account, _, mut written) =
        run_on(mend(), &Source::new(bytes), None).expect("the file is mended");
    assert_eq!(written.len(), 1, "one copy");
    (account, written.remove(0))
}

/// The painting of each page of a file, in the pages' order.
fn paintings(bytes: &[u8]) -> Vec<String> {
    let document = Document::open(bytes.to_vec()).expect("the copy opens");
    Pages::new(&document)
        .every()
        .into_iter()
        .flatten()
        .map(|page| {
            document
                .get_key(&page.dict, "Contents")
                .as_stream()
                .and_then(|stream| document.decoded_stream_data(stream))
                .map_or_else(String::new, |data| {
                    String::from_utf8_lossy(&data).trim_end().to_owned()
                })
        })
        .collect()
}

/// Whether some line of the account holds this.
fn says(account: &Account, what: &str) -> bool {
    account.lines().iter().any(|line| line.contains(what))
}

/// What was mended, by kind.
fn kinds(account: &Account) -> Vec<Mending> {
    account.mended.iter().map(|one| one.what).collect()
}

#[test]
fn a_file_with_no_damage_is_said_to_have_none_and_is_not_written() {
    let source = Source::new(three_pages());
    let (account, report, written) = run_on(mend(), &source, None).expect("it reads");
    assert!(!account.is_damaged());
    assert_eq!(account.written, Written::NotNeeded);
    assert_eq!(written.len(), 0);
    assert_eq!(report.exit(false, false), Exit::Success);

    let plan = RepairPlan {
        whole_too: true,
        ..mend()
    };
    let (account, _, written) = run_on(plan, &source, None).expect("it is written");
    assert_eq!(account.written, Written::As("out.pdf".to_owned()));
    assert_eq!(paintings(&written[0]), [bar(1), bar(2), bar(3)]);
}

/// §7.5.4's table and §7.5.5's trailer say where things are, and the objects are all there: every
/// page is complete, in the order of the tree, and the copy's structure is sound.
#[test]
fn a_table_written_over_is_made_again() {
    let bytes = three_pages();
    let table = at(&bytes, "xref\n0 9");
    let end = bytes.len();
    let mut damaged = bytes;
    damaged[table..end].fill(b'#');
    let (account, copy) = mended(damaged);
    assert_eq!(kinds(&account), [Mending::Contents]);
    assert_eq!(account.complete(), 3);
    assert!(!account.order_is_a_guess);
    assert_eq!(account.left.as_deref(), Some(&[][..]));
    assert!(
        account
            .pages
            .iter()
            .all(|page| page.picture == Picture::Same)
    );
    assert_eq!(paintings(&copy), [bar(1), bar(2), bar(3)]);
    assert_eq!(file_structure_faults(&copy), Vec::<String>::new());
}

/// The cut takes the painting of the last two pages: they stay as pages, are said to be empty, and
/// nothing is put on them.
#[test]
fn a_page_whose_painting_was_cut_away_is_said_to_be_empty() {
    let mut bytes = three_pages();
    bytes.truncate(at(&bytes, "\n7 0 obj") + 1);
    let (account, copy) = mended(bytes);
    // The order is 5, 4, 3, and only page 3's painting, object 6, stands before the cut.
    let states: Vec<PageState> = account.pages.iter().map(|page| page.state).collect();
    assert_eq!(
        states,
        [PageState::Empty, PageState::Empty, PageState::Complete]
    );
    assert_eq!(
        account.headline(),
        "This file is damaged. 1 of 3 pages are complete."
    );
    assert!(says(
        &account,
        "Page 1 is empty: what is painted on it is not in the file."
    ));
    assert!(says(&account, "The end of the file is missing"));
    assert_eq!(paintings(&copy), [String::new(), String::new(), bar(3)]);
    assert_eq!(account.left.as_deref(), Some(&[][..]));
}

/// §7.7.3.1's tree "defines the ordering of pages", so where it is gone the order is a guess: by
/// object number, which here is the wrong one. The repair writes it and says so, and every other
/// verb refuses the file (ADR 11065 point 5).
#[test]
fn a_lost_page_tree_is_written_as_the_guess_it_is() {
    let bytes = hole(
        three_pages(),
        "2 0 obj\n<< /Type /Pages /Kids [5 0 R 4 0 R 3 0 R] /Count 3 >>\nendobj",
    );
    let (account, copy) = mended(bytes.clone());
    assert!(account.order_is_a_guess);
    assert!(kinds(&account).contains(&Mending::PageList));
    assert!(says(&account, "The order of the pages is a guess"));
    assert_eq!(paintings(&copy), [bar(3), bar(2), bar(1)]);
    let read = Document::open(copy).expect("the copy opens");
    assert!(
        Pages::new(&read).found_by_scanning().is_none(),
        "the copy states its pages"
    );
    let catalog = read.catalog().expect("a catalog");
    assert_eq!(
        catalog.get("PageMode").and_then(Object::as_name).cloned(),
        Some(pdf_syntax::object::Name::new(&b"UseOutlines"[..])),
        "what else the catalog says is kept"
    );

    let optimize = Plan::Optimize(OptimizePlan {
        source: 0,
        names: "out.pdf".parse().expect("a pattern"),
        prune: true,
        object_streams: ObjectStreams::Disable,
        streams: Streams::Carry,
        linearize: false,
        images: None,
    });
    let sinks = MemorySinks::new();
    let answer = apply(
        &optimize,
        &[Source::new(bytes)],
        &sinks,
        &Policy::default(),
        &Budget::default(),
    );
    assert!(answer.is_err(), "optimize writes no guess");
    assert_eq!(sinks.into_outputs().len(), 0);
}

/// Table 31 has a page name its `/Parent`, so the pages below a node that is gone are found again
/// and stand where the node stood. A page whose node is there and does not list it was taken out by
/// somebody, and stays out.
#[test]
fn the_pages_below_a_lost_node_are_found_again() {
    let bytes = hole(
        two_nodes(),
        "3 0 obj\n<< /Type /Pages /Parent 2 0 R /Kids [5 0 R 6 0 R] /Count 2 >>\nendobj",
    );
    let (account, copy) = mended(bytes);
    let again: Vec<bool> = account.pages.iter().map(|page| page.found_again).collect();
    assert_eq!(again, [true, true, false, false]);
    assert!(says(&account, "Found again: pages 1, 2"));
    assert_eq!(paintings(&copy), [bar(1), bar(2), bar(3), bar(4)]);
}

/// A packed stream that breaks off keeps what comes out of it, which is a beginning of what its
/// producer wrote, and the copy's own packing goes to its end.
#[test]
fn a_packing_that_breaks_off_is_kept_as_far_as_it_goes() {
    // Different figures on each line, so that what is packed is long enough to lose its end.
    let painting = (0..400)
        .map(|line| format!("{} {} 3 3 re f", line * 37 % 191, line * 53 % 97))
        .collect::<Vec<_>>()
        .join("\n");
    let packed =
        pdf_syntax::serialize::flate_encode(painting.as_bytes(), 6).expect("the text is packed");
    let half = packed.len() / 2;
    let mut bytes = b"%PDF-1.7\n1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n2 0 obj\n\
        << /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n3 0 obj\n"
        .to_vec();
    bytes.extend_from_slice(page(2, 4).as_bytes());
    bytes.extend_from_slice(b"\nendobj\n4 0 obj\n<< /Filter /FlateDecode /Length ");
    bytes.extend_from_slice(format!("{} >>\nstream\n", packed.len()).as_bytes());
    bytes.extend_from_slice(&packed[..half]);
    let (account, copy) = mended(bytes);
    assert_eq!(account.pages[0].state, PageState::Incomplete);
    assert_eq!(account.pages[0].picture, Picture::Same);
    assert_eq!(account.left.as_deref(), Some(&[][..]));
    let kept = paintings(&copy).remove(0);
    assert!(!kept.is_empty() && kept.len() < painting.len());
    assert!(painting.starts_with(&kept), "nothing is made up");
}

/// A signature covers bytes the copy does not have (§12.8.1), so it is said that the copy is not
/// signed, by a check too, and the copy states none.
#[test]
fn a_signature_is_said_to_be_lost_before_anything_is_written() {
    let bytes = file_of(&[
        "<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [5 0 R] /SigFlags 3 >> >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        page(2, 4),
        stream(&bar(1)),
        "<< /FT /Sig /T (Approval) /V 6 0 R >>".to_owned(),
        "<< /Type /Sig /Filter /Adobe.PPKLite /ByteRange [0 1 2 3] /Contents <00> >>".to_owned(),
    ]);
    let mut damaged = bytes;
    let table = at(&damaged, "startxref");
    damaged.truncate(table);
    let source = Source::new(damaged);
    let (account, _, written) = run_on(check(), &source, None).expect("it is checked");
    assert_eq!(account.signatures, ["Approval"]);
    assert!(says(&account, "no longer signed"));
    assert_eq!(written.len(), 0);

    let (_, report, written) = run_on(mend(), &source, None).expect("it is mended");
    assert!(
        report
            .warnings
            .iter()
            .any(|warning| warning.detail.contains("no longer signed: Approval"))
    );
    let copy = Document::open(written[0].clone()).expect("the copy opens");
    let fields = copy.get_key(&copy.catalog().expect("a catalog"), "AcroForm");
    let fields = copy.get_key(fields.as_dict().expect("a form"), "Fields");
    let field = copy.resolve(&fields.as_array().expect("fields")[0]);
    assert!(field.as_dict().expect("a field").get("V").is_none());
}

/// A protected file asks for its password before anything can be said of it, and its copy has none
/// unless one is given.
#[test]
fn a_protected_file_is_mended_with_its_password() {
    let protect = || Protect {
        user_password: Secret::from("open".to_owned()),
        owner_password: Secret::from("owner".to_owned()),
        access: pdf_transform::Access::ALL,
        encrypt_metadata: true,
    };
    let plan = RepairPlan {
        whole_too: true,
        ..mend()
    };
    let (_, _, mut written) =
        run_on(plan, &Source::new(three_pages()), Some(&protect())).expect("it is written");
    let mut damaged = written.remove(0);
    let end = at(&damaged, "startxref");
    damaged.truncate(end);

    let refusal = run_on(mend(), &Source::new(damaged.clone()), None).expect_err("no password");
    assert_eq!(refusal.exit(), Exit::PasswordNeeded);

    let source = || Source::with_password(damaged.clone(), Secret::from("open".to_owned()));
    let (_, report, written) = run_on(mend(), &source(), None).expect("it is mended");
    assert_eq!(paintings(&written[0]), [bar(1), bar(2), bar(3)]);
    assert!(
        report
            .warnings
            .iter()
            .any(|warning| warning.detail.contains("encrypt"))
    );

    let (account, _, written) =
        run_on(mend(), &source(), Some(&protect())).expect("it is mended and protected");
    assert_eq!(account.left.as_deref(), Some(&[][..]));
    assert!(matches!(
        Document::open(written[0].clone()),
        Err(pdf_syntax::SyntaxError::PasswordRequired)
    ));
}

/// With no page there is nothing to copy: a repair refuses, and a check says what it found.
#[test]
fn a_file_with_no_page_left_is_not_written() {
    let mut bytes = three_pages();
    bytes.truncate(at(&bytes, "\n3 0 obj") + 1);
    let source = Source::new(bytes);
    let refusal = run_on(mend(), &source, None).expect_err("nothing to write");
    assert_eq!(refusal.exit(), Exit::Refused);
    let (account, _, _) = run_on(check(), &source, None).expect("it is checked");
    assert_eq!(account.pages.len(), 0);
    assert!(says(
        &account,
        "The file says it has 3 pages, and none could be found."
    ));
}

/// A tree that leads back into itself ends, and lists each page once.
#[test]
fn a_tree_that_leads_back_into_itself_ends() {
    let bytes = file_of(&[
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R 2 0 R 4 0 R] /Count 3 >>".to_owned(),
        page(2, 6),
        "<< /Type /Pages /Parent 4 0 R /Kids [5 0 R 2 0 R] /Count 2 >>".to_owned(),
        page(4, 7),
        stream(&bar(1)),
        stream(&bar(2)),
    ]);
    let (account, copy) = mended(bytes);
    assert!(kinds(&account).contains(&Mending::PageList));
    assert_eq!(paintings(&copy), [bar(1), bar(2)]);
    assert_eq!(account.left.as_deref(), Some(&[][..]));
}

/// The end of what somebody added is gone, and the file as it was before reads without a repair:
/// it is not called undamaged.
#[test]
fn a_cut_through_an_update_is_seen() {
    let mut bytes = three_pages();
    bytes.extend_from_slice(b"6 0 obj\n<< /Length 9 >>\nstream\n0 0 ");
    let (account, _, _) = run_on(check(), &Source::new(bytes), None).expect("it is checked");
    assert!(account.is_damaged());
    assert!(says(&account, "The end of the file is missing"));
}

/// Pages past the time are written and said to be uncompared.
#[test]
fn the_time_bears_on_the_comparison_alone() {
    let mut bytes = three_pages();
    bytes.truncate(at(&bytes, "startxref"));
    let plan = RepairPlan {
        compare_for: std::time::Duration::ZERO,
        ..mend()
    };
    let (account, _, written) = run_on(plan, &Source::new(bytes), None).expect("it is mended");
    assert!(
        account
            .pages
            .iter()
            .all(|page| page.picture == Picture::NotCompared)
    );
    assert!(says(&account, "Not compared"));
    assert_eq!(paintings(&written[0]), [bar(1), bar(2), bar(3)]);
}
