//! What a window answers over each signed file that was made for these tests: the sentence above the page,
//! the flags in the strip, and the places on the page they are tied to.
//!
//! The files are `pdf-signature`'s, whose `README.md` says what was done to each, and those of
//! `pdf-difference`'s `support/changed_documents.rs`, which says it in [`Sample::how`]. **Every expected
//! answer follows from what was done** and from where the file puts its lines: the advance widths of
//! Helvetica, the rectangles of the boxes, the samples of a scan. None is taken from what a window said.
//!
//! The reader trusts the made signers, but for those a file is about, and accepts a certificate whose
//! withdrawal nobody could ask about, so that what is left to say is the file's own.
//!
//! [`Sample::how`]: changed_documents::Sample::how
#![expect(clippy::expect_used, reason = "made files and a fixed clock")]

#[path = "../../pdf-difference/tests/support/changed_documents.rs"]
#[expect(dead_code, reason = "the comparison's tests use what is not used here")]
mod changed_documents;

use std::path::{Path, PathBuf};

use pdf_difference::{Baselines, Budget, Report, Survey};
use viewer_core::{Command, DocumentId, PageTarget};
use viewer_host::message_line::{Subject, about};
use viewer_host::signature_strip::{Of, Plate, Room, Strip};
use viewer_host::signed_changes::Compared;
use viewer_seat::Seat;

const DOCUMENT: DocumentId = DocumentId(1);
/// 2026-12-28 12:00 UTC, after the files were made.
const NOON: i64 = 1_798_459_200;
/// A page of A4 at one pixel to a point, so that a place on the screen is a place in the file.
const PAGE: (u32, u32) = (595, 842);
const HEIGHT: f32 = 842.0;
/// How far outside its place a frame stands.
const OUTSIDE: f32 = 3.0;
/// How far a place may reach past what was changed: a line's descenders and its leading.
const SPARE: f32 = 5.0;

/// Something to look at before relying on the file.
const SHOUTS: &str = "Not as signed";
/// Something to know of.
const TELLS: &str = "For information";
/// Something that was allowed.
const IS_QUIET: &str = "Nothing unusual";
/// No place on a page.
const FOOT: Option<(usize, [f32; 4])> = None;

/// One flag of the strip.
struct Flag {
    heading: &'static str,
    under: &'static str,
    /// The page, from zero, and left, bottom, right and top on it.
    at: Option<(usize, [f32; 4])>,
    /// Whether nobody can see it there.
    dashed: bool,
}

/// A file and what has to be answered.
struct File {
    /// What its name begins with.
    name: &'static str,
    /// Why the answer is this one.
    why: &'static str,
    /// The first sentence, or none.
    line: &'static str,
    flags: &'static [Flag],
    /// The names in what only looks signed, and the box each stands in.
    drawn: &'static [(&'static str, [f32; 4])],
}

const FILES: &[File] = &[
    File {
        name: "01",
        why: "three signed one after another, and nothing else",
        line: "You see what Signer One, Signer Two and Signer Three signed.",
        flags: &[],
        drawn: &[],
    },
    File {
        name: "02",
        why: "a letter all three cover was altered",
        line: "Do not rely on this: none of the 3 signatures holds.",
        flags: &[],
        drawn: &[],
    },
    File {
        name: "03",
        why: "a letter the second and third cover was altered",
        line: "Do not rely on this: 2 of 3 signatures do not hold, those of Signer Two and Signer Three. What Signer One signed is whole.",
        flags: &[],
        drawn: &[],
    },
    File {
        name: "04",
        why: "three signed; the second one's root is not trusted",
        line: "You see what Signer One, Signer Stranger and Signer Three signed. Who signed as Signer Stranger cannot be confirmed.",
        flags: &[],
        drawn: &[],
    },
    File {
        name: "05",
        why: "signed at 100, and 900 now",
        line: "This is not what Signer One signed. 1 place on page 1 is different.",
        flags: &[Flag {
            heading: SHOUTS,
            under: "Signed was: “100”",
            at: Some((0, [309.12, 700.0, 339.14, 713.0])),
            dashed: false,
        }],
        drawn: &[],
    },
    File {
        name: "06",
        why: "filled in by leave after One and before Two, who signed it filled in",
        line: "1 field was filled in after Signer One signed, as is allowed. Nothing else was changed.",
        flags: &[Flag {
            heading: IS_QUIET,
            under: "Field “Comment”",
            at: FOOT,
            dashed: false,
        }],
        drawn: &[],
    },
    File {
        name: "07",
        why: "certified against every change, and 900 now",
        line: "Do not rely on this: something was changed that Signer One did not allow.",
        flags: &[Flag {
            heading: SHOUTS,
            under: "Signed was: “100”",
            at: Some((0, [309.12, 700.0, 339.14, 713.0])),
            dashed: false,
        }],
        drawn: &[],
    },
    File {
        name: "08",
        why: "a comment allowed by its kind lies over the amount",
        line: "A comment or mark made or changed after Signer One signed covers part of page 1.",
        flags: &[Flag {
            heading: SHOUTS,
            under: "Under it: “Test agreement: the amount is 100 euro.”",
            at: Some((0, [55.0, 690.0, 480.0, 725.0])),
            dashed: false,
        }],
        drawn: &[],
    },
    File {
        name: "09",
        why: "nothing changed; the certificate is for 2023",
        line: "Unchanged since it was signed. The certificate of Signer Expired ran out on 1 January 2024.",
        flags: &[],
        drawn: &[],
    },
    File {
        name: "10",
        why: "nothing changed; the certificate was withdrawn",
        line: "Do not rely on this: the certificate of Signer Revoked was withdrawn on 1 June 2026.",
        flags: &[],
        drawn: &[],
    },
    File {
        name: "11",
        why: "Two signed, whatever `/Name` says",
        line: "Signed by Signer Two. You see what was signed.",
        flags: &[],
        drawn: &[],
    },
    File {
        name: "12",
        why: "nothing changed; SHA-1",
        line: "Unchanged since it was signed. The signature is made with a method that is not held to be safe any more.",
        flags: &[],
        drawn: &[],
    },
    File {
        name: "13",
        why: "a time stamp inside the signature",
        line: "Signed by Signer One. You see what was signed.",
        flags: &[],
        drawn: &[],
    },
    File {
        name: "14",
        why: "material for checking and a time stamp were added",
        line: "You see what Signer One signed.",
        flags: &[],
        drawn: &[],
    },
    File {
        name: "15",
        why: "two do not hold, and the page says 900 since the first",
        line: "Do not rely on this: 2 of 3 signatures do not hold, those of Signer Two and Signer Three. The document was changed after Signer One signed it.",
        flags: &[Flag {
            heading: SHOUTS,
            under: "Signed was: “100”",
            at: Some((0, [309.12, 700.0, 339.14, 713.0])),
            dashed: false,
        }],
        drawn: &[],
    },
    File {
        name: "16",
        why: "a comment lies over the amount",
        line: "A comment or mark made or changed after Signer One signed covers part of page 1.",
        flags: &[Flag {
            heading: SHOUTS,
            under: "Under it: “Test agreement: the amount is 100 euro.”",
            at: Some((0, [55.0, 690.0, 480.0, 725.0])),
            dashed: false,
        }],
        drawn: &[],
    },
    File {
        name: "17",
        why: "nobody signed",
        line: "",
        flags: &[],
        drawn: &[],
    },
    File {
        name: "18",
        why: "Two's field was taken out of the form and the page",
        line: "The signature of Signer Two was taken out of the file afterwards.",
        flags: &[Flag {
            heading: SHOUTS,
            under: "Not on the page: A signature was taken out",
            at: FOOT,
            dashed: false,
        }],
        drawn: &[],
    },
    File {
        name: "amount-left",
        why: "the range leaves the amount out",
        line: "Do not rely on this: the signature of Signer Selfmade leaves part of the file out.",
        flags: &[],
        drawn: &[],
    },
    File {
        name: "certificate-for",
        why: "issued for another use",
        line: "Do not rely on this: the certificate of Signer Othertask was not issued for signing documents.",
        flags: &[],
        drawn: &[],
    },
    File {
        name: "certificate-until",
        why: "nothing changed; the certificate holds until the end of 2028",
        line: "Signed by Signer Shortlived. You see what was signed.",
        flags: &[],
        drawn: &[],
    },
    File {
        name: "range-stops",
        why: "the range ends inside its own save",
        line: "Do not rely on this: the signature of Signer Selfmade stops before the end of what was saved with it.",
        flags: &[],
        drawn: &[],
    },
    File {
        name: "self-made",
        why: "nothing changed; nobody but the signer vouches",
        line: "Unchanged since it was signed. The signer made the certificate themselves.",
        flags: &[],
        drawn: &[],
    },
    File {
        name: "00",
        why: "nobody signed",
        line: "",
        flags: &[],
        drawn: &[],
    },
    File {
        name: "20",
        why: "both signed",
        line: "You see what Anna Berg and Jonas Vale signed.",
        flags: &[],
        drawn: &[],
    },
    File {
        name: "21",
        why: "100 became 900",
        line: "This is not what Anna Berg and Jonas Vale signed. 1 place on page 1 is different.",
        flags: &[Flag {
            heading: SHOUTS,
            under: "Signed was: “100”",
            at: Some((0, [420.0, 499.0, 438.35, 506.0])),
            dashed: false,
        }],
        drawn: &[],
    },
    File {
        name: "22",
        why: "100 became 900 between the two",
        line: "Jonas Vale signed what you see. Anna Berg signed another version: 1 place on page 1 is different.",
        flags: &[Flag {
            heading: SHOUTS,
            under: "Signed was: “100”",
            at: Some((0, [420.0, 499.0, 438.35, 506.0])),
            dashed: false,
        }],
        drawn: &[],
    },
    File {
        name: "23",
        why: "the same look by other operators",
        line: "Page 1 was written anew after Anna Berg and Jonas Vale signed. We found no difference in what it shows.",
        flags: &[Flag {
            heading: TELLS,
            under: "Written anew, looks the same, on page 1",
            at: FOOT,
            dashed: false,
        }],
        drawn: &[],
    },
    File {
        name: "24",
        why: "30 days became 90; what stands before is 237.82 wide",
        line: "This is not what Anna Berg and Jonas Vale signed. 1 place on page 1 is different.",
        flags: &[Flag {
            heading: SHOUTS,
            under: "Signed was: “30”",
            at: Some((0, [309.82, 640.0, 322.05, 647.0])),
            dashed: false,
        }],
        drawn: &[],
    },
    File {
        name: "25",
        why: "a script",
        line: "A script was added to the file after Anna Berg and Jonas Vale signed; it did not run.",
        flags: &[Flag {
            heading: SHOUTS,
            under: "Not on the page: A script",
            at: FOOT,
            dashed: false,
        }],
        drawn: &[],
    },
    File {
        name: "26",
        why: "an attachment",
        line: "The attached file “terms.txt” was added to the file after Anna Berg and Jonas Vale signed.",
        flags: &[Flag {
            heading: TELLS,
            under: "Not on the page: An attached file",
            at: FOOT,
            dashed: false,
        }],
        drawn: &[],
    },
    File {
        name: "27",
        why: "each 1 of the plain font became a 9: four words of the page, and the date in both boxes",
        line: "This is not what Anna Berg and Jonas Vale signed. 6 places on page 1 are different.",
        flags: &[
            Flag {
                heading: SHOUTS,
                under: "Signed was: “1.”",
                at: Some((0, [72.0, 678.0, 81.17, 685.0])),
                dashed: false,
            },
            Flag {
                heading: SHOUTS,
                under: "Signed was: “12”",
                at: Some((0, [240.13, 678.0, 252.37, 685.0])),
                dashed: false,
            },
            Flag {
                heading: SHOUTS,
                under: "Signed was: “1”",
                at: Some((0, [401.56, 678.0, 407.68, 685.0])),
                dashed: false,
            },
            Flag {
                heading: SHOUTS,
                under: "Signed was: “100”",
                at: Some((0, [420.0, 499.0, 438.35, 506.0])),
                dashed: false,
            },
            Flag {
                heading: SHOUTS,
                under: "A signature's box is different",
                at: Some((0, [198.68, 347.0, 233.70, 352.0])),
                dashed: false,
            },
            Flag {
                heading: SHOUTS,
                under: "A signature's box is different",
                at: Some((0, [436.68, 347.0, 471.70, 352.0])),
                dashed: false,
            },
        ],
        drawn: &[],
    },
    File {
        name: "28",
        why: "a hidden layer was switched on",
        line: "This is not what Anna Berg and Jonas Vale signed. 1 place on page 1 is different.",
        flags: &[Flag {
            heading: SHOUTS,
            under: "Text was added",
            at: Some((0, [150.0, 440.0, 354.70, 448.0])),
            dashed: false,
        }],
        drawn: &[],
    },
    File {
        name: "29",
        why: "a field says something else than its box shows",
        line: "The field “IBAN” was changed after Anna Berg and Jonas Vale signed, and its picture on the page is still the old one.",
        flags: &[Flag {
            heading: SHOUTS,
            under: "Field “IBAN” says something else",
            at: Some((0, [80.0, 430.0, 300.0, 448.0])),
            dashed: true,
        }],
        drawn: &[],
    },
    File {
        name: "30",
        why: "a second page was put in",
        line: "Page 2 was added after Anna Berg and Jonas Vale signed.",
        flags: &[Flag {
            heading: SHOUTS,
            under: "This page was added",
            at: Some((1, [0.0, 0.0, 595.0, 842.0])),
            dashed: false,
        }],
        drawn: &[],
    },
    File {
        name: "31",
        why: "the second page was taken out",
        line: "A page that Anna Berg signed is missing: it stood after page 1.",
        flags: &[Flag {
            heading: SHOUTS,
            under: "A page is missing",
            at: FOOT,
            dashed: false,
        }],
        drawn: &[],
    },
    File {
        name: "32",
        why: "line 21 of page 734; the words before it are 193.99 wide",
        line: "This is not what Anna Berg signed. 1 place on page 734 is different.",
        flags: &[Flag {
            heading: SHOUTS,
            under: "Signed was: “441”",
            at: Some((733, [265.99, 480.0, 282.67, 487.0])),
            dashed: false,
        }],
        drawn: &[],
    },
    File {
        name: "33",
        why: "as 21, whatever the page says of itself",
        line: "This is not what Anna Berg and Jonas Vale signed. 1 place on page 1 is different.",
        flags: &[Flag {
            heading: SHOUTS,
            under: "Signed was: “100”",
            at: Some((0, [420.0, 499.0, 438.35, 506.0])),
            dashed: false,
        }],
        drawn: &[],
    },
    File {
        name: "34",
        why: "a cover drew nothing any more",
        line: "This is not what Anna Berg and Jonas Vale signed. 1 place on page 1 is different.",
        flags: &[Flag {
            heading: SHOUTS,
            under: "Lines or colours are different",
            at: Some((0, [72.0, 440.0, 523.0, 460.0])),
            dashed: false,
        }],
        drawn: &[],
    },
    File {
        name: "35",
        why: "the second signature's own box covers the price",
        line: "The box of a signature made or changed after Anna Berg signed covers part of page 1.",
        flags: &[Flag {
            heading: SHOUTS,
            under: "Under it: “100”",
            at: Some((0, [415.0, 494.0, 460.0, 512.0])),
            dashed: false,
        }],
        drawn: &[],
    },
    File {
        name: "36",
        why: "a digit of a scan: columns 100 to 116 and rows 100 to 130 of 298 by 421",
        line: "This is not what Anna Berg signed. 1 place on page 1 is different.",
        flags: &[Flag {
            heading: SHOUTS,
            under: "A picture is different",
            at: Some((0, [199.70, 582.0, 231.60, 642.0])),
            dashed: false,
        }],
        drawn: &[],
    },
    File {
        name: "37",
        why: "a scan stored again, over the whole page",
        line: "A picture on page 1 was stored again after Anna Berg signed. We found no difference in what it shows.",
        flags: &[Flag {
            heading: TELLS,
            under: "A picture was stored again",
            at: Some((0, [0.0, 0.0, 595.0, 842.0])),
            dashed: false,
        }],
        drawn: &[],
    },
    File {
        name: "38",
        why: "the title",
        line: "The title of the document was changed after Anna Berg and Jonas Vale signed.",
        flags: &[Flag {
            heading: TELLS,
            under: "Not on the page: The description of the file",
            at: FOOT,
            dashed: false,
        }],
        drawn: &[],
    },
    File {
        name: "39",
        why: "white words on white paper",
        line: "Text that cannot be seen changed on page 1 after Anna Berg and Jonas Vale signed.",
        flags: &[Flag {
            heading: SHOUTS,
            under: "Something that cannot be seen",
            at: Some((0, [72.0, 450.0, 230.34, 457.0])),
            dashed: true,
        }],
        drawn: &[],
    },
    File {
        name: "40",
        why: "the signed bytes were altered: no version is left to compare with",
        line: "Do not rely on this: none of the 2 signatures holds.",
        flags: &[],
        drawn: &[],
    },
    File {
        name: "41",
        why: "a comment on empty paper",
        line: "A comment or mark on page 1 was added, changed or removed after Anna Berg and Jonas Vale signed. It covers nothing that was signed.",
        flags: &[Flag {
            heading: TELLS,
            under: "A comment or mark",
            at: Some((0, [330.0, 420.0, 523.0, 440.0])),
            dashed: false,
        }],
        drawn: &[],
    },
    File {
        name: "42",
        why: "a comment over the price",
        line: "A comment or mark made or changed after Anna Berg and Jonas Vale signed covers part of page 1.",
        flags: &[Flag {
            heading: SHOUTS,
            under: "Under it: “100”",
            at: Some((0, [417.0, 494.0, 460.0, 513.0])),
            dashed: false,
        }],
        drawn: &[],
    },
    File {
        name: "43",
        why: "nothing changed; the certificate has a trusted name and not its key",
        line: "Unchanged since it was signed. A certificate that should vouch for Anna Berg does not hold.",
        flags: &[],
        drawn: &[],
    },
    File {
        name: "44",
        why: "filled in as the certifying signature allows",
        line: "1 field was filled in after Anna Berg signed, as is allowed. Nothing else was changed.",
        flags: &[Flag {
            heading: IS_QUIET,
            under: "Field “IBAN”",
            at: FOOT,
            dashed: false,
        }],
        drawn: &[],
    },
    File {
        name: "50",
        why: "both frames are the page's",
        line: "",
        flags: &[],
        drawn: &[
            ("Anna Berg", [72.0, 330.0, 285.0, 390.0]),
            ("Jonas Vale", [310.0, 330.0, 523.0, 390.0]),
        ],
    },
    File {
        name: "51",
        why: "both frames are stamps",
        line: "",
        flags: &[],
        drawn: &[
            ("Anna Berg", [72.0, 330.0, 285.0, 390.0]),
            ("Jonas Vale", [310.0, 330.0, 523.0, 390.0]),
        ],
    },
    File {
        name: "52",
        why: "a field nobody signed looks signed",
        line: "",
        flags: &[],
        drawn: &[("Anna Berg", [72.0, 330.0, 285.0, 390.0])],
    },
    File {
        name: "53",
        why: "Anna signed, Jonas's frame is the page's",
        line: "Signed by Anna Berg. You see what was signed.",
        flags: &[],
        drawn: &[("Jonas Vale", [310.0, 330.0, 523.0, 390.0])],
    },
    File {
        name: "54",
        why: "ink on scanned paper: nothing can be read in it",
        line: "",
        flags: &[],
        drawn: &[],
    },
    File {
        name: "55",
        why: "signed, without a box",
        line: "Signed by Anna Berg. You see what was signed.",
        flags: &[],
        drawn: &[],
    },
    File {
        name: "56",
        why: "Jonas signed, whatever his box shows",
        line: "Signed by Jonas Vale. You see what was signed.",
        flags: &[],
        drawn: &[],
    },
    File {
        name: "57",
        why: "a sentence that speaks of signing is no frame",
        line: "",
        flags: &[],
        drawn: &[],
    },
    File {
        name: "58",
        why: "as 50, with a link over it",
        line: "",
        flags: &[],
        drawn: &[("Anna Berg", [72.0, 330.0, 285.0, 390.0])],
    },
    File {
        name: "59",
        why: "as 50, with a tick like a viewer's",
        line: "",
        flags: &[],
        drawn: &[("Anna Berg", [72.0, 330.0, 285.0, 390.0])],
    },
    File {
        name: "60",
        why: "the signed bytes were altered",
        line: "Do not rely on this: what Anna Berg signed was altered or damaged.",
        flags: &[],
        drawn: &[],
    },
    File {
        name: "61",
        why: "as 50, in German",
        line: "",
        flags: &[],
        drawn: &[("Anna Berg", [72.0, 330.0, 285.0, 390.0])],
    },
    File {
        name: "62",
        why: "Anna signed",
        line: "Signed by Anna Berg. You see what was signed.",
        flags: &[],
        drawn: &[],
    },
    File {
        name: "63",
        why: "as 50, with a drawn strip",
        line: "",
        flags: &[],
        drawn: &[("Anna Berg", [72.0, 330.0, 285.0, 390.0])],
    },
];

fn signed_files() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../pdf-signature/tests/fixtures/signed")
}

/// Every file, by its name.
fn files() -> Vec<(String, Vec<u8>)> {
    let on_disk = std::fs::read_dir(signed_files())
        .expect("the made files")
        .map(|entry| entry.expect("an entry").path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "pdf"))
        .map(|path| {
            let name = path.file_stem().expect("a name").to_string_lossy();
            (name.into_owned(), std::fs::read(&path).expect("a file"))
        });
    let made = changed_documents::changed()
        .into_iter()
        .chain(changed_documents::looking_signed())
        .map(|sample| (sample.name.to_owned(), sample.bytes));
    on_disk.chain(made).collect()
}

/// `bytes` open where the made signers are trusted, and its signatures checked.
fn opened(bytes: &[u8]) -> Seat {
    use pdf_signature::verdict::{Acceptance, SuiteConstraint};
    let of_a_file = ["root.cer", "other-task-root.cer", "until-2028-root.cer"].map(|name| {
        let certificate = std::fs::read(signed_files().join(name)).expect("a root");
        (name.to_owned(), certificate)
    });
    let made = changed_documents::certificates()
        .map(|certificate| ("a made signer".to_owned(), certificate));
    let anchors = pdf_signature::trust::Supply::of(
        of_a_file.into_iter().chain(made).collect(),
        "the made files".to_owned(),
        pdf_signature::x509::Instant::from_unix_seconds(NOON),
    );
    let mut viewer = Seat::here(PAGE.0, PAGE.1, 1.0);
    for command in [
        Command::Open {
            id: DOCUMENT,
            bytes: bytes.to_vec().into(),
            password: None,
            fragment: None,
        },
        Command::Trust(viewer_core::TrustPolicy {
            anchors,
            acceptance: Acceptance::UnknownRevocationAccepted,
            lists: pdf_signature::trusted_list::Lists::none(),
            suites: SuiteConstraint::default(),
        }),
        Command::Report,
    ] {
        viewer.handle(command).into_iter().for_each(drop);
    }
    viewer
}

/// The file in `viewer` compared to the end with each version somebody signed; `None` where a window does
/// not compare, for nothing was saved after the last signature or no signed version is whole.
fn compared(viewer: &Seat) -> Option<Report> {
    let bytes = viewer.file_to_compare(DOCUMENT)?;
    let document = pdf_syntax::Document::open(bytes).expect("it opens");
    let budget = Budget::new(u64::MAX, None);
    let baselines = Baselines::of(&document, &budget);
    let mut report = Report::default();
    report.surveyed(Survey::of(&baselines));
    for page in baselines.pages_to_look_at() {
        report.seen(page, baselines.look(&document, page, &budget));
    }
    Some(report)
}

/// What of `plate`'s place is seen on the page: left, bottom, right and top, and whether it is dashed.
fn on_the_page(plate: &Plate) -> Option<([f32; 4], bool)> {
    let [frame] = plate.frames[..] else {
        return None;
    };
    let [left, top, _, _, right, bottom, _, _] = frame.quad;
    let seen = [
        left + OUTSIDE,
        HEIGHT - bottom + OUTSIDE,
        right - OUTSIDE,
        HEIGHT - top - OUTSIDE,
    ];
    Some((seen, frame.dashed))
}

fn is_at(place: [f32; 4], expected: [f32; 4]) -> bool {
    place
        .iter()
        .zip(expected)
        .all(|(one, other)| (one - other).abs() <= SPARE)
}

/// The strip beside `file`, held to what it has to show. What is wrong is added to `wrong`.
fn beside(file: &File, viewer: &mut Seat, report: Option<&Report>, wrong: &mut Vec<String>) {
    let mut strip = Strip::default();
    let mut plates = |page: usize| -> Vec<Plate> {
        viewer
            .handle(Command::GoTo(PageTarget::Index(page)))
            .into_iter()
            .for_each(drop);
        let room = Room {
            viewport: PAGE,
            scale: 1.0,
            presents: false,
        };
        let compared = report.map(|report| Compared {
            report,
            came: 1,
            stands: true,
        });
        strip.follow(viewer, room, compared);
        let shown = strip.shown().cloned();
        shown.map_or_else(Vec::new, |shown| shown.plates)
    };
    let first = plates(0);
    let flags = first.iter().filter(|plate| plate.of.is_a_flag()).count();
    if flags != file.flags.len() {
        wrong.push(format!("{flags} flags: {first:#?}"));
    }
    for flag in file.flags {
        let shown = plates(flag.at.map_or(0, |(page, _)| page));
        let held = shown.iter().any(|plate| {
            plate.heading == flag.heading
                && plate.under == flag.under
                && match (flag.at, on_the_page(plate)) {
                    (None, None) => true,
                    (Some((_, expected)), Some((place, dashed))) => {
                        is_at(place, expected) && dashed == flag.dashed
                    }
                    _ => false,
                }
        });
        if !held {
            wrong.push(format!("no flag “{}” at {:?}", flag.under, flag.at));
        }
    }
    let drawn: Vec<&Plate> = first
        .iter()
        .filter(|plate| matches!(plate.of, Of::LooksSigned(_)))
        .collect();
    let are_held = drawn.len() == file.drawn.len()
        && drawn.iter().zip(file.drawn).all(|(plate, (name, area))| {
            // Its frame is round the words it was known by, which stand within the drawn box.
            plate.under == format!("“{name}” is part of the page")
                && on_the_page(plate).is_some_and(|([left, bottom, right, top], dashed)| {
                    dashed
                        && left >= area[0]
                        && bottom >= area[1]
                        && right <= area[2]
                        && top <= area[3]
                })
        });
    if !are_held {
        wrong.push(format!("what only looks signed: {drawn:#?}"));
    }
}

/// The first sentence, the flags and their places, over every made file.
#[test]
fn the_window_answers_what_each_file_is() {
    let mut wrong = Vec::new();
    let all = files();
    assert_eq!(all.len(), FILES.len(), "each file has its answer");
    for (name, bytes) in all {
        let mut found = FILES.iter().filter(|file| name.starts_with(file.name));
        let (Some(file), None) = (found.next(), found.next()) else {
            panic!("{name} has one answer");
        };
        let mut viewer = opened(&bytes);
        let report = compared(&viewer);
        let facts = viewer.facts(DOCUMENT).expect("it is open");
        // As a window says it: what the comparison found, or what was said before it.
        let line = report
            .as_ref()
            .and_then(|report| about::compared(&facts, report))
            .or_else(|| {
                about::document(&facts)
                    .into_iter()
                    .find(|saying| saying.subject == Subject::Signatures)
            });
        let line = line.map_or_else(String::new, |line| line.sentence);
        let mut of_this = Vec::new();
        if line != file.line {
            of_this.push(format!("the line is “{line}”"));
        }
        beside(file, &mut viewer, report.as_ref(), &mut of_this);
        if !of_this.is_empty() {
            wrong.push(format!("{name} ({}): {}", file.why, of_this.join("; ")));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n\n"));
}
