//! The finds as this window hands them to Qt: the number beside the words, the switches and the rows of
//! the list are of the same finds (ADRs 11479 to 11481).

use std::time::{Duration, Instant};

use viewer_core::{Answer, Query};

use super::super::Host;
use super::{opened, written};

/// Three pages: four places a careless search finds, three whole words, two of them written as they are
/// looked for.
fn window() -> Host {
    let mut objects = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [4 0 R 6 0 R 8 0 R] /Count 3 >>".to_owned(),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_owned(),
    ];
    for words in ["(needle Needle needles)", "()", "(a needle)"] {
        let line = format!("BT /F 10 Tf 20 100 Td {words} Tj ET");
        let content = objects.len().saturating_add(2);
        objects.push(format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 200] /Contents {content} 0 R \
             /Resources << /Font << /F 3 0 R >> >> >>"
        ));
        objects.push(format!(
            "<< /Length {} >>\nstream\n{line}\nendstream",
            line.len()
        ));
    }
    let objects: Vec<&str> = objects.iter().map(String::as_str).collect();
    let path = std::env::temp_dir().join(format!("quorra-qt-finds-{}.pdf", std::process::id()));
    std::fs::write(&path, written(&objects)).expect("the temporary directory takes a document");
    let mut host = opened(&path);
    let _ = std::fs::remove_file(&path);
    host.resized(400, 400, 1.0);
    host.state.presented = true;
    host
}

/// Until every page is searched.
fn counted(host: &mut Host) -> String {
    let began = Instant::now();
    host.finds_look();
    while host.finds_want_a_look() {
        assert!(began.elapsed() < Duration::from_mins(2));
        std::thread::sleep(Duration::from_millis(2));
        host.finds_look();
    }
    host.finds_beside()
}

#[test]
fn the_switches_the_number_and_the_list_are_of_the_same_finds() {
    let mut host = window();
    assert!(
        !host.finds_asked(),
        "nothing is read for a bar nobody opened"
    );
    assert_ne!(host.panel_empty(host.finds_panel()), "");
    host.retype("needle");
    host.find(false);
    assert_eq!(counted(&mut host), "1 of 4");
    host.finds_match(true, false);
    assert_eq!(counted(&mut host), "1 of 3");
    host.finds_match(true, true);
    assert_eq!(counted(&mut host), "1 of 2");
    assert_eq!(host.matches().len(), 1, "and so are the marks on the page");

    let finds = host.finds(true);
    assert_eq!((finds.rows, finds.current), (4, 1));
    assert_eq!(host.panel_empty(host.finds_panel()), "");
    assert!(host.find_row(0).heading);
    assert_eq!(host.finds_step(1), 3);
    let row = host.find_row(3);
    assert_eq!((row.before.as_str(), row.found.as_str()), ("a ", "needle"));
    let Answer::View(view) = host.state.viewer.query(Query::View) else {
        panic!("a document is in front");
    };
    assert_eq!(view.page, 2, "the page went with the keyboard");
    assert_eq!(
        host.message, "found \"needle\" on page 3",
        "the line at the foot is about the find gone to"
    );
    assert_eq!(counted(&mut host), "2 of 2");

    host.find_stop();
    assert!(!host.finds_asked());
}
