//! Where each of a silent job's settings comes from: RFC 0017 section 4.3's order.
//!
//! "The settings come from options, else from Table 147, else from the queue's `DEVMODE`." The
//! first two are written into the job's print ticket. The third is the ticket's silence: a Print
//! Schema ticket is a delta merged over a base (`PTMergeAndValidatePrintTicket` "\[m]erges two print
//! tickets and returns a valid, viable print ticket"), and a job's base is its queue's defaults, so
//! a setting neither the reader nor the document states is left out of the ticket rather than
//! copied from the `DEVMODE`. [`crate::queue_defaults`] reads that `DEVMODE` for the job's report,
//! so the report says what the queue holds for each setting it decides. One of the queue's settings
//! is written back into the ticket: how its paper lies, because the job's pages are placed on a
//! sheet lying that way before anything is sent, and the device must print the sheet they were
//! placed on (ADR 9669). That the spooler merges a
//! Print Document Package job's ticket this way is a reading of Microsoft's documentation, and the
//! owner's Windows machine is where a real queue confirms it (RFC 0017 section 4.5).

/// Which of RFC 0017 section 4.3's three sources a setting was taken from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// The reader's option on the command line.
    Option,
    /// The document's Table 147 entry.
    Document,
    /// Neither: the queue's `DEVMODE` decides.
    Queue,
    /// The print dialog's answer, which outranks the other three under `--choose` (ADR 4541).
    Dialog,
}

impl Source {
    /// The word the job's report uses.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::Option => "option",
            Self::Document => "Table 147",
            Self::Queue => "the queue's DEVMODE",
            Self::Dialog => "the dialog",
        }
    }
}

/// One setting and where it came from; `value` is `None` exactly where `from` is the queue.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Chosen<T> {
    /// What the ticket states, if anything.
    pub value: Option<T>,
    /// Where it came from.
    pub from: Source,
}

/// The reader's option, else the document's entry, else the queue's.
#[must_use]
pub fn choose<T>(option: Option<T>, document: Option<T>) -> Chosen<T> {
    match (option, document) {
        (Some(value), _) => Chosen {
            value: Some(value),
            from: Source::Option,
        },
        (None, Some(value)) => Chosen {
            value: Some(value),
            from: Source::Document,
        },
        (None, None) => Chosen {
            value: None,
            from: Source::Queue,
        },
    }
}

/// Under `--choose`, what the dialog answered for a setting, with what it was offered: the
/// dialog's `DEVMODE` wins whatever it was offered (ADR 4541), and where it states nothing the
/// setting is the queue's as the dialog left it.
#[must_use]
pub fn answered<T>(answer: Option<T>) -> Chosen<T> {
    Chosen {
        from: if answer.is_some() {
            Source::Dialog
        } else {
            Source::Queue
        },
        value: answer,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_dialogs_answer_is_the_setting_wherever_it_states_one() {
        assert_eq!(
            answered(Some(4)),
            Chosen {
                value: Some(4),
                from: Source::Dialog
            }
        );
        assert_eq!(
            answered::<u32>(None),
            Chosen {
                value: None,
                from: Source::Queue
            }
        );
    }

    #[test]
    fn an_option_outranks_table_147_which_outranks_the_queue() {
        assert_eq!(
            choose(Some(2), Some(3)),
            Chosen {
                value: Some(2),
                from: Source::Option
            }
        );
        assert_eq!(
            choose(None, Some(3)),
            Chosen {
                value: Some(3),
                from: Source::Document
            }
        );
        assert_eq!(
            choose::<u32>(None, None),
            Chosen {
                value: None,
                from: Source::Queue
            }
        );
    }
}
