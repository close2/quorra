//! `optimize --report=facts` — what a window is told of a weighing and of a smaller file, a line for
//! each thing (ADR 11585).
//!
//! The window that asks runs the rewrite in `quorra-transform-worker` and has no words of the worker's
//! to show: it draws bars and writes its own sentences, for which it needs numbers. The JSON report has
//! them, and to read it a window would carry a JSON reader for a dozen numbers. So they are written as
//! words between tabs, and read back here, beside where they are written.
//!
//! What the document itself wrote, the name of a font or of an attached file, is always the last word
//! of its line and holds no control character, so it can end neither its word nor its line.

use super::at_most::Tried;
use crate::weigh::{Share, Weighed, Weighing};
use crate::{Listed, Origin, Refusal, Report};

/// One thing that is told.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fact {
    /// How many bytes the file is.
    File(usize),
    /// How many bytes one share of it takes.
    Share {
        /// Which.
        share: Share,
        /// How many bytes.
        bytes: usize,
        /// How many streams it is.
        count: usize,
    },
    /// One of the largest of a share.
    Largest {
        /// Which share.
        share: Share,
        /// The thing.
        one: Weighed,
    },
    /// How many bytes are in none of the shares.
    Rest(usize),
    /// That the painting of a page takes so much that drawing it may be worth it.
    MayBeHeavy,
    /// A page whose painting is what is large.
    Heavy {
        /// The page, counted from 1.
        page: usize,
        /// How many instructions it is painted with.
        instructions: usize,
        /// How many bytes its painting takes.
        before: usize,
        /// How many it takes drawn, where a picture was made of it.
        after: Option<usize>,
        /// Why it stays as it is; `None` for a page that was drawn.
        stays: Option<String>,
    },
    /// A page whose paths keep their own numbers.
    Keeps {
        /// The page, counted from 1.
        page: usize,
        /// Why.
        why: String,
    },
    /// With what lost the file came to be at most as large as was asked.
    Taken(Tried),
    /// The way that comes nearest, where none is as small as was asked.
    Nearest(Tried),
}

impl Fact {
    /// What a report has to tell a window.
    #[must_use]
    pub fn of(report: &Report) -> Vec<Self> {
        let mut facts = Vec::new();
        for listed in &report.listed {
            if let Listed::Weighing(weighing) = listed {
                facts.extend(of_a_weighing(weighing));
            }
        }
        for output in &report.outputs {
            let Origin::Optimized {
                heavy,
                paths,
                tried,
                ..
            } = &output.origin
            else {
                continue;
            };
            facts.extend(heavy.iter().map(|page| Self::Heavy {
                page: page.page,
                instructions: page.instructions,
                before: page.before,
                after: page.after,
                stays: page.outcome.as_ref().err().cloned(),
            }));
            let kept = paths.iter().flat_map(|paths| &paths.kept);
            facts.extend(kept.map(|kept| Self::Keeps {
                page: kept.page,
                why: kept.why.clone(),
            }));
            facts.extend(tried.last().cloned().map(Self::Taken));
        }
        facts
    }

    /// What a refusal has to tell one besides its sentence.
    #[must_use]
    pub fn of_a_refusal(refusal: &Refusal) -> Option<Self> {
        let Refusal::NoneFits { tried, .. } = refusal else {
            return None;
        };
        tried
            .iter()
            .min_by_key(|one| one.bytes)
            .cloned()
            .map(Self::Nearest)
    }

    /// Its line, without the line's end.
    #[must_use]
    pub fn line(&self) -> String {
        let optional = |number: Option<usize>| number.map_or("-".to_owned(), |n| n.to_string());
        let tried = |word: &str, one: &Tried| {
            let paths = if one.paths { "shorten" } else { "-" };
            let images = one.setting.as_deref().unwrap_or("-");
            format!("{word}\t{}\t{paths}\t{images}", one.bytes)
        };
        match self {
            Self::File(bytes) => format!("file\t{bytes}"),
            Self::Share {
                share,
                bytes,
                count,
            } => format!("share\t{}\t{bytes}\t{count}", share.key()),
            Self::Largest { share, one } => format!(
                "largest\t{}\t{}\t{}\t{}\t{}",
                share.key(),
                one.object,
                one.bytes,
                optional(one.page),
                last(&one.what)
            ),
            Self::Rest(bytes) => format!("rest\t{bytes}"),
            Self::MayBeHeavy => "may be heavy\t".to_owned(),
            Self::Heavy {
                page,
                instructions,
                before,
                after,
                stays,
            } => {
                let (word, why) = stays
                    .as_deref()
                    .map_or(("drawn", String::new()), |why| ("stays", last(why)));
                format!(
                    "heavy\t{page}\t{instructions}\t{before}\t{}\t{word}\t{why}",
                    optional(*after)
                )
            }
            Self::Keeps { page, why } => format!("keeps\t{page}\t{}", last(why)),
            Self::Taken(one) => tried("taken", one),
            Self::Nearest(one) => tried("nearest", one),
        }
    }

    /// Reads a line back; `None` for one that is no fact.
    #[must_use]
    pub fn read(line: &str) -> Option<Self> {
        let (word, rest) = line.split_once('\t')?;
        let share = |key: &str| Share::ALL.into_iter().find(|share| share.key() == key);
        let optional = |word: &str| match word {
            "-" => Some(None),
            number => number.parse().ok().map(Some),
        };
        let words = |many: usize| rest.splitn(many, '\t').collect::<Vec<_>>();
        let tried = || {
            let [bytes, paths, images] = words(3)[..] else {
                return None;
            };
            Some(Tried {
                paths: paths == "shorten",
                setting: (images != "-").then(|| images.to_owned()),
                bytes: bytes.parse().ok()?,
            })
        };
        Some(match word {
            "file" => Self::File(rest.parse().ok()?),
            "rest" => Self::Rest(rest.parse().ok()?),
            "may be heavy" => Self::MayBeHeavy,
            "taken" => Self::Taken(tried()?),
            "nearest" => Self::Nearest(tried()?),
            "share" => {
                let [key, bytes, count] = words(3)[..] else {
                    return None;
                };
                Self::Share {
                    share: share(key)?,
                    bytes: bytes.parse().ok()?,
                    count: count.parse().ok()?,
                }
            }
            "largest" => {
                let [key, object, bytes, page, what] = words(5)[..] else {
                    return None;
                };
                Self::Largest {
                    share: share(key)?,
                    one: Weighed {
                        object: object.parse().ok()?,
                        bytes: bytes.parse().ok()?,
                        page: optional(page)?,
                        what: what.to_owned(),
                    },
                }
            }
            "heavy" => {
                let [page, instructions, before, after, word, why] = words(6)[..] else {
                    return None;
                };
                Self::Heavy {
                    page: page.parse().ok()?,
                    instructions: instructions.parse().ok()?,
                    before: before.parse().ok()?,
                    after: optional(after)?,
                    stays: (word == "stays").then(|| why.to_owned()),
                }
            }
            "keeps" => {
                let (page, why) = rest.split_once('\t')?;
                Self::Keeps {
                    page: page.parse().ok()?,
                    why: why.to_owned(),
                }
            }
            _ => return None,
        })
    }
}

/// The shares and the largest of each.
fn of_a_weighing(weighing: &Weighing) -> Vec<Fact> {
    let mut facts = vec![Fact::File(weighing.total)];
    for part in &weighing.parts {
        facts.push(Fact::Share {
            share: part.share,
            bytes: part.bytes,
            count: part.count,
        });
        facts.extend(part.largest.iter().map(|one| Fact::Largest {
            share: part.share,
            one: one.clone(),
        }));
    }
    facts.push(Fact::Rest(weighing.rest));
    facts.extend(weighing.may_be_heavy.then_some(Fact::MayBeHeavy));
    facts
}

/// `words` as the last of a line.
fn last(words: &str) -> String {
    words
        .chars()
        .map(|sign| if sign.is_control() { ' ' } else { sign })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whatever is told is read back as it was, and a document's own words end no word and no line.
    #[test]
    fn what_is_written_is_read_back() {
        let weighed = |page, what: &str| Weighed {
            object: 7,
            bytes: 12,
            page,
            what: what.to_owned(),
        };
        let tried = |paths, setting: Option<&str>| Tried {
            paths,
            setting: setting.map(str::to_owned),
            bytes: 9,
        };
        let facts = [
            Fact::File(3),
            Fact::Rest(0),
            Fact::MayBeHeavy,
            Fact::Share {
                share: Share::Attached,
                bytes: 4,
                count: 1,
            },
            Fact::Largest {
                share: Share::Pictures,
                one: weighed(Some(3), "10 x 20 dots"),
            },
            Fact::Largest {
                share: Share::Fonts,
                one: weighed(None, ""),
            },
            Fact::Heavy {
                page: 7,
                instructions: 1_700_000,
                before: 8,
                after: Some(1),
                stays: None,
            },
            Fact::Heavy {
                page: 8,
                instructions: 2,
                before: 8,
                after: None,
                stays: Some("it has a spot colour".to_owned()),
            },
            Fact::Keeps {
                page: 2,
                why: "3 dots differ".to_owned(),
            },
            Fact::Taken(tried(true, Some("downsample=150,quality=80"))),
            Fact::Nearest(tried(false, None)),
        ];
        for fact in facts {
            assert_eq!(Fact::read(&fact.line()), Some(fact.clone()), "{fact:?}");
        }
        let hostile = Fact::Largest {
            share: Share::Attached,
            one: weighed(None, "a\tb\nrest\t0\u{1b}[2J"),
        };
        assert_eq!(hostile.line().lines().count(), 1);
        assert_eq!(
            Fact::read(&hostile.line()),
            Some(Fact::Largest {
                share: Share::Attached,
                one: weighed(None, "a b rest 0 [2J"),
            })
        );
        for no_fact in ["", "file", "file\tmany", "share\tink\t1\t1", "other\t1"] {
            assert_eq!(Fact::read(no_fact), None, "{no_fact}");
        }
    }
}
