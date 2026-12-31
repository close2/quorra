//! ADR 4337 point 5 on GTK's dialogue route: the job's losses are counted in `begin-print`, over
//! the pages the dialogue chose, and the reader's `--print-losses=` decides before a page is drawn
//! (ADR 4797).

use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gtk4::glib;
use gtk4::prelude::*;
use pdf_model::view::WidgetAppearances;
use viewer_core::{Command, Printing, Sheet};
use viewer_host::printing::{Held, PrintLosses};
use viewer_host::{ReaderWords, Settings, trace::Trace};

use super::printing::pages_to_print;
use super::{Host, Opening};

/// A file of `objects`, numbered from 1, with a cross-reference table and the first as root.
pub(super) fn written(objects: &[&str]) -> Vec<u8> {
    use std::fmt::Write as _;
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        let _ = write!(out, "{} 0 obj\n{body}\nendobj\n", index.saturating_add(1));
    }
    let xref = out.len();
    let size = objects.len().saturating_add(1);
    let _ = write!(out, "xref\n0 {size}\n0000000000 65535 f \n");
    for offset in offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {size} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n"
    );
    out.into_bytes()
}

/// ISO 32000-2 §12.5.5: a `Stamp` with no `/AP`, which no construction here draws (ADR 4337 point
/// 4), as object 4 with Table 167's Print flag (`/F 4`) set, on the first of two pages.
fn a_stamp_with_no_appearance() -> Vec<u8> {
    written(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R 5 0 R] /Count 2 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Annots [4 0 R] >>",
        "<< /Type /Annot /Subtype /Stamp /F 4 /Rect [20 20 120 60] /Name /Draft >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>",
    ])
}

/// The GTK window over `bytes` at `level`, taken in, with a print operation granted.
fn printing(label: &str, bytes: &[u8], level: PrintLosses) -> Rc<RefCell<Host>> {
    let directory = std::env::temp_dir().join(format!(
        "quorra-gtk-print-losses-{label}-{}",
        std::process::id()
    ));
    std::fs::create_dir_all(&directory).expect("a temporary directory");
    let document = directory.join("printed.pdf");
    std::fs::write(&document, bytes).expect("the document is written");
    let opening = Opening::start(
        Path::new(&document),
        None,
        WidgetAppearances::Delegated,
        Settings {
            print_losses: level,
            ..Settings::default()
        },
        ReaderWords::default(),
    )
    .expect("the document is on disk");
    let app = super::test_application::registered();
    let host = Host::open(&app, opening, Trace::off(Instant::now()));
    host.borrow_mut().resized(400, 400);
    let began = Instant::now();
    let context = glib::MainContext::default();
    while {
        let host = host.borrow();
        host.state.anticipated.is_some() || host.state.awaiting.is_some()
    } {
        assert!(
            began.elapsed() < Duration::from_mins(2),
            "the window never took the document"
        );
        if !context.iteration(false) {
            std::thread::sleep(Duration::from_millis(2));
        }
    }
    std::fs::remove_dir_all(&directory).expect("the temporary directory is removed");
    let granted: Vec<_> = host
        .borrow_mut()
        .state
        .viewer
        .handle(Command::Print(Printing::Start(Sheet {
            media: None,
            scale: 300.0 / 72.0,
            page_scale: 1.0,
        })))
        .collect();
    drop(granted);
    host
}

#[gtk4::test]
fn a_mark_the_page_cannot_draw_holds_the_job_at_ask_and_refuse_and_is_said_at_warn() {
    let bytes = a_stamp_with_no_appearance();
    let host = printing("ask", &bytes, PrintLosses::Ask);
    let Ok(Held::Ask {
        question, declined, ..
    }) = host.borrow().hold_the_job(&[0, 1])
    else {
        panic!("ask holds the job for a question");
    };
    assert!(
        question.reasons.contains("page 1") && question.reasons.contains("object 4"),
        "{}",
        question.reasons
    );
    assert!(declined.starts_with("nothing was printed"), "{declined}");
    assert_eq!(
        host.borrow().hold_the_job(&[1]),
        Ok(Held::Print { said: None }),
        "the page without the stamp loses nothing"
    );

    let host = printing("refuse", &bytes, PrintLosses::Refuse);
    let Ok(Held::Refuse(said)) = host.borrow().hold_the_job(&[0]) else {
        panic!("refuse holds the job");
    };
    assert!(said.contains("object 4"), "{said}");

    let host = printing("warn", &bytes, PrintLosses::Warn);
    let Ok(Held::Print { said: Some(said) }) = host.borrow().hold_the_job(&[0]) else {
        panic!("warn prints and says");
    };
    assert!(said.contains("object 4"), "{said}");
}

#[gtk4::test]
fn a_page_with_nothing_to_lose_prints_without_a_question() {
    let bytes = written(&[
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] >>",
    ]);
    let host = printing("none", &bytes, PrintLosses::Ask);
    assert_eq!(
        host.borrow().hold_the_job(&[0]),
        Ok(Held::Print { said: None })
    );
}

/// The count is over the dialogue's ranges where it chose ranges, and over every page otherwise.
#[gtk4::test]
fn the_count_is_over_the_pages_the_dialogue_chose() {
    let operation = gtk4::PrintOperation::new();
    assert_eq!(pages_to_print(&operation, 3), vec![0, 1, 2]);
    let settings = gtk4::PrintSettings::new();
    settings.set_print_pages(gtk4::PrintPages::Ranges);
    settings.set_page_ranges(&[gtk4::PageRange::new(2, 5), gtk4::PageRange::new(0, 0)]);
    operation.set_print_settings(Some(&settings));
    assert_eq!(pages_to_print(&operation, 4), vec![0, 2, 3]);
    settings.set_print_pages(gtk4::PrintPages::Current);
    operation.set_print_settings(Some(&settings));
    assert_eq!(pages_to_print(&operation, 2), vec![0, 1]);
}

/// The level is a row of the settings with its four words, and the one chosen there is the one the job
/// is held at (ADR 4829): a window launched at `print` refuses the job once a person picks `refuse`.
#[gtk4::test]
fn the_level_chosen_in_the_settings_is_the_one_the_job_is_held_at() {
    use viewer_host::kept_settings::Name;
    use viewer_host::native_window::NativeWindow as _;
    use viewer_host::settings_dialogue::{Given, Holds, Which};
    let bytes = a_stamp_with_no_appearance();
    let host = printing("menu", &bytes, PrintLosses::Print);
    let name = Name::Act(viewer_host::Act::PrintingWithLosses);
    let row = host
        .borrow_mut()
        .settings_pages(Which::Settings)
        .into_iter()
        .flat_map(|page| page.rows)
        .find(|row| row.name == name)
        .expect("the act has a row");
    let Holds::Choice { words, .. } = row.holds else {
        panic!("its levels are words to choose from");
    };
    let refuse = words.iter().position(|word| word == "Refuse").expect("one");
    let done = host
        .borrow_mut()
        .setting_given(Which::Settings, name, Given::Word(refuse));
    assert_eq!(done, Ok(()));
    assert_eq!(
        host.borrow().state.restrictions.print_losses(),
        PrintLosses::Refuse
    );
    let Ok(Held::Refuse(said)) = host.borrow().hold_the_job(&[0]) else {
        panic!("the level the menu set refuses the job");
    };
    assert!(said.contains("object 4"), "{said}");
}

/// The press's route takes the dialogue's ranges, order, copies, sides, paper and tray, and sends back the
/// toolkit's way, by name, every choice it cannot carry (ADR 8958). Driven by settings a test
/// states, since GTK's operation runs only where it found a printer.
#[gtk4::test]
fn the_press_s_route_carries_ranges_order_copies_and_sides_and_refuses_the_rest() {
    use super::printing::press_job_of;
    use viewer_host::print_route::{
        NOT_AT_AN_HOUR, NOT_CURRENT, NOT_EVEN_ODD, NOT_N_UP, NOT_SCALED, NOT_UNCOLLATED, Paper,
        Route, Unpapered, not_on_that_paper,
    };
    use viewer_host::print_submission::{
        Accepts, ListedSize, MediaSize, PaperSupport, PrintOption, Printer, Sides,
    };
    // A4 and A3, as ISO 216 gives them in millimetres.
    let a4 = |_: usize| Some(pdf_render::Size::new(595.28, 841.89));
    let on_a4 = Paper::Chosen {
        width: 595.28,
        height: 841.89,
    };
    let on_a3 = Paper::Chosen {
        width: 841.89,
        height: 1190.55,
    };
    let route = Route::of(
        "queue",
        Printer::at("ipp://127.0.0.1:9/printers/queue").expect("an ipp address"),
        Ok(Accepts {
            formats: vec!["application/pdf".to_owned()],
            colour: Some(true),
            paper: PaperSupport {
                sizes: vec![ListedSize {
                    x: (21_000, 21_000),
                    y: (29_700, 29_700),
                }],
                sources: vec!["tray-1".to_owned(), "tray-2".to_owned()],
                ..PaperSupport::default()
            },
        }),
    )
    .press()
    .cloned()
    .expect("the press's route");
    let settings = gtk4::PrintSettings::new();
    settings.set("cups-InputSlot", Some("Tray2"));
    settings.set("cups-OutputBin", Some("Rear"));
    settings.set("cups-ColorModel", Some("gtk-ignore-value"));
    settings.set("cover-before", Some("standard"));
    settings.set("print-at", Some("on-hold"));
    settings.set_print_pages(gtk4::PrintPages::Ranges);
    settings.set_page_ranges(&[gtk4::PageRange::new(1, 3)]);
    settings.set_reverse(true);
    settings.set_n_copies(2);
    settings.set_collate(true);
    settings.set_duplex(gtk4::PrintDuplex::Horizontal);
    settings.set_resolution(600);
    let chosen = press_job_of(route.clone(), &settings, 4, on_a4, &a4).expect("carried");
    // Pages 2 to 4 on both sides, last leaf first: page 4 with a blank back, then 2 and 3.
    assert_eq!(chosen.pages, vec![Some(3), None, Some(1), Some(2)]);
    assert_eq!(chosen.dpi, Some(600.0));
    assert_eq!(
        chosen.template.copies.map(std::num::NonZeroU16::get),
        Some(2)
    );
    assert_eq!(chosen.template.sides, Some(Sides::TwoSidedLongEdge));
    settings.set_duplex(gtk4::PrintDuplex::Simplex);
    let on_one_side = press_job_of(route.clone(), &settings, 4, on_a4, &a4).expect("carried");
    assert_eq!(on_one_side.pages, vec![Some(3), Some(2), Some(1)]);
    let refused = |change: &dyn Fn(&gtk4::PrintSettings)| {
        let settings = gtk4::PrintSettings::new();
        change(&settings);
        press_job_of(route.clone(), &settings, 4, on_a4, &a4).err()
    };
    assert_eq!(
        refused(&|settings| settings.set_print_pages(gtk4::PrintPages::Current)),
        Some(NOT_CURRENT.to_owned())
    );
    assert_eq!(
        refused(&|settings| settings.set_page_set(gtk4::PageSet::Even)),
        Some(NOT_EVEN_ODD.to_owned())
    );
    assert_eq!(
        refused(&|settings| settings.set_number_up(2)),
        Some(NOT_N_UP.to_owned())
    );
    assert_eq!(
        refused(&|settings| settings.set_scale(50.0)),
        Some(NOT_SCALED.to_owned())
    );
    assert_eq!(
        refused(&|settings| {
            settings.set_n_copies(3);
            settings.set_collate(false);
        }),
        Some(NOT_UNCOLLATED.to_owned())
    );
    assert_eq!(
        refused(&|settings| settings.set("print-at", Some("at"))),
        Some(NOT_AT_AN_HOUR.to_owned())
    );
    // The queue's own choices go back to it by its own names; the tray is the job's paper's.
    assert_eq!(
        chosen.template.options,
        PrintOption::carried([
            ("OutputBin", "Rear"),
            ("job-sheets", "standard,none"),
            ("job-hold-until", "indefinite"),
        ])
    );
    let paper = chosen.template.paper.expect("a paper");
    assert_eq!(
        paper.size,
        Some(MediaSize {
            x: 21_000,
            y: 29_700
        })
    );
    assert_eq!(paper.source.as_deref(), Some("tray-2"));
    assert_eq!(
        refused(&|settings| settings.set("cups-InputSlot", Some("Envelope"))),
        Some(not_on_that_paper(Unpapered::Tray))
    );
    assert_eq!(
        press_job_of(route, &gtk4::PrintSettings::new(), 4, on_a3, &a4).err(),
        Some(not_on_that_paper(Unpapered::Unlisted))
    );
}
