//! Holds a document against the one that was made of it, and says on which pages more is different than what
//! was announced (ADRs 11693, 11739): for a run over many documents.
//!
//! ```text
//! cargo run -p pdf-difference-worker --example pages_beside -- was.pdf is.pdf fewer-dots
//! ```
//!
//! The third word is what was announced: `nothing`, `fewer-dots`, `grey`, `drawn`, which is a page that
//! is a picture now, or `blacked-out`, where the earlier document has the marks. The worker is found beside this program, or by `PDF_DIFFERENCE_WORKER`.

use std::path::Path;
use std::process::ExitCode;
use std::sync::mpsc::channel;

use pdf_difference_worker::{Announced, AskedOfTwo, Bounds, Expected, LookedAt, One, Two};
use pdf_syntax::FileBytes;

fn main() -> ExitCode {
    let given: Vec<String> = std::env::args().skip(1).collect();
    let [was, is, announced] = &given[..] else {
        eprintln!("was.pdf is.pdf nothing|fewer-dots|grey|drawn|blacked-out");
        return ExitCode::from(2);
    };
    match compared(was, is, announced) {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("{why}");
            ExitCode::FAILURE
        }
    }
}

/// What the third word says of how the pages may look.
fn expected(word: &str) -> Result<Expected, String> {
    let fewer = |everything, grey| Expected::FewerDots { everything, grey };
    Ok(match word {
        "nothing" => Expected::Nothing,
        "fewer-dots" => fewer(false, false),
        "grey" => fewer(false, true),
        "blacked-out" => Expected::BlackedOut,
        "drawn" => fewer(true, false),
        other => return Err(format!("{other} is nothing that is announced")),
    })
}

fn compared(was: &str, is: &str, announced: &str) -> Result<(), String> {
    let one = |place: &str| {
        Ok::<_, String>(One {
            bytes: FileBytes::on_disk(Path::new(place)).map_err(|why| format!("{place}: {why}"))?,
            password: None,
        })
    };
    let (wake, woken) = channel();
    let mut two = Two::start(
        AskedOfTwo {
            was: one(was)?,
            is: one(is)?,
            announced: Announced {
                everywhere: expected(announced)?,
                on: [].into(),
            },
            bounds: Bounds::default(),
            program: None,
        },
        move || {
            // Nobody waits any more once the last page is said.
            let _ = wake.send(());
        },
    );
    while !two.is_over() && woken.recv().is_ok() {
        two.collect();
    }
    two.collect();
    for (at, looked_at) in two.found() {
        let page = at.saturating_add(1);
        match looked_at {
            LookedAt::Not => println!("page {page}: not known"),
            LookedAt::Drawn(beside) if looked_at.is_different() => println!(
                "page {page}: {} places, {} not announced{}: {:?}",
                beside.places.len(),
                beside.unexpected.len(),
                if beside.reshaped { ", reshaped" } else { "" },
                beside.unexpected.first()
            ),
            LookedAt::Drawn(_) => {}
        }
    }
    let why = two.why_ended().unwrap_or("to the end");
    println!(
        "{:?} pages, {} compared, {why}",
        two.pages(),
        two.found().len()
    );
    Ok(())
}
