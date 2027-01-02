//! `archive --show-changes`: the archive held against the document it was made of, page by page as they look
//! (ADRs 11054, 11694).
//!
//! **After the run and beside it.** The archive is written and the run's status is settled before the first
//! page is drawn, and nothing found here changes either. Both files are read by the worker that compares
//! signed versions, whichever process converted them.
//!
//! **On standard error**, where the conversion's own report is: standard output has the listing or the JSON.

use std::path::PathBuf;
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex, PoisonError};

use pdf_archive_convert::Loss;
use pdf_archive_convert::facts::{Fact, is_announced};
use pdf_difference_worker::{Announced, AskedOfTwo, Bounds, LookedAt, One, Two};
use pdf_render::Rect;
use pdf_syntax::{FileBytes, Secret};

/// What is held for the comparison while the run goes on.
#[derive(Debug, Default)]
pub(super) struct Changes {
    /// The document, in the handle it was read by: its name may be the archive's by the end.
    document: Option<FileBytes>,
    password: Option<Secret>,
    lost: Vec<(Loss, Vec<usize>)>,
    written: Arc<Mutex<Vec<PathBuf>>>,
}

impl Changes {
    /// The run reads the document `bytes`.
    pub(super) fn read(&mut self, bytes: &FileBytes) {
        self.document.get_or_insert_with(|| bytes.clone());
    }

    /// Where the names of the files that were written are told.
    pub(super) fn written(&self) -> Arc<Mutex<Vec<PathBuf>>> {
        Arc::clone(&self.written)
    }

    /// The password that opened the document, and the losses as lines of facts.
    pub(super) fn told(&mut self, password: &str, lost: &[String]) {
        self.password = (!password.is_empty()).then(|| Secret::from(password.to_owned()));
        self.lost = lost
            .iter()
            .filter_map(|line| match Fact::read(line)? {
                Fact::Lost { loss, pages, .. } => Some((loss, pages)),
                Fact::Stands { .. } | Fact::Admits { .. } => None,
            })
            .collect();
    }

    /// Compares, and gives `say` each line as it is known. Nothing is said where no file was written.
    pub(super) fn show(self, say: &mut dyn FnMut(&str)) {
        let written = self
            .written
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .last()
            .cloned();
        let Some((document, place)) = self.document.zip(written) else {
            return;
        };
        let archive = match FileBytes::on_disk(&place) {
            Ok(archive) => archive,
            Err(why) => {
                say(&format!(
                    "changes: nothing can be said: {}: {why}",
                    place.display()
                ));
                return;
            }
        };
        let (wake, woken) = channel();
        let mut two = Two::start(
            AskedOfTwo {
                was: One {
                    bytes: document,
                    password: self.password,
                },
                is: One {
                    bytes: archive,
                    password: None,
                },
                announced: Announced::default(),
                bounds: Bounds::default(),
                program: None,
            },
            move || {
                // Nobody waits any more once the last page is said.
                let _ = wake.send(());
            },
        );
        let mut next = 0;
        while !two.is_over() {
            // The thread that would wake this one is gone: what it left is what there is.
            let gone = woken.recv().is_err();
            two.collect();
            while let Some(looked_at) = two.found().get(&next) {
                next = next.saturating_add(1);
                if let Some(line) = line(next, looked_at, &self.lost) {
                    say(&line);
                }
            }
            if gone {
                break;
            }
        }
        for line in sum(&two) {
            say(&line);
        }
    }
}

/// What is said of page `page`, counted from 1; nothing where it looks the same.
fn line(page: usize, looked_at: &LookedAt, lost: &[(Loss, Vec<usize>)]) -> Option<String> {
    let beside = match looked_at {
        LookedAt::Drawn(beside) if looked_at.is_different() => beside,
        LookedAt::Drawn(beside) if beside.unread => {
            return Some(format!(
                "changes: page {page}: looks the same, but for what this program does not draw of it"
            ));
        }
        LookedAt::Drawn(_) => return None,
        LookedAt::Not => {
            return Some(format!(
                "changes: page {page}: could not be drawn, so nothing can be said"
            ));
        }
    };
    let size = |place: &&Rect| place.width() * place.height();
    let largest = (beside.places.iter()).max_by(|a, b| size(a).total_cmp(&size(b)));
    let many = beside.places.len();
    let mut how = largest.map_or_else(String::new, |place| {
        let (many, which) = if many == 1 {
            ("1 place".to_owned(), "")
        } else {
            (format!("{many} places"), "the largest ")
        };
        format!(
            "looks different in {many}, {which}{:.0} by {:.0} points at {:.0}, {:.0}",
            place.width(),
            place.height(),
            place.min.x,
            place.min.y
        )
    });
    if beside.reshaped {
        how.push_str(if how.is_empty() {
            "has another size"
        } else {
            ", and has another size"
        });
    }
    let announced = is_announced(lost.iter().map(|(loss, pages)| (*loss, &pages[..])), page);
    let announced = if announced {
        "a loss above says that it may"
    } else {
        "NOT ANNOUNCED, please report it"
    };
    Some(format!("changes: page {page}: {how}; {announced}"))
}

/// What is said at the end.
fn sum(two: &Two) -> Vec<String> {
    let Some((was, is)) = two.pages() else {
        let why = two.why_ended().unwrap_or("the comparison did not begin");
        return vec![format!("changes: nothing can be said: {why}")];
    };
    let different = two
        .found()
        .values()
        .filter(|looked_at| looked_at.is_different())
        .count();
    let compared = two.found().len();
    let pages = |many: usize| match many {
        1 => "1 page".to_owned(),
        many => format!("{many} pages"),
    };
    let mut lines = vec![format!(
        "changes: {different} of {} {} different",
        pages(compared),
        if different == 1 { "looks" } else { "look" }
    )];
    if let Some(why) = two.why_ended() {
        lines.push(format!(
            "changes: {} not compared: {why}",
            pages(was.min(is).saturating_sub(compared))
        ));
    }
    if is > was {
        lines.push(format!(
            "changes: {} at the end that the document does not have",
            pages(is.saturating_sub(was))
        ));
    }
    if was > is {
        lines.push(format!(
            "changes: {} of the document missing",
            pages(was.saturating_sub(is))
        ));
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::{LookedAt, Loss, line};
    use pdf_difference_worker::Beside;
    use pdf_render::{Point, Rect};

    #[test]
    fn a_page_is_said_with_how_much_of_it_and_whether_a_loss_said_so() {
        let place = |x: f32, wide: f32| {
            Rect::from_corners(Point::new(x, 540.0), Point::new(x + wide, 554.0))
        };
        let drawn = |places, reshaped, unread| {
            LookedAt::Drawn(Beside {
                places,
                unexpected: Vec::new(),
                reshaped,
                unread,
            })
        };
        let lost = [(Loss::SubstituteStretch, vec![12])];
        let two = drawn(vec![place(10.0, 4.0), place(72.0, 120.0)], false, true);
        assert_eq!(
            line(12, &two, &lost).as_deref(),
            Some(
                "changes: page 12: looks different in 2 places, the largest 120 by 14 points at 72, \
                 540; a loss above says that it may"
            )
        );
        assert_eq!(
            line(13, &drawn(Vec::new(), true, false), &lost).as_deref(),
            Some("changes: page 13: has another size; NOT ANNOUNCED, please report it")
        );
        assert_eq!(line(1, &drawn(Vec::new(), false, false), &lost), None);
        assert!(line(1, &drawn(Vec::new(), false, true), &lost).is_some());
        assert!(line(1, &LookedAt::Not, &lost).is_some());
    }
}
