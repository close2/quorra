//! What a person says of the document itself: its title, author, subject and keywords, and what else is
//! known about the file that they take out of it (ISO 32000-2 §14.3.2, §14.3.3; ADR 11314).
//!
//! [`stating::state`] is the writer of both places, for this log as for the command line and the file
//! system's faces. What a reader is shown before a save is read out of the objects that writer makes, so
//! that the panel, the window's title and the file saved cannot say different things.

use std::collections::BTreeMap;

use pdf_syntax::{Dictionary, Document, Object, ObjectId};

use super::ViewState;
use super::writing::Update;
use crate::metadata::Information;
use crate::metadata::stating::{self, InfoEntry, Stated, StatingError, Wanted};
use crate::xmp::{Name, Xmp, XmpError};

/// What a person said of the document in this sitting: for each entry the last thing.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Said {
    /// The entries given a value, or none.
    entries: Vec<InfoEntry>,
    /// The properties of the metadata packet taken out by name.
    taken_out: Vec<Name>,
}

/// What the document says of itself as the log leaves it.
#[derive(Debug, Clone, Default)]
pub struct AboutTheDocument {
    /// The information dictionary's entries.
    pub information: Information,
    /// The metadata packet, as [`Xmp::document`] answers it.
    pub metadata: Option<Result<Xmp, XmpError>>,
}

impl Said {
    /// Nothing: a document as it opens.
    pub(super) const fn none() -> Self {
        Self {
            entries: Vec::new(),
            taken_out: Vec::new(),
        }
    }
}

impl ViewState {
    /// Says `entry` of the document: its new value, or that it is to be gone.
    pub fn state_information(&mut self, entry: InfoEntry) {
        self.said.entries.retain(|held| held.key != entry.key);
        self.said.entries.push(entry);
    }

    /// Forgets everything said of the document: the sixth of the clears a replay starts from
    /// ([`Self::clear_all_attachments`]).
    pub fn clear_all_information(&mut self) {
        self.said = Said::none();
    }

    /// Takes the property `name` out of the document's metadata packet.
    pub fn take_out_metadata(&mut self, name: Name) {
        if !self.said.taken_out.contains(&name) {
            self.said.taken_out.push(name);
        }
    }

    /// What the document says of itself as the log leaves it.
    ///
    /// Where the writer refuses what is asked the file's own words stand; [`Self::information_refused`]
    /// is asked before such a thing is logged.
    #[must_use]
    pub fn about_the_document(&self, document: &Document) -> AboutTheDocument {
        let mut replacements = BTreeMap::new();
        let mut next = self.next_number(document);
        // not a repair: this program's own edits, and with none the file's own words stand.
        let stated = self
            .state_what_is_said(document, &mut next, &mut replacements)
            .unwrap_or_default();
        let holder = match stated.additions.get("Info") {
            Some(Object::Reference(id)) => replacements.get(id).and_then(Object::as_dict).cloned(),
            _ => stating::stated(document).map(|holder| match holder {
                // not a repair: a dictionary no edit has touched is the file's own.
                stating::Holder::Indirect(id) => replacements
                    .get(&id)
                    .and_then(Object::as_dict)
                    .cloned()
                    .unwrap_or_else(|| holder.dictionary(document)),
                stating::Holder::Direct(dict) => dict,
            }),
        };
        // The one stream among the objects replaced is the packet: the others are the dictionary and
        // the catalog.
        let restated = replacements
            .values()
            .find_map(Object::as_stream)
            .and_then(|stream| document.decoded_stream_data(stream));
        AboutTheDocument {
            information: holder
                .as_ref()
                .map_or_default(|dict| Information::in_dictionary(document, dict)),
            metadata: match restated {
                Some(packet) => Some(Xmp::parse(&packet)),
                None => Xmp::document(document),
            },
        }
    }

    /// Why the writer will not write what this state says of the document.
    #[must_use]
    pub fn information_refused(&self, document: &Document) -> Option<StatingError> {
        let mut next = self.next_number(document);
        self.state_what_is_said(document, &mut next, &mut BTreeMap::new())
            .err()
    }

    /// Writes it into `update`, answering what the update's own trailer has to name.
    pub(super) fn write_information(
        &self,
        document: &Document,
        update: &mut Update<'_>,
    ) -> Result<Dictionary, StatingError> {
        let stated =
            self.state_what_is_said(document, &mut update.next, &mut update.replacements)?;
        for unshown in stated.unshown {
            update.unshown(unshown);
        }
        Ok(stated.additions)
    }

    /// [`stating::state`] on what this state says.
    fn state_what_is_said(
        &self,
        document: &Document,
        next: &mut u32,
        replacements: &mut BTreeMap<ObjectId, Object>,
    ) -> Result<Stated, StatingError> {
        if self.said.entries.is_empty() && self.said.taken_out.is_empty() {
            return Ok(Stated::default());
        }
        stating::state(
            document,
            Wanted {
                entries: &self.said.entries,
                language: None,
                taken_out: &self.said.taken_out,
                // A person who types the value one of two places holds has said which is right.
                settles: true,
            },
            next,
            replacements,
        )
    }
}

#[cfg(test)]
mod tests {
    use std::fmt::Write as _;

    use super::*;

    /// A one-page file whose two places give two titles, with a property and an entry of the
    /// producer's own.
    fn two_titles() -> Document {
        let packet = "<x:xmpmeta xmlns:x=\"adobe:ns:meta/\"><rdf:RDF \
             xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\"><rdf:Description rdf:about=\"\" \
             xmlns:dc=\"http://purl.org/dc/elements/1.1/\" xmlns:own=\"http://example.com/own/\">\
             <dc:title><rdf:Alt><rdf:li xml:lang=\"x-default\">The new place</rdf:li></rdf:Alt></dc:title>\
             <own:Station>Room 4</own:Station></rdf:Description></rdf:RDF></x:xmpmeta>";
        let bodies = [
            "<< /Type /Catalog /Pages 2 0 R /Metadata 4 0 R >>".to_owned(),
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 100 100] >>".to_owned(),
            format!(
                "<< /Type /Metadata /Subtype /XML /Length {} >>\nstream\n{packet}\nendstream",
                packet.len()
            ),
            "<< /Title (The old place) /Author (Somebody) /Machine (Seven) >>".to_owned(),
        ];
        let mut file = String::from("%PDF-1.7\n");
        let mut places = Vec::new();
        for (number, body) in (1..).zip(&bodies) {
            places.push(file.len());
            writeln!(file, "{number} 0 obj\n{body}\nendobj").expect("a string takes it");
        }
        let table = file.len();
        file.push_str("xref\n0 6\n0000000000 65535 f \n");
        for place in places {
            writeln!(file, "{place:010} 00000 n ").expect("the same");
        }
        writeln!(
            file,
            "trailer\n<< /Size 6 /Root 1 0 R /Info 5 0 R >>\nstartxref\n{table}\n%%EOF"
        )
        .expect("the same");
        Document::open(file.into_bytes()).expect("the test's file opens")
    }

    fn entry(key: &str, value: Option<&str>) -> InfoEntry {
        InfoEntry {
            key: key.to_owned(),
            value: value.map(str::to_owned),
        }
    }

    /// What is shown before a save is what the file saved says, in both places, and the producer's own
    /// words that nobody touched stay.
    #[test]
    fn a_title_is_shown_and_saved_in_both_places() {
        let document = two_titles();
        let mut view = ViewState::of(&document);
        let before = view.about_the_document(&document);
        assert_eq!(before.information.title.as_deref(), Some("The old place"));
        assert_eq!(
            before.information.own,
            [("Machine".to_owned(), "Seven".to_owned())]
        );

        // The words of one place, which settles it.
        view.state_information(entry("Title", Some("The old place")));
        assert_eq!(view.information_refused(&document), None);
        let titles = |about: &AboutTheDocument| {
            let packet = about.metadata.clone().expect("a packet").expect("it reads");
            (
                about.information.title.clone(),
                packet.title().map(str::to_owned),
            )
        };
        let both = (
            Some("The old place".to_owned()),
            Some("The old place".to_owned()),
        );
        assert_eq!(titles(&view.about_the_document(&document)), both);

        let written = view.save(&document).expect("it is written");
        assert!(!written.unchanged);
        let saved = Document::open(written.bytes).expect("the file saved opens");
        let read = ViewState::of(&saved).about_the_document(&saved);
        assert_eq!(titles(&read), both);
        assert_eq!(read.information.author.as_deref(), Some("Somebody"));
        assert_eq!(read.information.own, before.information.own);
    }

    /// One property of the packet and one entry of the producer's own go, and nothing else does.
    #[test]
    fn single_things_known_about_the_file_are_taken_out() {
        let document = two_titles();
        let mut view = ViewState::of(&document);
        view.take_out_metadata(Name {
            namespace: "http://example.com/own/".to_owned(),
            local: "Station".to_owned(),
        });
        view.state_information(entry("Machine", None));
        let about = view.about_the_document(&document);
        assert!(
            about.information.own.is_empty(),
            "{:?}",
            about.information.own
        );
        let packet = about.metadata.expect("a packet").expect("it reads");
        assert_eq!(packet.properties().len(), 1, "{:?}", packet.properties());
        assert_eq!(packet.title(), Some("The new place"));
        assert_eq!(about.information.title.as_deref(), Some("The old place"));
        let written = view.save(&document).expect("it is written");
        let saved = Document::open(written.bytes).expect("the file saved opens");
        let read = ViewState::of(&saved).about_the_document(&saved);
        assert_eq!(read.information.own, []);
        assert_eq!(
            read.metadata
                .expect("a packet")
                .expect("it reads")
                .properties()
                .len(),
            1
        );
    }
}
