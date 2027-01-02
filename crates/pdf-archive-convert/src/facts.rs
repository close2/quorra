//! `archive --report=facts` — what a window is told of a conversion, a line for each thing (ADR 11666).
//!
//! The window that asks runs the conversion in `quorra-transform-worker` and shows a person two things of
//! it: what the archive lost, each loss with how often and on which pages, or what stands in the way, with
//! the answers that place admits. The conversion's own report says both to an operator, requirement by
//! requirement. So they are written here as words between tabs and read back here, beside where they are
//! written, as `pdf_transform::smaller::facts` does it for the other dialogue (ADR 11585).
//!
//! An answer is a step of a configuration (`Answer::step`), and [`with_answers`] puts the answers a
//! person gave into the text of the profile they chose. No answer is a mitigation of its own: each is one
//! `--remedy-sites` lists, and is read by the one reader of configurations before it is offered.

mod in_short;
mod placed;
mod seen;

use std::collections::{BTreeMap, BTreeSet};

use pdf_archive::{Level, Target};
use pdf_syntax::{Document, Object, ObjectId};

use crate::config::{Configuration, Site, sites};
use crate::{Conversion, Decided, Decision, Loss, Losses};

pub use in_short::InShort;
use placed::Placed;
pub use seen::{announced_pages, is_announced};

/// The most pages one line names. A person goes to the first of them; the count says how many there are.
pub const MOST_PAGES: usize = 64;

/// The losses a key of `[profile]` takes rather than a site, and which a person may be asked about.
const BY_THE_PROFILE: [Loss; 9] = [
    Loss::RecoveredStructure,
    Loss::PageNotHeld,
    Loss::TaggingOfPreservedMarks,
    Loss::UnmappedStructureType,
    Loss::ProgramRedrawn,
    Loss::PictureIncomplete,
    Loss::DocumentAsImages,
    Loss::AssociatedFileRelationship,
    Loss::LaterConstruct,
];

/// What a person can answer where the conversion stops.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    /// Take these losses at the site.
    Lose(Losses),
    /// Keep what may not stay as a page at the end of the document.
    PageAtTheEnd,
    /// Keep each page that holds the fault as a picture of itself.
    PictureOfThePage,
    /// Keep the whole document as pictures of its pages, which no site answers.
    PicturesOfAllPages,
}

/// One thing that is told.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fact {
    /// The archive lost this.
    Lost {
        /// What.
        loss: Loss,
        /// How often, at least once.
        count: usize,
        /// The pages it is on, counted from 1, the first [`MOST_PAGES`].
        pages: Vec<usize>,
    },
    /// The conversion stopped at this site.
    Stands {
        /// The site, a requirement of the validator's.
        site: String,
        /// At how many places.
        places: usize,
        /// The pages they are on, counted from 1, the first [`MOST_PAGES`].
        pages: Vec<usize>,
        /// The losses that answer it, none where nothing that is lost would.
        losses: Losses,
        /// The requirement and, where the converter has one, its reason, in the words of its report.
        says: String,
    },
    /// An answer a site admits; the empty site is the whole document.
    Admits {
        /// The site.
        site: String,
        /// The answer.
        answer: Answer,
    },
}

impl Fact {
    /// What `conversion` has to tell a window, `wrote` being whether it wrote a file, and `source` the
    /// document it read, where that is there to find the pages in.
    #[must_use]
    pub fn of(conversion: &Conversion, wrote: bool, source: Option<&Document>) -> Vec<Self> {
        let placed = source.map_or_default(Placed::of); // not a repair: no document, no page named.
        if wrote {
            lost(conversion, &placed)
        } else {
            let reached = source.is_none_or(|source| !is_untagged_for(source, conversion.target));
            standing(conversion, &placed, reached)
        }
    }

    /// Its line, without the line's end.
    #[must_use]
    pub fn line(&self) -> String {
        match self {
            Self::Lost { loss, count, pages } => {
                format!("lost\t{}\t{count}\t{}", loss.word(), numbers(pages))
            }
            Self::Stands {
                site,
                places,
                pages,
                losses,
                says,
            } => format!(
                "stands\t{site}\t{places}\t{}\t{}\t{}",
                numbers(pages),
                words(*losses),
                says.replace(char::is_control, " ")
            ),
            Self::Admits { site, answer } => {
                let (kind, losses) = match answer {
                    Answer::Lose(losses) => ("lose", words(*losses)),
                    Answer::PageAtTheEnd => ("page at the end", String::new()),
                    Answer::PictureOfThePage => ("picture of the page", String::new()),
                    Answer::PicturesOfAllPages => ("pictures of all pages", String::new()),
                };
                format!("admits\t{site}\t{kind}\t{losses}")
            }
        }
    }

    /// Reads a line back; `None` for one that is no fact.
    #[must_use]
    pub fn read(line: &str) -> Option<Self> {
        let (word, rest) = line.split_once('\t')?;
        let parts = |many: usize| rest.splitn(many, '\t').collect::<Vec<_>>();
        Some(match word {
            "lost" => {
                let [loss, count, pages] = parts(3)[..] else {
                    return None;
                };
                Self::Lost {
                    loss: Loss::parse(loss)?,
                    count: count.parse().ok()?,
                    pages: numbers_read(pages)?,
                }
            }
            "stands" => {
                let [site, places, pages, losses, says] = parts(5)[..] else {
                    return None;
                };
                Self::Stands {
                    site: site.to_owned(),
                    places: places.parse().ok()?,
                    pages: numbers_read(pages)?,
                    losses: words_read(losses)?,
                    says: says.to_owned(),
                }
            }
            "admits" => {
                let [site, kind, losses] = parts(3)[..] else {
                    return None;
                };
                Self::Admits {
                    site: site.to_owned(),
                    answer: match kind {
                        "lose" => Answer::Lose(words_read(losses)?),
                        "page at the end" => Answer::PageAtTheEnd,
                        "picture of the page" => Answer::PictureOfThePage,
                        "pictures of all pages" => Answer::PicturesOfAllPages,
                        _ => return None,
                    },
                }
            }
            _ => return None,
        })
    }
}

fn numbers(pages: &[usize]) -> String {
    let pages: Vec<String> = pages.iter().map(ToString::to_string).collect();
    pages.join(",")
}

fn numbers_read(text: &str) -> Option<Vec<usize>> {
    text.split(',')
        .filter(|page| !page.is_empty())
        .map(|page| page.parse().ok())
        .collect()
}

fn words(losses: Losses) -> String {
    losses.iter().map(Loss::word).collect::<Vec<_>>().join(",")
}

fn words_read(text: &str) -> Option<Losses> {
    text.split(',')
        .filter(|word| !word.is_empty())
        .try_fold(Losses::default(), |losses, word| {
            Some(losses.with(Loss::parse(word)?))
        })
}

/// What was lost of one kind.
#[derive(Debug, Default)]
struct Taken {
    /// The objects it was lost in, by the numbers the source gives them.
    objects: BTreeSet<ObjectId>,
    /// The most places one requirement's rewrite touched. Several requirements can share one rewrite, so
    /// these are not added up.
    touched: usize,
    /// The pages the report names, counted from 1.
    pages: BTreeSet<usize>,
    /// How often, where the report has a list of them.
    listed: usize,
}

/// Every loss the archive took, in [`Loss::ALL`]'s order.
fn lost(conversion: &Conversion, placed: &Placed) -> Vec<Fact> {
    let mut taken: BTreeMap<Loss, Taken> = conversion
        .losses()
        .iter()
        .map(|loss| (loss, Taken::default()))
        .collect();
    let mut add = |losses: Losses, to: &dyn Fn(&mut Taken)| {
        for loss in losses.iter() {
            to(taken.entry(loss).or_default());
        }
    };
    for decided in &conversion.decided {
        if let Decision::Authorised { losses, .. } = decided.decision {
            add(losses, &|taken| {
                taken.objects.extend(&decided.objects);
                taken.touched = taken.touched.max(decided.changed);
            });
        }
        if let Some(again) = &decided.again
            && let Decision::Authorised { losses, .. } = again.decision
        {
            // Its objects are numbered as the file between the two conversions numbers them.
            add(losses, &|taken| {
                taken.touched = taken.touched.max(again.changed);
            });
        }
    }
    for font in &conversion.substituted {
        add(font.losses, &|taken| {
            taken.listed = taken.listed.saturating_add(1);
        });
    }
    for page in &conversion.photographed {
        let losses = page
            .losses()
            .into_iter()
            .fold(Losses::default(), Losses::with);
        add(losses, &|taken| {
            taken.pages.insert(page.page);
            taken.listed = taken.listed.saturating_add(1);
        });
    }
    if let Some(signatures) = &conversion.signatures
        && let Decision::Authorised { losses, .. } = signatures.decision
    {
        add(losses, &|taken| taken.listed = signatures.each.len());
    }
    let fonts = conversion.redrawn.fonts.len();
    add(Losses::one(Loss::ProgramRedrawn), &|taken| {
        taken.listed = fonts;
    });
    if let Some(pictured) = &conversion.document_as_pictures {
        add(Losses::one(Loss::DocumentAsImages), &|taken| {
            taken.listed = pictured.pages;
        });
    }
    let mut really = conversion.losses();
    // A page kept as a picture for any fault of it counts among those whose text nobody reads too, and is
    // one page to a person.
    if conversion.photographed.iter().all(|page| page.anywhere) {
        really = really.without(Losses::one(Loss::TextAsImage));
    }
    taken
        .into_iter()
        .filter(|(loss, _)| really.contains(*loss))
        .map(|(loss, taken)| {
            let mut pages = placed.pages(taken.objects.iter().copied());
            pages.extend(&taken.pages);
            let counted = match taken.listed {
                0 => taken.objects.len().max(taken.touched),
                listed => listed,
            };
            Fact::Lost {
                loss,
                count: counted.max(1),
                pages: pages.into_iter().take(MOST_PAGES).collect(),
            }
        })
        .collect()
}

/// Every site the conversion stopped at, each with what it admits, and at the end what answers them all.
///
/// `reached` is whether the document has what the target asks of every document and nobody can make up.
fn standing(conversion: &Conversion, placed: &Placed, reached: bool) -> Vec<Fact> {
    let target = conversion.target;
    let sites = sites(target);
    let mut facts = Vec::new();
    for decided in &conversion.decided {
        if decided.decision.proceeds() {
            continue;
        }
        let site = sites
            .iter()
            .find(|site| site.requirement == decided.requirement);
        facts.push(stands(decided, placed));
        for answer in answers(decided, site, target) {
            facts.push(Fact::Admits {
                site: decided.requirement.to_owned(),
                answer,
            });
        }
    }
    let holds_no_file = conversion
        .decided
        .iter()
        .any(|decided| decided.requirement == NO_FILE && !decided.decision.proceeds());
    if !facts.is_empty() && reached && !holds_no_file && target.level() != Some(Level::A) {
        facts.push(Fact::Admits {
            site: String::new(),
            answer: Answer::PicturesOfAllPages,
        });
    }
    facts
}

fn stands(decided: &Decided, placed: &Placed) -> Fact {
    let on = decided.at.iter().filter_map(|place| place.object);
    let mut pages = placed.pages(on);
    let named = decided.at.iter().filter_map(|place| place.page);
    pages.extend(named.map(|page| page.saturating_add(1)));
    let losses = match decided.decision {
        Decision::Unauthorised { losses, .. } => losses,
        _ => Losses::default(),
    };
    let why = match &decided.decision {
        Decision::Refused(because) => format!(": {}", because.sentence()),
        _ => String::new(),
    };
    Fact::Stands {
        site: decided.requirement.to_owned(),
        places: decided.places.max(1),
        pages: pages.into_iter().take(MOST_PAGES).collect(),
        losses,
        says: format!("{}: {}{why}", decided.citation, decided.asks),
    }
}

/// The answers `site` admits to this refusal that need nothing but a yes: no program, and no fact only the
/// person knows. The one that loses least is first.
fn answers(decided: &Decided, site: Option<&Site>, target: Target) -> Vec<Answer> {
    let mut answers = Vec::new();
    if site.is_some_and(|site| site.takes_a_page) {
        answers.push(Answer::PageAtTheEnd);
    }
    match &decided.decision {
        Decision::Unauthorised { losses, .. } => answers.push(Answer::Lose(*losses)),
        // A refusal that only a loss lifts names the loss in its sentence; any other loss of the site's
        // would be given for nothing.
        Decision::Refused(because) => {
            let named = site
                .and_then(|site| site.built_discard)
                .into_iter()
                .flat_map(Losses::iter)
                .filter(|loss| because.sentence().contains(loss.word()))
                .fold(Losses::default(), Losses::with);
            if !named.is_empty() {
                answers.push(Answer::Lose(named));
            }
        }
        _ => {}
    }
    if site.is_some_and(|site| site.photographed) {
        answers.push(Answer::PictureOfThePage);
    }
    answers.retain(|answer| {
        let given = [(decided.requirement.to_owned(), *answer)];
        let text = with_answers("[profile]\nname = \"asked\"\n", "asked", &given);
        Configuration::read(&text, target).is_ok()
    });
    answers
}

/// The row of PDF/A-4f a document without an attached file fails, which no answer gives it.
pub const NO_FILE: &str = "embedded-files/pdfa-4f-carries-embedded-files";

/// Whether `target` asks for a document that is described for reading aloud, and `document` is not: level
/// A, and a catalog without a structure tree (ISO 19005-2 section 6.7.3.3). This converter makes up none.
#[must_use]
pub fn is_untagged_for(document: &Document, target: Target) -> bool {
    target.level() == Some(Level::A)
        && document.catalog().is_ok_and(|catalog| {
            matches!(document.get_key(&catalog, "StructTreeRoot"), Object::Null)
        })
}

impl Answer {
    /// The steps a site's `try` has for it; empty for what the profile says and no site.
    fn step(self) -> Vec<String> {
        match self {
            Self::Lose(losses) => losses
                .iter()
                .filter(|loss| !BY_THE_PROFILE.contains(loss))
                .map(|loss| format!("discard:{}", loss.word()))
                .collect(),
            Self::PageAtTheEnd => vec!["preserve:append".to_owned()],
            Self::PictureOfThePage => vec!["picture:page".to_owned()],
            Self::PicturesOfAllPages => Vec::new(),
        }
    }

    /// The keys of `[profile]` it sets.
    fn keys(self) -> Vec<&'static str> {
        let losses = match self {
            Self::Lose(losses) => losses,
            Self::PicturesOfAllPages => {
                Losses::one(Loss::DocumentAsImages).with(Loss::PictureIncomplete)
            }
            // What a picture or a page at the end costs beside itself is asked where it arises.
            Self::PageAtTheEnd | Self::PictureOfThePage => Losses::default(),
        };
        losses
            .iter()
            .filter(|loss| BY_THE_PROFILE.contains(loss))
            .map(Loss::word)
            .collect()
    }
}

/// What a profile with a person's answers in it says of itself.
const ANSWERED: &str = "Another profile, with the answers somebody gave to what stood in the way of one \
                        document.";

/// The text of the profile `text` with `answers` in the place of what it says at their sites, under the
/// name `name`.
///
/// The answered sites' tables are taken out whole, those for one target or one shape too, and one is
/// written for each at the end; the keys the answers set replace the profile's, and the sentence it says of
/// itself, which the answers may have made untrue, says whose answers it holds. Everything else stays letter
/// for letter, so that a press or a tool the profile names is named as it was.
#[must_use]
pub fn with_answers(text: &str, name: &str, answers: &[(String, Answer)]) -> String {
    let keys: BTreeSet<&str> = answers
        .iter()
        .flat_map(|(_, answer)| answer.keys())
        .collect();
    let mut steps: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    for (site, answer) in answers {
        for step in answer.step() {
            let held = steps.entry(site).or_default();
            if !held.contains(&step) {
                held.push(step);
            }
        }
    }
    let mut out = String::new();
    let (mut left_out, mut in_profile) = (false, false);
    for line in text.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with('[') {
            let header = trimmed.trim_start_matches('[');
            left_out = steps
                .keys()
                .any(|site| header.starts_with(&format!("site.\"{site}\"")));
            in_profile = header.starts_with("profile]");
            if in_profile {
                out.push_str(line);
                out.extend(["\nname = \"", name, "\"\n"]);
                out.extend(["sentence = \"", ANSWERED, "\"\n"]);
                for key in &keys {
                    out.extend([*key, " = \"discard\"\n"]);
                }
                continue;
            }
        }
        let key = trimmed.split('=').next().unwrap_or_default().trim(); // not a repair: a split has a first part.
        if left_out || (in_profile && (["name", "sentence"].contains(&key) || keys.contains(key))) {
            continue;
        }
        out.push_str(line);
        out.push('\n');
    }
    for (site, steps) in steps {
        let steps: Vec<String> = steps.iter().map(|step| format!("\"{step}\"")).collect();
        let steps = steps.join(", ");
        out.extend(["\n[site.\"", site, "\"]\ntry = [", &steps, "]\n"]);
    }
    out
}

#[cfg(test)]
mod tests;
