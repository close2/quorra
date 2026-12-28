//! How much processor time a print worker may use (ADR 10610).
//!
//! A document can hold a loop no other limit ends: it takes no memory, sends no message and starts
//! no process. So a worker is given a budget of processor time, which its job object counts in user
//! mode over all its threads together; time spent waiting for a person at the dialog is none.
//!
//! **The budget grows with the job.** One number for every job is either too small for a long
//! document or no bound on a short one. So a worker starts with [`TO_START`], and is given more
//! before each page it reads: [`EACH_PAGE`], and [`EACH_MEGAPIXEL`] for what the page's raster would
//! hold at the job's resolution. The worker says when it begins a page, so a worker a document has
//! taken over can ask for more than its pages are worth, and [`AT_MOST`] is what it can reach.
//!
//! **The four figures are choices.** No page was measured on Windows. Each is meant to be far past
//! what a page costs, because a budget that ends an honest print is worse than one that ends a loop
//! some minutes later; a person whose job needs more, or who wants a stricter one, states it.

use std::time::Duration;

/// What a worker starts with: opening the document, and everything that is not one page's.
pub const TO_START: Duration = Duration::from_mins(10);

/// What each page adds, whatever its size: its content read and interpreted, and written.
pub const EACH_PAGE: Duration = Duration::from_secs(30);

/// What each million pixels of a page's raster at the job's resolution add: an A4 page is about
/// nine at 300 dpi and thirty-five at 600.
pub const EACH_MEGAPIXEL: Duration = Duration::from_secs(4);

/// The most a budget grows to: a day of processor time.
pub const AT_MOST: Duration = Duration::from_hours(24);

/// The most megapixels one page is counted at; the budget is past [`AT_MOST`] long before.
const MOST_MEGAPIXELS: f64 = 100_000.0;

/// A worker's budget of processor time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProcessorTime {
    allowed: Duration,
    grows: bool,
}

impl ProcessorTime {
    /// The budget a person stated, which no page moves; or, where they stated none, the one that
    /// grows with the job.
    #[must_use]
    pub fn of(stated: Option<Duration>) -> Self {
        Self {
            allowed: stated.unwrap_or(TO_START),
            grows: stated.is_none(),
        }
    }

    /// A budget that grows with the job as the default one does, from `start` and not from
    /// [`TO_START`]: what shows in seconds that a worker given more is held to more.
    #[must_use]
    pub fn growing_from(start: Duration) -> Self {
        Self {
            allowed: start,
            grows: true,
        }
    }

    /// What the worker may use in all, from its start.
    #[must_use]
    pub fn allowed(&self) -> Duration {
        self.allowed
    }

    /// The budget once a page of `megapixels` is begun.
    #[must_use]
    pub fn with_page(self, megapixels: f64) -> Self {
        if !self.grows {
            return self;
        }
        // A number that is none adds the page's fixed part alone.
        let megapixels = if megapixels.is_finite() {
            megapixels.clamp(0.0, MOST_MEGAPIXELS)
        } else {
            0.0
        };
        let page = EACH_PAGE.saturating_add(EACH_MEGAPIXEL.mul_f64(megapixels));
        Self {
            allowed: self.allowed.saturating_add(page).min(AT_MOST),
            ..self
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ADR 10610: a job of 300 A4 pages at 600 dpi has hours where one page has minutes, and no
    /// count a worker states takes it past the most.
    #[test]
    fn a_budget_grows_with_the_pages_and_their_pixels_up_to_the_most() {
        let after = |pages: usize, megapixels: f64| {
            (0..pages)
                .fold(ProcessorTime::of(None), |time, _| {
                    time.with_page(megapixels)
                })
                .allowed()
        };
        assert_eq!(after(0, 0.0), TO_START);
        assert_eq!(after(1, 35.0), Duration::from_secs(600 + 30 + 140));
        assert_eq!(after(300, 35.0), Duration::from_mins(10 + 300 * 170 / 60));
        assert_eq!(after(1, 0.0), after(1, f64::NAN));
        assert_eq!(after(1, -5.0), after(1, 0.0));
        for megapixels in [1.0, f64::MAX] {
            assert_eq!(after(100_000, megapixels), AT_MOST);
        }
    }

    #[test]
    fn a_stated_budget_is_the_whole_budget() {
        let stated = Duration::from_secs(7);
        assert_eq!(
            ProcessorTime::of(Some(stated)).with_page(35.0).allowed(),
            stated
        );
    }
}
