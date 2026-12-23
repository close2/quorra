//! What a job asks of its paper, and what a printer says it has: the size and the tray of a
//! `media-col` (PWG 5100.7 section 6.3.1) and `print-scaling` (PWG 5100.13 section 6.2.5).
//!
//! RFC 0009 section 2.8's spool places every page at its own size, so two things decide what
//! comes out of the printer that the document does not: which paper it is put on, and whether the
//! printer scales it to that paper. `auto`, which PWG 5100.13 calls "typically the default",
//! scales a page larger than its paper down. Both are therefore stated in the job, and the
//! printer's own lists are read first, so that a paper it has not got is refused by name before
//! anything is drawn rather than replaced after (ADR 9680).

use std::collections::BTreeMap;

use ipp::attribute::IppAttribute;
use ipp::value::{
    IPP_KEYWORD_LENGTH, IppKeyword, IppKeywordLiteral, IppName, IppNameLiteral, IppValue,
};

use super::SubmissionError;
use crate::spool::PaperLies;

/// The hundredths of a millimetre in a point, which is a seventy-second of an inch.
const PER_POINT: f32 = 2540.0 / 72.0;

/// How far apart, in hundredths of a millimetre, two sides may be and still be one paper's: a
/// millimetre, which is ADR 2919's choice for the same question put to a toolkit.
const SAME: i32 = 100;

/// A paper's size as IPP states it: `x-dimension` and `y-dimension`, in hundredths of a millimetre
/// (PWG 5100.7 section 6.3.1.15).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MediaSize {
    /// `x-dimension`.
    pub x: i32,
    /// `y-dimension`.
    pub y: i32,
}

impl MediaSize {
    /// The paper a sheet `width` by `height` points is, its shorter side across: paper is named by
    /// its portrait size whichever way a page lies on it. `None` for a sheet with no extent.
    #[must_use]
    pub fn of_points(width: f32, height: f32) -> Option<Self> {
        let paper = crate::printing::paper_for_page(width, height);
        let side = |points: f32| {
            #[expect(
                clippy::cast_possible_truncation,
                reason = "rounded first; a conversion past i32's range saturates, and no list of \
                          papers reaches it"
            )]
            let hundredths = (points * PER_POINT).round() as i32;
            (points.is_finite() && hundredths > 0).then_some(hundredths)
        };
        Some(Self {
            x: side(paper.short)?,
            y: side(paper.long)?,
        })
    }

    /// Whether a page of this size lies inside `paper`, both named by their shorter side first.
    #[must_use]
    pub fn fits(self, paper: Self) -> bool {
        self.x <= paper.x.saturating_add(SAME) && self.y <= paper.y.saturating_add(SAME)
    }

    /// Whether this and `other` are one paper.
    #[must_use]
    pub fn same(self, other: Self) -> bool {
        self.fits(other) && other.fits(self)
    }
}

/// One entry of a printer's `media-size-supported` (PWG 5100.7 section 6.9.50): the least and the
/// most each dimension may be, equal for a paper it names and apart for a custom size it takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ListedSize {
    /// `x-dimension`'s least and most.
    pub x: (i32, i32),
    /// `y-dimension`'s least and most.
    pub y: (i32, i32),
}

impl ListedSize {
    /// Whether this is one paper rather than a range of them.
    fn named(self) -> bool {
        self.x.0 == self.x.1 && self.y.0 == self.y.1
    }

    /// `asked` as this entry states it, where the entry takes it either way round.
    fn takes(self, asked: MediaSize) -> Option<MediaSize> {
        let within = |(least, most): (i32, i32), side: i32| {
            (side >= least.saturating_sub(SAME) && side <= most.saturating_add(SAME))
                .then(|| side.min(most).max(least))
        };
        [(asked.x, asked.y), (asked.y, asked.x)]
            .into_iter()
            .find_map(|(x, y)| {
                Some(MediaSize {
                    x: within(self.x, x)?,
                    y: within(self.y, y)?,
                })
            })
    }
}

/// What a printer says of its paper, each list empty where it did not answer: silence is read as
/// no refusal, and what the printer then does with the job is read from its answer to it
/// ([`super::Taken`]).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PaperSupport {
    /// `media-size-supported`.
    pub sizes: Vec<ListedSize>,
    /// `media-col-supported`: which members of a `media-col` it reads.
    pub members: Vec<String>,
    /// `media-source-supported`: its trays.
    pub sources: Vec<String>,
    /// `print-scaling-supported`.
    pub scalings: Vec<String>,
}

/// The attributes [`PaperSupport::read`] reads, which a printer is asked for by name.
pub(super) const ASKED: [&str; 4] = [
    "media-size-supported",
    "media-col-supported",
    "media-source-supported",
    "print-scaling-supported",
];

/// The values of an attribute that may have one or several.
fn each(value: &IppValue) -> &[IppValue] {
    match value {
        IppValue::Array(values) => values,
        one => std::slice::from_ref(one),
    }
}

impl PaperSupport {
    /// Takes one attribute of a printer's answer, where it is one of [`ASKED`].
    pub(super) fn read(&mut self, attribute: &IppAttribute) {
        let values = each(attribute.value());
        let words = || values.iter().map(ToString::to_string);
        match attribute.name().as_str() {
            "media-size-supported" => self.sizes.extend(values.iter().filter_map(listed)),
            "media-col-supported" => self.members.extend(words()),
            "media-source-supported" => self.sources.extend(words()),
            "print-scaling-supported" => self.scalings.extend(words()),
            _ => {}
        }
    }

    /// `asked` as the printer states that paper, `asked` itself where it lists none, and `None`
    /// where it lists its papers and this is not among them. A paper it names is taken before a
    /// range that would hold it, because the named one is what is in a tray.
    #[must_use]
    pub fn size(&self, asked: MediaSize) -> Option<MediaSize> {
        if !self.members.is_empty() && !self.members.iter().any(|member| member == "media-size") {
            return None;
        }
        if self.sizes.is_empty() {
            return Some(asked);
        }
        let taken = |named: bool| {
            self.sizes
                .iter()
                .filter(move |listed| listed.named() == named)
                .find_map(|listed| listed.takes(asked))
        };
        taken(true).or_else(|| taken(false))
    }

    /// The printer's own keyword for the tray a dialogue calls `chosen`, or `None` where it lists
    /// no such tray.
    ///
    /// A dialogue reads a tray's name from the queue's PPD, `Tray1`, and `media-source` spells it
    /// `tray-1` (PWG 5100.7 section 6.3.1.17), so the two are compared by their letters and digits
    /// alone. A value that is not a keyword, a name with a space in it, is not matched: the job
    /// would have to state it in another syntax.
    #[must_use]
    pub fn source(&self, chosen: &str) -> Option<&str> {
        let folded = |name: &str| {
            name.chars()
                .filter(char::is_ascii_alphanumeric)
                .map(|letter| letter.to_ascii_lowercase())
                .collect::<String>()
        };
        let chosen = folded(chosen);
        self.sources
            .iter()
            .map(String::as_str)
            .filter(|listed| {
                listed
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
            })
            .find(|listed| folded(listed) == chosen)
    }

    /// Whether the printer can be asked not to scale a page to its paper: it lists `none`, or
    /// lists nothing.
    #[must_use]
    pub fn keeps_the_size(&self) -> bool {
        self.scalings.is_empty() || self.scalings.iter().any(|scaling| scaling == "none")
    }
}

/// One `media-size-supported` collection, where both its dimensions are ones this reads.
fn listed(value: &IppValue) -> Option<ListedSize> {
    let IppValue::Collection(members) = value else {
        return None;
    };
    let side = |name: &str| match members.get(name)? {
        IppValue::Integer(side) => Some((*side, *side)),
        IppValue::RangeOfInteger { min, max } => Some((*min, *max)),
        _ => None,
    };
    Some(ListedSize {
        x: side("x-dimension")?,
        y: side("y-dimension")?,
    })
}

/// The paper one job asks for. The two halves are independent: a size with no tray leaves the
/// printer to find the tray that holds it, which is what §12.2's `/PickTrayByPDFSize` wants, and
/// a tray with no size takes whatever is in it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct JobPaper {
    /// The paper's size, as the printer states it ([`PaperSupport::size`]).
    pub size: Option<MediaSize>,
    /// The tray, by the printer's keyword ([`PaperSupport::source`]).
    pub source: Option<String>,
}

impl JobPaper {
    /// Which way the paper lies as the printer states it: `x-dimension` is its bottom edge and
    /// `y-dimension` its left one (PWG 5100.7 sections 6.3.1.15.1 and 6.3.1.15.2). Paper is stated
    /// upright, and a label wider than it is high is what lies across.
    #[must_use]
    pub fn lies(&self) -> PaperLies {
        match self.size {
            Some(size) if size.x > size.y => PaperLies::Across,
            _ => PaperLies::Upright,
        }
    }

    /// The `media-col` a job carries for this paper, or none where nothing is asked of it.
    ///
    /// # Errors
    ///
    /// [`SubmissionError::TooLong`] for a tray whose name no keyword holds.
    pub(super) fn attribute(&self) -> Result<Option<IppAttribute>, SubmissionError> {
        const MEDIA_COL: IppNameLiteral = IppNameLiteral::const_new("media-col");
        const SIZE: IppNameLiteral = IppNameLiteral::const_new("media-size");
        const X: IppNameLiteral = IppNameLiteral::const_new("x-dimension");
        const Y: IppNameLiteral = IppNameLiteral::const_new("y-dimension");
        const SOURCE: IppNameLiteral = IppNameLiteral::const_new("media-source");
        let mut members: BTreeMap<IppName, IppValue> = BTreeMap::new();
        if let Some(MediaSize { x, y }) = self.size {
            members.insert(
                SIZE.into(),
                IppValue::Collection(BTreeMap::from([
                    (X.into(), IppValue::Integer(x)),
                    (Y.into(), IppValue::Integer(y)),
                ])),
            );
        }
        if let Some(source) = &self.source {
            let keyword =
                IppKeyword::new(source.as_str()).map_err(|_| SubmissionError::TooLong {
                    attribute: "media-source",
                    octets: source.len(),
                    most: IPP_KEYWORD_LENGTH,
                })?;
            members.insert(SOURCE.into(), IppValue::Keyword(keyword));
        }
        Ok((!members.is_empty())
            .then(|| IppAttribute::new(MEDIA_COL, IppValue::Collection(members))))
    }
}

/// PWG 5100.13 section 6.2.5's `print-scaling` `none`: "Do not scale the Document to fit the
/// requested media size."
pub(super) fn at_its_own_size() -> IppAttribute {
    const PRINT_SCALING: IppNameLiteral = IppNameLiteral::const_new("print-scaling");
    const NONE: IppKeywordLiteral = IppKeywordLiteral::const_new("none");
    IppAttribute::new(PRINT_SCALING, IppValue::Keyword(NONE.into()))
}
