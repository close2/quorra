//! What a person chose in a toolkit's print dialogue under the print system's own names: the
//! output bin, the paper's type, the quality, the cover sheets, the time a job is held until, and
//! whatever else the queue offers (ADR 9932).
//!
//! A toolkit's dialogue reads these from the queue and hands each back to it as an option, a name
//! and a value, which CUPS takes in a job's attributes under that same name. The press's route goes
//! to the same queue, so it hands them back the same way and reads none of them: what
//! `OutputBin` `Rear` means is between the queue and the person who chose it there.

use ipp::attribute::IppAttribute;
use ipp::value::{IPP_KEYWORD_LENGTH, IPP_NAME_LENGTH, IppKeyword, IppName, IppValue};

use super::SubmissionError;

/// One option of the print system, by its name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrintOption {
    /// The option's name: an IPP attribute's, or a keyword of the queue's PPD file.
    name: String,
    /// The value, as the dialogue states it.
    value: String,
}

/// The options the press's route states itself, refuses, or has no place for, in lower case.
///
/// The paper, its tray and its scaling are the job's `media-col` and `print-scaling` (ADR 9680);
/// the copies and the sides are its own attributes; the pages, their order and how many go on a
/// side are the spool's, which is written with them already carried out, so the print system would
/// choose among them a second time (ADR 9864). A `landscape` or a margin would turn or move a page
/// the spool has placed. The rest name the document or its owner, which are the request's.
const NOT_CARRIED: [&str; 42] = [
    "pagesize",
    "pageregion",
    "papersize",
    "media",
    "media-col",
    "media-size",
    "inputslot",
    "media-source",
    "manualfeed",
    "fit-to-page",
    "fitplot",
    "scaling",
    "natural-scaling",
    "print-scaling",
    "ppi",
    "copies",
    "collate",
    "multiple-document-handling",
    "sides",
    "duplex",
    "page-ranges",
    "page-set",
    "outputorder",
    "reverse",
    "number-up",
    "number-up-layout",
    "page-border",
    "scale",
    "landscape",
    "orientation-requested",
    "mirror",
    "position",
    "page-left",
    "page-right",
    "page-top",
    "page-bottom",
    "raw",
    "document-format",
    "job-name",
    "job-originating-user-name",
    "requesting-user-name",
    "printer-uri",
];

impl PrintOption {
    /// The options among a dialogue's `chosen` names and values that the job carries: every one
    /// but those the route states for itself.
    #[must_use]
    pub fn carried<'a>(chosen: impl IntoIterator<Item = (&'a str, &'a str)>) -> Vec<Self> {
        chosen
            .into_iter()
            .filter(|(name, value)| {
                !name.is_empty()
                    && !value.is_empty()
                    && !NOT_CARRIED
                        .iter()
                        .any(|stated| stated.eq_ignore_ascii_case(name))
            })
            .map(|(name, value)| Self {
                name: name.to_owned(),
                value: value.to_owned(),
            })
            .collect()
    }

    /// The attribute a job carries for this option.
    ///
    /// RFC 8011 gives four of the names an integer or an `enum` (`job-priority` in section 5.2.1,
    /// `finishings` in 5.2.6, `print-quality` in 5.2.13), and gives `job-sheets` (5.2.3),
    /// `job-hold-until` (5.2.2) and PWG 5100.2's `output-bin` a keyword or a name. A name of a PPD
    /// file is no attribute of either, and goes as a name. A comma parts two cover sheets, the one
    /// before the job and the one after it, as CUPS' own options are written.
    ///
    /// # Errors
    ///
    /// [`SubmissionError::TooLong`] for a name or a value IPP has no room for.
    pub(super) fn attribute(&self) -> Result<IppAttribute, SubmissionError> {
        let too_long = |octets: usize, most: usize| SubmissionError::TooLong {
            attribute: "an option of the print dialogue",
            octets,
            most,
        };
        let name = IppName::new(self.name.as_str())
            .map_err(|_| too_long(self.name.len(), IPP_NAME_LENGTH))?;
        let one = |value: &str| -> Result<IppValue, SubmissionError> {
            let number = value.trim().parse::<i32>();
            match (self.name.as_str(), number) {
                ("job-priority", Ok(number)) => return Ok(IppValue::Integer(number)),
                ("print-quality" | "finishings", Ok(number)) => return Ok(IppValue::Enum(number)),
                _ => {}
            }
            let is_keyword = matches!(
                self.name.as_str(),
                "job-sheets" | "job-hold-until" | "output-bin" | "media-type"
            ) && value.bytes().all(|byte| {
                byte.is_ascii_lowercase()
                    || byte.is_ascii_digit()
                    || matches!(byte, b'-' | b'_' | b'.')
            });
            if is_keyword {
                IppKeyword::new(value)
                    .map(IppValue::Keyword)
                    .map_err(|_| too_long(value.len(), IPP_KEYWORD_LENGTH))
            } else {
                IppName::new(value)
                    .map(IppValue::NameWithoutLanguage)
                    .map_err(|_| too_long(value.len(), IPP_NAME_LENGTH))
            }
        };
        let value = if matches!(self.name.as_str(), "job-sheets" | "finishings") {
            let mut values = self
                .value
                .split(',')
                .map(one)
                .collect::<Result<Vec<_>, _>>()?;
            if values.len() == 1 {
                // The one value just counted.
                values.remove(0)
            } else {
                IppValue::Array(values)
            }
        } else {
            one(&self.value)?
        };
        Ok(IppAttribute::new(name, value))
    }
}
