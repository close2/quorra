//! The paper a press's job is put on: the dialogue's, or its pages' own (ADR 9680).
//!
//! A job on this route states one paper for all its pages, and places every page on it at its own
//! size ([`crate::print_submission::JobTemplate::own_size`]). So a window that has a dialogue asks
//! [`PressRoute::paper`] before the job begins, and where the printer or the pages cannot be
//! served that way the job goes through the dialogue, as every other choice this route cannot
//! carry sends it there (ADR 8958). A window with no other way to print lets the job ask for its
//! pages' own paper once they are all in ([`of_the_pages`]).

use pdf_render::Size;

use crate::print_submission::{Accepts, JobPaper, MediaSize};

use super::PressRoute;

/// Which paper a dialogue settled on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Paper {
    /// Each page's own: the dialogue's box for §12.2's `/PickTrayByPDFSize` is checked
    /// (`crate::printing::TRAY_BY_PAGE_SIZE`).
    PageSize,
    /// The paper the dialogue shows, its sides in points.
    Chosen {
        /// One side.
        width: f32,
        /// The other.
        height: f32,
    },
}

/// Why a job's paper cannot be asked of its printer on this route.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Unpapered {
    /// `print-scaling-supported` lacks `none`.
    #[error(
        "this printer scales every page to its paper, and the press's route prints each at its own \
         size"
    )]
    Scaled,
    /// `media-source-supported` lacks the tray.
    #[error("this printer does not list the paper tray chosen among those a job can ask it for")]
    Tray,
    /// Each page is to go on paper of its own size, and they have more than one between them.
    #[error("its pages are of several sizes, and the press's route asks for one paper a job")]
    SeveralSizes,
    /// A page is larger than the paper chosen, so at its own size it would be cut.
    #[error("a page is larger than the paper chosen, and the press's route would cut it")]
    Cut,
    /// `media-size-supported` lacks the paper.
    #[error("this printer does not list paper of the size the job needs")]
    Unlisted,
}

impl PressRoute {
    /// What a job on this route asks of its paper, where `paper` and the tray `source` are what a
    /// dialogue settled on, and `sizes` its pages' print extents.
    ///
    /// `source` is the dialogue's name for the tray, and none or `auto` is the printer's own
    /// choice, which is asked for by saying nothing. A page with no size is not judged here: it is
    /// refused by name when it is asked for.
    ///
    /// # Errors
    ///
    /// [`Unpapered`], where the dialogue's own path carries what this one cannot.
    pub fn paper(
        &self,
        paper: Paper,
        source: Option<&str>,
        sizes: impl IntoIterator<Item = Size>,
    ) -> Result<JobPaper, Unpapered> {
        let lists = &self.accepts.paper;
        if !lists.keeps_the_size() {
            return Err(Unpapered::Scaled);
        }
        let source = match source {
            Some(source) if !source.is_empty() && !source.eq_ignore_ascii_case("auto") => {
                let listed = lists.source(source).ok_or(Unpapered::Tray)?;
                Some(listed.to_owned())
            }
            _ => None,
        };
        let mut pages = sizes
            .into_iter()
            .filter_map(|size| MediaSize::of_points(size.width, size.height));
        let size = match paper {
            Paper::PageSize => one_size(pages)?,
            Paper::Chosen { width, height } => {
                let chosen = MediaSize::of_points(width, height);
                if let Some(chosen) = chosen
                    && !pages.all(|page| page.fits(chosen))
                {
                    return Err(Unpapered::Cut);
                }
                chosen
            }
        };
        Ok(JobPaper {
            size: size.map(|size| listed(&self.accepts, size)).transpose()?,
            source,
        })
    }
}

impl PressRoute {
    /// The paper a job of pages of these `sizes` asks of this printer in a window with no
    /// dialogue: the pages' own.
    ///
    /// # Errors
    ///
    /// The sentence a person is owed before such a job is sent, where no paper can be asked for: a
    /// page may then be cut, and this window has nowhere else to send it (ADR 9680).
    pub fn pages_paper(&self, sizes: impl IntoIterator<Item = Size>) -> Result<JobPaper, String> {
        self.paper(Paper::PageSize, None, sizes)
            .map_err(|why| not_asked(&self.queue, why))
    }
}

/// What a job on `queue` that asks for no paper, for the reason `why`, comes out as.
pub(super) fn not_asked(queue: &str, why: Unpapered) -> String {
    format!(
        "no paper is asked of {queue}: {why}; each page prints at its own size on the paper the \
         printer is set to, and what does not fit it is cut"
    )
}

/// The paper of a job whose window settled none: its pages' own, from the extents `sizes` they
/// were spooled at, in points.
///
/// # Errors
///
/// [`Unpapered::SeveralSizes`] and [`Unpapered::Unlisted`], where the job goes without asking for
/// paper and says so.
pub(super) fn of_the_pages(accepts: &Accepts, sizes: &[(f32, f32)]) -> Result<JobPaper, Unpapered> {
    let pages = sizes
        .iter()
        .filter_map(|&(width, height)| MediaSize::of_points(width, height));
    Ok(JobPaper {
        size: one_size(pages)?
            .map(|size| listed(accepts, size))
            .transpose()?,
        source: None,
    })
}

/// The one size `pages` have between them, or none where there is no page.
fn one_size(pages: impl IntoIterator<Item = MediaSize>) -> Result<Option<MediaSize>, Unpapered> {
    let mut pages = pages.into_iter();
    let Some(first) = pages.next() else {
        return Ok(None);
    };
    if pages.all(|page| page.same(first)) {
        Ok(Some(first))
    } else {
        Err(Unpapered::SeveralSizes)
    }
}

/// `size` as the printer states it.
fn listed(accepts: &Accepts, size: MediaSize) -> Result<MediaSize, Unpapered> {
    accepts.paper.size(size).ok_or(Unpapered::Unlisted)
}
