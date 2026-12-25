//! A caller that copies only the pictures the window calls new shows the page as it is after every
//! kind of change, and a change that left the pixels alone is told without reading one of them
//! (ADR 10122).

use viewer_host::native_window::NativeWindow as _;
use viewer_host::policy::{Level, Policy, Words};

use super::repainted::Repainted;
use super::repainted::tests::digested;
use super::{OwedKind, Window};

#[path = "../../../../tools/conformance/test-support/changing_pages.rs"]
mod changing_pages;

use changing_pages::Pixels;

/// The page area of a caller such as the Windows host: each picture as it last copied it.
#[derive(Default)]
struct Caller(Vec<Vec<u8>>);

impl Caller {
    /// Lets the window come to rest, copying what it says is new as a caller's loop does, and
    /// answers how many pictures were copied.
    fn settle(&mut self, window: &mut Window) -> usize {
        let mut copied = 0_usize;
        for _ in 0..60_000 {
            copied = copied.saturating_add(self.repaint(window));
            if window.interval().is_none() {
                return copied.saturating_add(self.repaint(window));
            }
            window.tick();
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        panic!("the window never came to rest");
    }

    /// Copies the pictures one batch of repaints calls new, and looks at every picture shown.
    fn repaint(&mut self, window: &mut Window) -> usize {
        let owed = window.take_owed();
        let mut copied = 0_usize;
        for index in (0..owed.len()).filter(|&at| owed.kind(at) == Some(OwedKind::Repaint)) {
            let repaint: &Repainted = owed.repaint(index).expect("a repaint");
            self.0.resize_with(window.frame_count(), Vec::new);
            for (at, kept) in self.0.iter_mut().enumerate() {
                if repaint.fresh(at).expect("a picture shown") {
                    window
                        .frame_pixels(at)
                        .expect("its pixels")
                        .clone_into(kept);
                    copied = copied.saturating_add(1);
                }
            }
        }
        assert_eq!(self.0.len(), window.frame_count(), "every picture is known");
        for (at, kept) in self.0.iter().enumerate() {
            assert!(
                kept == window.frame_pixels(at).expect("its pixels"),
                "picture {at} is the page as it is"
            );
        }
        copied
    }
}

#[test]
fn every_kind_of_change_reaches_a_caller_that_copies_only_what_is_new() {
    let directory = std::env::temp_dir().join(format!("quorra-kept-{}", std::process::id()));
    let path = changing_pages::written(&directory);
    let mut words = Words::default();
    words
        .set(Policy::RemoteDocuments, Level::Proceed)
        .expect("a level it has");
    let mut window = Window::open(&path, None, words).expect("open");
    window.resize(400, 400, 1.0).expect("resize");
    window.dispatch(changing_pages::the_page_draws_its_fields());
    let mut caller = Caller::default();
    assert!(caller.settle(&mut window) > 0, "page one is handed over");

    for (what, command, pixels) in changing_pages::steps() {
        let before = caller.0.clone();
        digested();
        window.dispatch(command);
        let copied = caller.settle(&mut window);
        let read = digested();
        match pixels {
            Pixels::TheSame => assert_eq!((copied, read), (0, 0), "{what}"),
            Pixels::Others => {
                assert!(copied > 0 && read > 0, "{what}");
                assert!(caller.0 != before, "{what}: the page is another");
            }
        }
    }

    // A resize, at which the page is drawn at another size.
    let before = caller.0.clone();
    window.resize(300, 300, 1.0).expect("resize");
    assert!(caller.settle(&mut window) > 0, "a resize");
    assert!(caller.0 != before, "a resize: the page is another");
    std::fs::remove_dir_all(&directory).expect("the fixture is removed");
}
