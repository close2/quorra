//! The options Qt's print dialogue sets for the print system reach this host (ADR 9680).
//!
//! They are read off the print engine under a key that is Qt's own and in none of its public
//! headers, so nothing but the installed Qt can say that it is still the right one: were it to
//! change, a job of the odd pages alone would print every page on the press's route with no word
//! said. A small program built against that Qt chooses the odd pages through the function Qt's own
//! dialogue calls, and reads them back through the header the window reads them with. It then takes
//! the choice of pages out of those options as the window does, which holds only where the engine
//! keeps the list it is given back (ADR 9864). It chooses pages on Qt's own dialogue and then a file
//! in the queue's place, which leaves the choice on the dialogue alone; and it prints a side with
//! nothing on it, which has to be a page of what is printed. No
//! display and no printer: Qt's `offscreen` platform, and a loopback endpoint standing in for
//! CUPS with one queue, which is sent no job.
#![cfg(all(unix, qt_print_support))]
#![expect(
    clippy::expect_used,
    reason = "a test's helper that cannot go on is the test failing"
)]

use std::io::{BufRead as _, BufReader, Read as _, Write as _};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::Command;

/// The least PPD that `libcups` opens, which is where Qt reads a queue's paper: one size, A4.
const PPD: &str = "*PPD-Adobe: \"4.3\"\n*FormatVersion: \"4.3\"\n*FileVersion: \"1.0\"\n\
    *LanguageVersion: English\n*LanguageEncoding: ISOLatin1\n*PCFileName: \"STANDIN.PPD\"\n\
    *Manufacturer: \"Stand-in\"\n*Product: \"(Stand-in)\"\n*PSVersion: \"(3010.000) 0\"\n\
    *ModelName: \"Stand-in\"\n*ShortNickName: \"Stand-in\"\n*NickName: \"Stand-in\"\n\
    *OpenUI *PageSize: PickOne\n*DefaultPageSize: A4\n\
    *PageSize A4: \"<</PageSize[595 842]>>setpagedevice\"\n*CloseUI: *PageSize\n\
    *DefaultImageableArea: A4\n*ImageableArea A4: \"0 0 595 842\"\n\
    *DefaultPaperDimension: A4\n*PaperDimension A4: \"595 842\"\n";

/// One attribute of an IPP message (RFC 8010 section 3.1.4).
fn attribute(into: &mut Vec<u8>, tag: u8, name: &str, value: &[u8]) {
    let length = |bytes: usize| {
        u16::try_from(bytes)
            .expect("a short attribute")
            .to_be_bytes()
    };
    into.push(tag);
    into.extend(length(name.len()));
    into.extend(name.as_bytes());
    into.extend(length(value.len()));
    into.extend(value);
}

/// The stand-in's answer to any IPP request: success, and its one queue.
fn queue(request: &[u8], port: u16) -> Vec<u8> {
    let mut answer = vec![1, 1, 0, 0];
    answer.extend(request.get(4..8).expect("a request's number"));
    answer.push(0x01);
    attribute(&mut answer, 0x47, "attributes-charset", b"utf-8");
    attribute(&mut answer, 0x48, "attributes-natural-language", b"en");
    answer.push(0x04);
    attribute(&mut answer, 0x42, "printer-name", b"stand-in");
    let address = format!("ipp://127.0.0.1:{port}/printers/stand-in");
    attribute(
        &mut answer,
        0x45,
        "printer-uri-supported",
        address.as_bytes(),
    );
    attribute(&mut answer, 0x23, "printer-state", &3_i32.to_be_bytes());
    attribute(&mut answer, 0x23, "printer-type", &4_i32.to_be_bytes());
    attribute(&mut answer, 0x22, "printer-is-accepting-jobs", &[1]);
    attribute(&mut answer, 0x41, "printer-info", b"Stand-in");
    answer.push(0x03);
    answer
}

/// Serves requests on one connection until the client closes it or stops making sense.
fn serve(stream: TcpStream, port: u16) -> std::io::Result<()> {
    let mut writing = stream.try_clone()?;
    let mut reading = BufReader::new(stream);
    loop {
        let mut head = String::new();
        if reading.read_line(&mut head)? == 0 {
            return Ok(());
        }
        let (mut length, mut chunked) = (0_usize, false);
        loop {
            let mut line = String::new();
            reading.read_line(&mut line)?;
            let line = line.trim().to_ascii_lowercase();
            if line.is_empty() {
                break;
            }
            if let Some(stated) = line.strip_prefix("content-length:") {
                length = stated.trim().parse().expect("a length");
            }
            chunked |= line.starts_with("transfer-encoding:") && line.ends_with("chunked");
            if line.starts_with("expect:") {
                writing.write_all(b"HTTP/1.1 100 Continue\r\n\r\n")?;
            }
        }
        let mut body = Vec::new();
        while chunked {
            let mut size = String::new();
            reading.read_line(&mut size)?;
            let size = u64::from_str_radix(size.trim(), 16).expect("a chunk's size");
            reading.by_ref().take(size).read_to_end(&mut body)?;
            reading.read_line(&mut String::new())?;
            chunked = size != 0;
        }
        reading
            .by_ref()
            .take(u64::try_from(length).expect("a length"))
            .read_to_end(&mut body)?;
        let (kind, answer) = if head.starts_with("POST ") {
            ("application/ipp", queue(&body, port))
        } else {
            ("application/vnd.cups-ppd", PPD.as_bytes().to_vec())
        };
        write!(
            writing,
            "HTTP/1.1 200 OK\r\nContent-Type: {kind}\r\nContent-Length: {}\r\n\r\n",
            answer.len()
        )?;
        writing.write_all(&answer)?;
    }
}

/// Where the installed Qt keeps `what`, as the `qmake6` this crate is built with says.
fn installed(what: &str) -> PathBuf {
    let answer = Command::new("qmake6")
        .args(["-query", what])
        .output()
        .expect("the qmake6 this crate was built with");
    PathBuf::from(String::from_utf8_lossy(&answer.stdout).trim())
}

/// Whether page `index` has a mark on it, as this program draws it.
fn marks(
    document: &pdf_syntax::Document,
    pages: &pdf_model::page::Pages<'_>,
    index: usize,
) -> bool {
    let page = pages.get(index).expect("a page of the document");
    let drawn = pdf_model::interpret(document, &page);
    !drawn.display_list.commands().is_empty()
}

#[test]
fn the_page_set_qt_s_dialogue_chooses_is_the_one_this_host_reads() {
    let plugins = installed("QT_INSTALL_PLUGINS").join("printsupport");
    if !plugins.join("libcupsprintersupport.so").exists() {
        println!(
            "skipped: this Qt prints to no CUPS queue ({})",
            plugins.display()
        );
        return;
    }
    let headers = installed("QT_INSTALL_HEADERS");
    let libraries = installed("QT_INSTALL_LIBS");
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    let scratch = Path::new(env!("CARGO_TARGET_TMPDIR")).join("print-system-options");
    std::fs::create_dir_all(&scratch).expect("a folder of the test's own");
    let program = scratch.join("probe");
    let built = Command::new("c++")
        .args(["-std=c++17", "-fPIC", "-o"])
        .arg(&program)
        .arg(format!(
            "-DPRINT_SUPPORT_LIBRARY=\"{}\"",
            libraries.join("libQt6PrintSupport.so.6").display()
        ))
        .arg("-I")
        .arg(here.join("cpp"))
        .arg("-I")
        .arg(&headers)
        .args(
            ["QtCore", "QtGui", "QtWidgets", "QtPrintSupport"]
                .map(|module| format!("-I{}", headers.join(module).display())),
        )
        .arg(here.join("tests/print_options/probe.cpp"))
        .arg(format!("-L{}", libraries.display()))
        .args(["-lQt6PrintSupport", "-lQt6Widgets", "-lQt6Gui", "-lQt6Core"])
        .output()
        .expect("the C++ compiler this crate was built with");
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );

    let listener = TcpListener::bind("127.0.0.1:0").expect("a loopback port");
    let port = listener.local_addr().expect("bound").port();
    std::thread::spawn(move || {
        for stream in listener.incoming().map_while(Result::ok) {
            // A client that goes away mid-request is libcups closing a connection it is done with.
            std::thread::spawn(move || drop(serve(stream, port)));
        }
    });
    let blank = scratch.join("blank-side.pdf");
    let chosen = scratch.join("chosen.pdf");
    // Qt's dialogue asks before it writes over a file, and nobody is there to answer.
    if chosen.exists() {
        std::fs::remove_file(&chosen).expect("the file of an earlier run");
    }
    let ran = Command::new(&program)
        .arg(&chosen)
        .arg(&blank)
        .env("QT_QPA_PLATFORM", "offscreen")
        .env("CUPS_SERVER", format!("127.0.0.1:{port}"))
        // No lpoptions, and so no queue, of the person running the test.
        .env("HOME", &scratch)
        .env("LD_LIBRARY_PATH", &libraries)
        .output()
        .expect("the program just built");
    assert!(
        ran.status.success(),
        "{}: {}",
        ran.status,
        String::from_utf8_lossy(&ran.stderr)
    );
    let words = String::from_utf8_lossy(&ran.stdout).into_owned();
    let words: Vec<&str> = words.lines().collect();
    assert!(
        words.chunks(2).any(|pair| pair == ["page-set", "odd"]),
        "the key the window reads answers {words:?}"
    );
    let took: Vec<&str> = words
        .iter()
        .copied()
        .filter(|line| line.contains(": "))
        .collect();
    assert_eq!(
        took,
        [
            "odd of every page: set 1, pages , taken, keeps ",
            "nothing chosen: set 0, pages , taken, keeps ",
            "odd of pages 2 to 5: set 1, pages , taken, keeps ",
            "listed pages: set 0, pages 1,3-4, taken, keeps number-up 4",
            "on a side: 4",
            // Qt's engine for a file has no options, and its dialogue still shows the choice.
            "a file: set 1, pages 2,4-7, options ",
            "a list that names none: not read",
        ]
    );
    let printed = std::fs::read(&blank).expect("the file with a blank side");
    let document = pdf_syntax::Document::open(printed).expect("Qt wrote a PDF");
    let pages = pdf_model::page::Pages::new(&document);
    let marked: Vec<bool> = (0..pages.len())
        .map(|index| marks(&document, &pages, index))
        .collect();
    assert_eq!(marked, [true, false, true], "a sheet's back is left blank");
}
