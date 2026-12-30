//! A document's report by what it is about, for a window that shows one thing at a time.
//!
//! [`crate::Event::Reported`] carries the report as sentences in a row, which is what a terminal prints.
//! A person looks for one thing: this signature, this form. [`crate::Viewer::report`] answers the same
//! sentences in the same order, cut where one thing ends and the next begins, with the facts a window
//! words a short answer from (ADR 11307).

use std::ops::Range;

use crate::signed::SignedBy;

/// What some of a report's sentences are about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Topic {
    /// How the file was read where it is damaged (ISO 32000-2 §7.5.4, §7.5.8).
    Damage,
    /// What the permissions it states are worth (§7.6.4.4).
    Permissions,
    /// The order of its pages, where it states none (§7.7.3).
    PageOrder,
    /// What it asks of a program: a newer version, a requirement (Annex I, §12.11).
    Asks,
    /// Files it carries or belongs together with (§7.11.4, §14.13).
    Files,
    /// Its form of the kind called XFA (Annex K).
    Form,
    /// How its parts are named for a screen reader (§14.8).
    Structure,
    /// One signature.
    Signature {
        /// Who made it, what it is and how it stands.
        by: SignedBy,
        /// Whose word it is.
        word: Word,
    },
    /// Fields for a signature that nobody has signed (§12.7.5.5).
    PlacesToSign {
        /// How many.
        count: usize,
    },
    /// What is said once for all the signatures.
    AllSignatures {
        /// Whether an authority to believe was named for this reading, so that who signed was asked.
        authority_named: bool,
    },
}

/// Whose word a signature is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Word {
    /// Somebody's, about the document (§12.8.1).
    Signer,
    /// An authority's, about when the document existed (§12.8.5).
    TimeStamp,
    /// That of whoever grants a program more rights in the file (§12.8.2.3).
    Rights,
}

/// Some of a report's sentences, and what they are about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Told {
    /// What they are about.
    pub topic: Topic,
    /// The sentences, as [`crate::Event::Reported`] has them.
    pub notes: Vec<String>,
}

/// Where each topic of a report begins.
#[derive(Debug, Default)]
pub(crate) struct Topics(Vec<(usize, Topic)>);

impl Topics {
    /// The sentences from `at` on are about `topic`, up to where the next topic begins.
    pub(crate) fn begin(&mut self, at: usize, topic: Topic) {
        self.0.push((at, topic));
    }

    /// The sentences from `at` on are said once for all the signatures.
    pub(crate) fn all_signatures(&mut self, at: usize, authority_named: bool) {
        self.begin(at, Topic::AllSignatures { authority_named });
    }

    /// `notes` cut into the topics, those with nothing to say left out.
    pub(crate) fn cut(&self, notes: &[String]) -> Vec<Told> {
        let ends = self
            .0
            .iter()
            .skip(1)
            .map(|(at, _)| *at)
            .chain([notes.len()]);
        self.0
            .iter()
            .zip(ends)
            .filter_map(|((from, topic), to)| {
                let said = notes.get(Range {
                    start: *from,
                    end: to,
                })?;
                (!said.is_empty()).then(|| Told {
                    topic: topic.clone(),
                    notes: said.to_vec(),
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::{Told, Topic, Topics};

    /// Every sentence is in one topic, in its order, and a topic nothing was said of is not there.
    #[test]
    fn a_report_is_cut_where_a_topic_begins() {
        let mut topics = Topics::default();
        topics.begin(0, Topic::Damage);
        topics.begin(2, Topic::Files);
        topics.begin(2, Topic::Form);
        let notes = ["one", "two", "three"].map(str::to_owned);
        assert_eq!(
            topics.cut(&notes),
            [
                Told {
                    topic: Topic::Damage,
                    notes: vec!["one".to_owned(), "two".to_owned()],
                },
                Told {
                    topic: Topic::Form,
                    notes: vec!["three".to_owned()],
                },
            ]
        );
    }
}
