//! A file open on disk reads as the same file held in memory, object for object — and what a
//! reader that seeks must refuse.
//!
//! ADR 0809's whole argument is that the interpretation is a function of the bytes alone,
//! whichever way they are held: a parser over a window is given the same slice it would see from
//! the offset in a whole file, and the window is accepted only where the parse examined nothing
//! at its end. These tests are that argument run rather than stated. The first two open every
//! document both ways and compare every object the cross-reference table names; the rest are
//! the hostile shapes a seeking reader meets — an offset past the end, a stated length that runs
//! off the file, a `/Prev` chain that loops across two sections, an object longer than a window —
//! each pinned to the answer the in-memory reader gives, which the rest of this crate's tests
//! pin to the standard.

// no sandbox worker: this crate has no image decoder to reach — the walk compares objects read two ways and interprets nothing (`tools/conformance/tests/sandbox_gates.rs`).

#![expect(
    clippy::expect_used,
    clippy::panic,
    clippy::print_stdout,
    reason = "test code: an explanatory panic is the intended failure, and the walk's output \
              is worth reading"
)]

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use pdf_syntax::{Document, FileBytes, Object, ObjectId, SyntaxResult};

/// The specification PDFs shipped in `doc/`.
fn shipped() -> Vec<PathBuf> {
    let doc = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../doc");
    let mut files: Vec<PathBuf> = std::fs::read_dir(&doc)
        .expect("doc/ is readable")
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.extension().is_some_and(|extension| extension == "pdf"))
        .collect();
    files.sort();
    files
}

/// A directory of this test's own, named after the process so parallel rounds cannot share it.
fn scratch(name: &str) -> PathBuf {
    let directory =
        std::env::temp_dir().join(format!("pdf-syntax-on-disk-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&directory).expect("a temporary directory");
    directory
}

/// Opens `path` both ways and compares everything the two documents say.
///
/// Returns how many objects were compared, or the shared refusal where neither opened.
fn agree(path: &Path) -> Result<usize, String> {
    let memory = Document::open(pdf_syntax::read_file(path).expect("readable"));
    let disk = Document::open(FileBytes::on_disk(path).expect("opens on disk"));
    let (memory, disk) = match (memory, disk) {
        (Ok(memory), Ok(disk)) => (memory, disk),
        (Err(from_memory), Err(from_disk)) => {
            assert_eq!(
                from_memory,
                from_disk,
                "{}: the refusals differ",
                path.display()
            );
            return Err(from_memory.to_string());
        }
        (memory, disk) => panic!(
            "{}: opened one way and not the other — in memory {:?}, on disk {:?}",
            path.display(),
            memory.as_ref().err(),
            disk.as_ref().err()
        ),
    };
    assert_eq!(
        memory.trailer(),
        disk.trailer(),
        "{}: the trailers differ",
        path.display()
    );
    assert_eq!(
        memory.was_recovered(),
        disk.was_recovered(),
        "{}",
        path.display()
    );
    assert_eq!(memory.catalog(), disk.catalog(), "{}", path.display());
    let numbers: Vec<u32> = memory.xref().object_numbers().collect();
    assert_eq!(
        numbers,
        disk.xref().object_numbers().collect::<Vec<u32>>(),
        "{}: the tables name different objects",
        path.display()
    );
    for number in &numbers {
        let memory_id = memory.defined_id(*number);
        let disk_id = disk.defined_id(*number);
        assert_eq!(
            memory_id,
            disk_id,
            "{}: object {number} has different defined generations",
            path.display()
        );
        assert_eq!(
            memory.get(memory_id),
            disk.get(disk_id),
            "{}: object {number} differs",
            path.display()
        );
    }
    assert_eq!(
        memory.misfiled_objects(),
        disk.misfiled_objects(),
        "{}",
        path.display()
    );
    assert_eq!(
        memory.padded_stream_keywords(),
        disk.padded_stream_keywords(),
        "{}",
        path.display()
    );
    assert!(disk.scan_refused().is_none(), "{}", path.display());
    assert!(
        disk.bytes().read_failure().is_none(),
        "{}: {:?}",
        path.display(),
        disk.bytes().read_failure()
    );
    Ok(numbers.len())
}

/// Every document in `doc/`, both ways, every object.
#[test]
fn every_shipped_document_reads_the_same_on_disk_as_in_memory() {
    let mut compared = 0usize;
    for path in shipped() {
        match agree(&path) {
            Ok(objects) => compared = compared.saturating_add(objects),
            Err(refusal) => println!("{}: refused both ways: {refusal}", path.display()),
        }
    }
    assert!(compared > 100_000, "{compared} objects compared");
}

/// The whole pdf.js corpus, both ways, every object. Not a gate: run it after a change to how
/// the file is read, with `-- --ignored`.
#[test]
#[ignore = "walks the pdf.js corpus; run by hand after a change to how the file is read"]
fn every_corpus_document_reads_the_same_on_disk_as_in_memory() {
    let corpus = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../doc/pdf.js/test/pdfs");
    let Ok(entries) = std::fs::read_dir(&corpus) else {
        println!("{} is not checked out; nothing walked", corpus.display());
        return;
    };
    let mut paths: Vec<PathBuf> = entries
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.extension().is_some_and(|extension| extension == "pdf"))
        .collect();
    paths.sort();
    let (mut documents, mut objects, mut refused) = (0usize, 0usize, 0usize);
    for path in &paths {
        match agree(path) {
            Ok(compared) => {
                documents = documents.saturating_add(1);
                objects = objects.saturating_add(compared);
            }
            Err(_) => refused = refused.saturating_add(1),
        }
    }
    println!(
        "{documents} documents agree on {objects} objects; {refused} refused both ways the same"
    );
    assert!(documents > 900, "{documents} documents agreed");
}

/// A file assembled from objects, with a cross-reference table whose entries `place` may bend.
fn assembled(objects: &[&[u8]], place: impl Fn(usize, usize) -> usize) -> Vec<u8> {
    let mut file = b"%PDF-1.7\n".to_vec();
    let mut offsets = Vec::new();
    for object in objects {
        offsets.push(file.len());
        file.extend_from_slice(object);
    }
    let xref_at = file.len();
    let mut table = format!(
        "xref\n0 {}\n0000000000 65535 f \n",
        objects.len().saturating_add(1)
    );
    for (index, offset) in offsets.iter().enumerate() {
        let _ = writeln!(table, "{:010} 00000 n ", place(index, *offset));
    }
    let _ = write!(
        table,
        "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n",
        objects.len().saturating_add(1)
    );
    file.extend_from_slice(table.as_bytes());
    file
}

const CATALOG: &[u8] = b"1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n";
const PAGES: &[u8] = b"2 0 obj\n<< /Type /Pages /Kids [] /Count 0 >>\nendobj\n";

/// Writes `bytes` to a file of its own and opens them both ways.
fn both_ways(name: &str, bytes: &[u8]) -> (SyntaxResult<Document>, SyntaxResult<Document>) {
    let directory = scratch(name);
    let path = directory.join(format!("{name}.pdf"));
    std::fs::write(&path, bytes).expect("the fixture is written");
    let memory = Document::open(bytes.to_vec());
    let disk = Document::open(FileBytes::on_disk(&path).expect("opens on disk"));
    (memory, disk)
}

/// §7.5.4's offset pointing past the file names nothing, and the object is found by its own
/// header — a scan, which reads the file on disk whole — exactly as in memory.
#[test]
fn an_offset_past_the_end_reads_the_same_on_disk_as_in_memory() {
    let bytes = assembled(&[CATALOG, PAGES], |index, offset| {
        if index == 1 { 99_999_999 } else { offset }
    });
    let (memory, disk) = both_ways("past-the-end", &bytes);
    let (memory, disk) = (memory.expect("opens"), disk.expect("opens"));
    let pages = ObjectId::new(2, 0);
    assert_eq!(memory.get(pages), disk.get(pages));
    assert!(disk.get(pages).as_dict().is_some(), "found by its header");
    assert_eq!(memory.misfiled_objects(), disk.misfiled_objects());
    assert_eq!(disk.misfiled_objects(), vec![2]);
    assert!(disk.scan_refused().is_none());
}

/// A `/Length` that runs off the file is delimited by the `endstream` search, both ways; a
/// window shorter than the stated length is grown rather than believed.
#[test]
fn a_length_that_runs_off_the_file_reads_the_same_on_disk_as_in_memory() {
    let mut stream = b"3 0 obj\n<< /Length 6000000000 >>\nstream\n".to_vec();
    stream.extend(std::iter::repeat_n(b'q', 10_000));
    stream.extend_from_slice(b"\nendstream\nendobj\n");
    let bytes = assembled(&[CATALOG, PAGES, &stream], |_, offset| offset);
    let (memory, disk) = both_ways("length-off-the-file", &bytes);
    let (memory, disk) = (memory.expect("opens"), disk.expect("opens"));
    let id = ObjectId::new(3, 0);
    assert_eq!(memory.get(id), disk.get(id));
    let data = disk.get(id);
    let data = data.as_stream().expect("a stream").data.clone();
    assert_eq!(
        data.len(),
        10_000,
        "delimited by `endstream`, not by the number"
    );
    assert!(data.iter().all(|byte| *byte == b'q'));
}

/// A stream longer than a window, with a right `/Length`, is read whole through a window that
/// the parser's own statement of what it needed has grown.
#[test]
fn a_stream_longer_than_a_window_reads_the_same_on_disk_as_in_memory() {
    let data: Vec<u8> = (0..200_000u32).map(|n| (n % 251) as u8).collect();
    let mut stream = format!("3 0 obj\n<< /Length {} >>\nstream\n", data.len()).into_bytes();
    stream.extend_from_slice(&data);
    stream.extend_from_slice(b"\nendstream\nendobj\n");
    let bytes = assembled(&[CATALOG, PAGES, &stream], |_, offset| offset);
    let (memory, disk) = both_ways("long-stream", &bytes);
    let (memory, disk) = (memory.expect("opens"), disk.expect("opens"));
    let id = ObjectId::new(3, 0);
    assert_eq!(memory.get(id), disk.get(id));
    let read = disk.get(id);
    assert_eq!(&*read.as_stream().expect("a stream").data, data.as_slice());
}

/// An object whose dictionary alone is longer than the first window — a string of many
/// kilobytes — is read whole, not cut at the window.
#[test]
fn an_object_longer_than_a_window_reads_the_same_on_disk_as_in_memory() {
    let mut long = b"3 0 obj\n<< /Note (".to_vec();
    long.extend(std::iter::repeat_n(b'n', 20_000));
    long.extend_from_slice(b") /After /TheString >>\nendobj\n");
    let bytes = assembled(&[CATALOG, PAGES, &long], |_, offset| offset);
    let (memory, disk) = both_ways("long-object", &bytes);
    let (memory, disk) = (memory.expect("opens"), disk.expect("opens"));
    let id = ObjectId::new(3, 0);
    assert_eq!(memory.get(id), disk.get(id));
    let read = disk.get(id);
    let dict = read.as_dict().expect("a dictionary");
    assert_eq!(
        dict.get("Note")
            .and_then(|note| note.as_string())
            .map(<[u8]>::len),
        Some(20_000)
    );
    assert!(
        dict.get("After").is_some(),
        "the entry after the string was read too"
    );
}

/// A classic table longer than a window reads the same on disk as in memory, and so does one
/// whose count overruns its entries and one with a 19-byte entry past the first window.
///
/// §7.5.4's entries are 20 bytes, so a table of 10 000 is three times the first 64 KiB window.
/// The window is sized from the subsection's count once it runs out (ADR 7749), and an entry
/// that keeps the 20-byte layout is read by it; a count the entries do not bear out, and an entry
/// that does not keep the layout, are each read the way they were before, both ways alike.
#[test]
fn a_classic_table_longer_than_a_window_reads_the_same_on_disk_as_in_memory() {
    const OBJECTS: usize = 10_000;
    let numbered: Vec<Vec<u8>> = (1..=OBJECTS)
        .map(|number| match number {
            1 => CATALOG.to_vec(),
            2 => PAGES.to_vec(),
            _ => format!("{number} 0 obj\n({number})\nendobj\n").into_bytes(),
        })
        .collect();
    let objects: Vec<&[u8]> = numbered.iter().map(Vec::as_slice).collect();
    let whole = assembled(&objects, |_, offset| offset);
    let header = format!("xref\n0 {}\n", OBJECTS + 1);
    let overrun = String::from_utf8(whole.clone())
        .expect("ASCII")
        .replacen(&header, &format!("xref\n0 {}\n", OBJECTS + 2), 1)
        .into_bytes();
    // Entry 7 000's end-of-line cut to one byte, as writers commonly cut it.
    let short = {
        let text = String::from_utf8(whole.clone()).expect("ASCII");
        let table = text.find(&header).expect("the table") + header.len();
        let at = table + 7_000 * 20 + 18;
        let mut bytes = whole.clone();
        bytes.remove(at);
        bytes
    };

    for (name, bytes) in [
        ("long-table", &whole),
        ("overrun-table", &overrun),
        ("short-entry", &short),
    ] {
        let (memory, disk) = both_ways(name, bytes);
        let (memory, disk) = (memory.expect("opens"), disk.expect("opens"));
        assert_eq!(memory.trailer(), disk.trailer(), "{name}");
        assert_eq!(memory.repairs(), disk.repairs(), "{name}");
        assert_eq!(
            memory.xref().object_numbers().collect::<Vec<u32>>(),
            disk.xref().object_numbers().collect::<Vec<u32>>(),
            "{name}"
        );
        for number in [1, 2, 3, 6_999, 7_000, 7_001, 9_999, 10_000] {
            let id = ObjectId::new(number, 0);
            assert_eq!(memory.get(id), disk.get(id), "{name}: object {number}");
        }
        assert!(!disk.was_recovered(), "{name}: read from its table");
        assert_eq!(disk.xref().len(), OBJECTS, "{name}");
    }
}

/// Two cross-reference sections whose `/Prev` entries name each other end, both ways, with the
/// same table: the cycle is detected on the offsets, which are the same numbers from a window
/// as from the whole.
#[test]
fn a_prev_loop_across_two_sections_reads_the_same_on_disk_as_in_memory() {
    let mut file = b"%PDF-1.7\n".to_vec();
    let catalog_at = file.len();
    file.extend_from_slice(CATALOG);
    let pages_at = file.len();
    file.extend_from_slice(PAGES);
    let first_at = file.len();
    // The first section names the catalogue and points back at the second.
    let second_at_guess = first_at.saturating_add(160);
    let first = format!(
        "xref\n0 2\n0000000000 65535 f \n{catalog_at:010} 00000 n \ntrailer\n<< /Size 3 /Root 1 0 R /Prev {second_at_guess} >>\n"
    );
    let mut padded = first.into_bytes();
    padded.resize(160, b' ');
    file.extend_from_slice(&padded);
    let second_at = file.len();
    assert_eq!(second_at, second_at_guess);
    // The second names the pages and points back at the first: a loop.
    let second = format!(
        "xref\n2 1\n{pages_at:010} 00000 n \ntrailer\n<< /Size 3 /Prev {first_at} >>\nstartxref\n{first_at}\n%%EOF\n"
    );
    file.extend_from_slice(second.as_bytes());

    let (memory, disk) = both_ways("prev-loop", &file);
    let (memory, disk) = (memory.expect("opens"), disk.expect("opens"));
    assert_eq!(memory.trailer(), disk.trailer());
    assert_eq!(
        memory.xref().object_numbers().collect::<Vec<u32>>(),
        disk.xref().object_numbers().collect::<Vec<u32>>()
    );
    for number in [1, 2] {
        let id = ObjectId::new(number, 0);
        assert_eq!(memory.get(id), disk.get(id));
        assert!(
            disk.get(id).as_dict().is_some(),
            "object {number} is reached"
        );
    }
    assert!(
        !disk.was_recovered(),
        "both sections were read from the chain"
    );
}

/// §7.3.10 identifies an object by both number and generation. Both routes must
/// return the literal value at generation7, while the generation-zero lookup is null.
#[test]
fn both_read_routes_compare_the_object_at_its_defined_nonzero_generation() {
    let mut bytes = b"%PDF-1.7\n".to_vec();
    let mut offsets = Vec::new();
    for object in [
        &b"1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n"[..],
        &b"2 0 obj\n<< /Type /Pages /Kids [3 0 R] /Count 1 >>\nendobj\n"[..],
        &b"3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] /Resources <<>> >>\nendobj\n"[..],
        &b"4 7 obj\n123\nendobj\n"[..],
    ] {
        offsets.push(bytes.len());
        bytes.extend_from_slice(object);
    }
    let xref_at = bytes.len();
    let mut xref = String::from("xref\n0 5\n0000000000 65535 f \n");
    for (offset, generation) in offsets.iter().zip([0_u16, 0, 0, 7]) {
        writeln!(xref, "{offset:010} {generation:05} n ").expect("xref row");
    }
    write!(
        xref,
        "trailer\n<< /Size 5 /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
    )
    .expect("trailer");
    bytes.extend_from_slice(xref.as_bytes());

    let directory = scratch("nonzero-generation");
    let path = directory.join("nonzero-generation.pdf");
    std::fs::write(&path, &bytes).expect("fixture is written");
    let memory = Document::open(bytes).expect("in-memory PDF opens");
    let disk =
        Document::open(FileBytes::on_disk(&path).expect("file opens")).expect("disk PDF opens");

    assert!(!memory.was_recovered() && !disk.was_recovered());
    assert!(!memory.cross_reference_chain_was_cut() && !disk.cross_reference_chain_was_cut());
    assert_eq!(
        agree(&path),
        Ok(4),
        "the corpus comparator reaches all defined objects"
    );

    let expected_id = ObjectId::new(4, 7);
    assert_eq!(memory.defined_id(4), expected_id);
    assert_eq!(disk.defined_id(4), expected_id);
    assert_eq!(memory.get(expected_id), Object::Integer(123));
    assert_eq!(disk.get(expected_id), Object::Integer(123));
    assert_eq!(memory.get(ObjectId::new(4, 0)), Object::Null);
    assert_eq!(disk.get(ObjectId::new(4, 0)), Object::Null);
    assert_eq!(memory.get(expected_id), disk.get(expected_id));
    drop(disk);
    std::fs::remove_dir_all(directory).expect("fixture removed");
}

/// An object, and the cross-reference table itself, each named by an offset at the start of a
/// long run of NUL read the same on disk as in memory: §7.2.3 makes NUL white space and treats
/// the run as one character, so the window moves to the run's last byte rather than growing over
/// it (ADR 8037), and every position it hands out — a stream's data, a repair's place — is the
/// file's.
#[test]
fn offsets_into_a_run_of_white_space_read_the_same_on_disk_as_in_memory() {
    const RUN: usize = 8 << 20;
    let run = vec![0u8; RUN];
    let mut stream = run.clone();
    stream.extend_from_slice(b"3 0 obj\n<< /Length 5 >>\nstream\nhello\nendstream\nendobj\n");
    let mut file = b"%PDF-1.7\n".to_vec();
    let mut offsets = Vec::new();
    for object in [CATALOG, PAGES, stream.as_slice()] {
        offsets.push(file.len());
        file.extend_from_slice(object);
    }
    let startxref = file.len();
    file.extend_from_slice(&run);
    file.extend_from_slice(b"xref\n0 4\n0000000000 65535 f \n");
    for offset in offsets {
        file.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    file.extend_from_slice(
        format!("trailer\n<< /Size 4 /Root 1 0 R >>\nstartxref\n{startxref}\n%%EOF\n").as_bytes(),
    );

    let directory = scratch("white-space-runs");
    let path = directory.join("runs.pdf");
    std::fs::write(&path, &file).expect("the fixture is written");
    assert_eq!(agree(&path), Ok(3));
    let memory = Document::open(file.clone()).expect("opens in memory");
    let disk = Document::open(FileBytes::on_disk(&path).expect("opens on disk")).expect("opens");
    assert!(
        !disk.was_recovered(),
        "the table was read where startxref names it"
    );
    let stream = disk.get(ObjectId::new(3, 0));
    assert_eq!(&*stream.as_stream().expect("a stream").data, b"hello");
    assert_eq!(memory.repairs(), disk.repairs());
    drop(disk);
    std::fs::remove_dir_all(directory).expect("fixture removed");
}
