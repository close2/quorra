//! What of ISO 16684-1 clause 7's RDF subset a packet's spelling departs from, read without the
//! data model.
//!
//! [`super::Reader`] turns a packet into properties and keeps nothing of how they were spelled,
//! which is right for every caller that wants the metadata. A validator holding a packet to the
//! serialisation needs the spelling itself — which RDF terms appear, where `rdf:about` sits, what
//! carries `xml:lang` — so this is a second, smaller walk over the same tokens rather than more
//! state in the first, and a packet the viewer reads on its launch path never pays for it.
//!
//! The text is Adobe's *XMP Specification Part 1* (2012), which prints itself as ISO
//! 16684-1:2011(E) and reads word for word as the held ISO preview where the two overlap; its
//! copyright notice permits no reproduction, so it is cited by section and paraphrased here, never
//! quoted (ADR 7110).
//!
//! # What is read, and what is passed over
//!
//! Only what a spelling shows without knowing each value's form:
//!
//! - **The RDF terms clause 7 presents, and no others** (section 7.2: syntax not presented in the
//!   document is not to be used). Presented as elements: `rdf:RDF`, `rdf:Description`, the three
//!   containers, `rdf:li`, `rdf:value` (section 7.8) and an explicit `rdf:type` (section
//!   7.9.2.5). As attributes: `rdf:about`, `rdf:resource`, `rdf:parseType` and the attribute form
//!   of `rdf:value` (section 7.9.2.2). So `rdf:ID`, `rdf:nodeID`, `rdf:datatype`, the
//!   `rdf:_n` members section 7.9.3.3 prohibits by name, and every other RDF/XML term are reported.
//!   An `rdf:type` attribute is passed over: section 7.9.2.2's attribute form is for non-URI
//!   values and `rdf:type`'s is a URI, but whether that makes the spelling a departure or an
//!   unpresented form of a presented property is a reading this walk does not need to take.
//! - **`rdf:parseType` other than `Resource`** (section 7.9.2.3 presents that value alone, and
//!   section 7.5 forbids `Literal` by name).
//! - **A child of `rdf:RDF` that is not `rdf:Description`** (section 7.4), which is a top-level
//!   typed node when it is any other element (section 7.9.2.5 forbids those outright).
//! - **`rdf:about` below the top level** (section 7.4).
//! - **`xml:lang` on `rdf:Description`, a container or `rdf:value`** (section 7.8).
//! - **The subjects the top-level descriptions name**, the distinct non-empty `rdf:about` values,
//!   for section 6.1's single resource.
//!
//! Elements outside every `rdf:RDF` are section 7.3's optional outer XML and are not read. A
//! top-level description with no `rdf:about`, or a mix of empty and non-empty values, departs
//! from section 7.4's writer rule, but the same section recommends a reader take the first as
//! empty and accept the second while every non-empty value agrees; neither is reported until a
//! corpus measurement says what reporting them would accuse (ADR 7110).

use super::{MAX_DEPTH, MAX_PROPERTIES, RDF, XML, Xmp, XmpError, text_of};

/// One way a packet's spelling departs from ISO 16684-1 clause 7's RDF subset.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum RdfDeparture {
    /// An element or attribute of the RDF namespace clause 7 does not present (section 7.2), as
    /// the packet spelled it — `rdf:_1` among them, which section 7.9.3.3 prohibits by name.
    UnpresentedTerm(String),
    /// An `rdf:parseType` whose value is not `Resource`, the one value section 7.9.2.3 presents;
    /// section 7.5 forbids `Literal` by name.
    ParseType(String),
    /// A child of `rdf:RDF` other than `rdf:Description` (section 7.4), as spelled: a top-level
    /// typed node, which section 7.9.2.5 forbids.
    TopLevelElement(String),
    /// `rdf:about` on a description below the top level, which section 7.4 forbids.
    NestedAbout,
    /// `xml:lang` on the element named, which section 7.8 forbids on `rdf:Description`, the three
    /// containers and `rdf:value`.
    LanguageOn(String),
}

/// What [`Xmp::rdf_serialisation`] read of a packet's spelling.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RdfSerialisation {
    /// Each distinct departure, in the order the packet first makes it.
    pub departures: Vec<RdfDeparture>,
    /// The distinct non-empty `rdf:about` values of the top-level descriptions, in order.
    pub subjects: Vec<String>,
}

impl Xmp {
    /// How a packet's spelling departs from ISO 16684-1 clause 7's RDF subset, and the subjects
    /// its top-level descriptions name; the module comment lists what is read and what is not.
    ///
    /// # Errors
    ///
    /// [`XmpError`] where the packet is not text in an encoding section 7.1 names or does not
    /// tokenise as XML, which is [`Xmp::undeclared_prefixes`]'s refusal and a different row's.
    pub fn rdf_serialisation(bytes: &[u8]) -> Result<RdfSerialisation, XmpError> {
        let text = text_of(bytes)?;
        let mut walk = Walk::default();
        let mut pending: Option<(String, String)> = None;
        let mut attributes: Vec<(String, String, String)> = Vec::new();
        for token in xmlparser::Tokenizer::from(text.as_str()) {
            let token = token.map_err(|error| {
                let at = error.pos();
                XmpError::Malformed {
                    line: at.row,
                    column: at.col,
                    detail: error.to_string(),
                }
            })?;
            match token {
                xmlparser::Token::ElementStart { prefix, local, .. } => {
                    pending = Some((prefix.to_string(), local.to_string()));
                    attributes.clear();
                }
                xmlparser::Token::Attribute {
                    prefix,
                    local,
                    value,
                    ..
                } => attributes.push((prefix.to_string(), local.to_string(), value.to_string())),
                xmlparser::Token::ElementEnd { end, .. } => match end {
                    xmlparser::ElementEnd::Open => {
                        if let Some(tag) = pending.take() {
                            walk.open(&tag, &attributes)?;
                        }
                    }
                    xmlparser::ElementEnd::Empty => {
                        if let Some(tag) = pending.take() {
                            walk.open(&tag, &attributes)?;
                            walk.close();
                        }
                    }
                    xmlparser::ElementEnd::Close(..) => walk.close(),
                },
                _ => {}
            }
        }
        Ok(walk.found)
    }
}

/// Where an open element sits, as far as clause 7's rules about position need.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Place {
    /// Outside every `rdf:RDF`: section 7.3's outer XML.
    Outside,
    /// The `rdf:RDF` element itself.
    Root,
    /// A direct child of `rdf:RDF`.
    TopLevel,
    /// Anything deeper.
    Nested,
}

/// One open element: where it sits and how many namespace bindings it declared.
struct Frame {
    place: Place,
    bindings: usize,
}

#[derive(Default)]
struct Walk {
    stack: Vec<Frame>,
    /// Prefix-to-URI bindings, innermost last, as [`super::Reader`] keeps them.
    bindings: Vec<(String, String)>,
    found: RdfSerialisation,
}

impl Walk {
    fn namespace(&self, prefix: &str) -> &str {
        if prefix == "xml" {
            return XML;
        }
        self.bindings
            .iter()
            .rev()
            .find(|(bound, _)| bound == prefix)
            .map_or("", |(_, uri)| uri.as_str())
    }

    /// Records a departure once, within [`MAX_PROPERTIES`].
    fn depart(&mut self, departure: RdfDeparture) {
        let departures = &mut self.found.departures;
        if departures.len() < MAX_PROPERTIES && !departures.contains(&departure) {
            departures.push(departure);
        }
    }

    fn open(
        &mut self,
        tag: &(String, String),
        attributes: &[(String, String, String)],
    ) -> Result<(), XmpError> {
        if self.stack.len() >= MAX_DEPTH {
            return Err(XmpError::TooMuch {
                what: "nesting depth",
            });
        }
        let mut declared: usize = 0;
        for (prefix, local, value) in attributes {
            match (prefix.as_str(), local.as_str()) {
                ("", "xmlns") => self.bindings.push((String::new(), value.clone())),
                ("xmlns", _) => self.bindings.push((local.clone(), value.clone())),
                _ => continue,
            }
            declared = declared.saturating_add(1);
        }
        let in_rdf = self.namespace(&tag.0) == RDF;
        let spelled = super::spelled(tag);
        let parent = self
            .stack
            .last()
            .map_or(Place::Outside, |frame| frame.place);
        let place = match parent {
            Place::Outside if in_rdf && tag.1 == "RDF" => Place::Root,
            Place::Outside => Place::Outside,
            Place::Root => Place::TopLevel,
            Place::TopLevel | Place::Nested => Place::Nested,
        };
        self.stack.push(Frame {
            place,
            bindings: declared,
        });
        if place == Place::Outside {
            return Ok(());
        }

        let description = in_rdf && tag.1 == "Description";
        if place == Place::TopLevel && !description {
            self.depart(RdfDeparture::TopLevelElement(spelled.clone()));
        }
        if in_rdf && !PRESENTED_ELEMENTS.contains(&tag.1.as_str()) {
            self.depart(RdfDeparture::UnpresentedTerm(spelled.clone()));
        }
        // `rdf:RDF` is presented only as the packet's one root, never below it.
        if in_rdf && tag.1 == "RDF" && place != Place::Root {
            self.depart(RdfDeparture::UnpresentedTerm(spelled.clone()));
        }
        let unlanguaged = in_rdf && NO_LANGUAGE.contains(&tag.1.as_str());
        for (prefix, local, value) in attributes {
            if prefix == "xmlns" || (prefix.is_empty() && local == "xmlns") {
                continue;
            }
            let namespace = self.namespace(prefix);
            let (in_xml, in_rdf_attribute) = (namespace == XML, namespace == RDF);
            if in_xml && local == "lang" && unlanguaged {
                self.depart(RdfDeparture::LanguageOn(spelled.clone()));
            }
            if !in_rdf_attribute {
                continue;
            }
            match local.as_str() {
                // A top-level typed node's own subject is not read: the element is already
                // reported, and section 7.4 names the subjects of descriptions.
                "about" if place == Place::TopLevel => {
                    if description && !value.is_empty() && !self.found.subjects.contains(value) {
                        self.found.subjects.push(value.clone());
                    }
                }
                "about" => self.depart(RdfDeparture::NestedAbout),
                "parseType" if value != "Resource" => {
                    self.depart(RdfDeparture::ParseType(value.clone()));
                }
                "resource" | "parseType" | "value" | "type" => {}
                _ => self.depart(RdfDeparture::UnpresentedTerm(super::spelled(&(
                    prefix.clone(),
                    local.clone(),
                )))),
            }
        }
        Ok(())
    }

    fn close(&mut self) {
        if let Some(frame) = self.stack.pop() {
            let kept = self.bindings.len().saturating_sub(frame.bindings);
            self.bindings.truncate(kept);
        }
    }
}

/// The local names of the RDF namespace clause 7 presents as elements.
const PRESENTED_ELEMENTS: [&str; 8] = [
    "RDF",
    "Description",
    "Bag",
    "Seq",
    "Alt",
    "li",
    "value",
    "type",
];

/// The RDF elements section 7.8 keeps `xml:lang` off.
const NO_LANGUAGE: [&str; 5] = ["Description", "Bag", "Seq", "Alt", "value"];

#[cfg(test)]
mod tests {
    use super::{RdfDeparture, RdfSerialisation};
    use crate::xmp::Xmp;

    /// A packet whose one `rdf:RDF` holds `body`, with the `rdf`, `dc` and `xmp` prefixes bound.
    fn packet(body: &str) -> RdfSerialisation {
        let text = format!(
            "<?xpacket begin=\"\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\
             <x:xmpmeta xmlns:x=\"adobe:ns:meta/\"><rdf:RDF \
             xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\" \
             xmlns:dc=\"http://purl.org/dc/elements/1.1/\" \
             xmlns:xmp=\"http://ns.adobe.com/xap/1.0/\">{body}</rdf:RDF></x:xmpmeta>\
             <?xpacket end=\"w\"?>"
        );
        Xmp::rdf_serialisation(text.as_bytes()).expect("the packet tokenises")
    }

    /// The control: section 7.4's canonical description, section 7.7's array with section 7.8's
    /// `xml:lang` on an `rdf:li`, section 7.9.2.2's attribute form and section 7.9.2.3's
    /// `rdf:parseType="Resource"` depart from nothing, and section 7.3's `x:xmpmeta` is not read.
    #[test]
    fn the_canonical_and_the_allowed_forms_depart_from_nothing() {
        let found = packet(
            "<rdf:Description rdf:about=\"\" xmp:CreatorTool=\"t\"><dc:title><rdf:Alt>\
             <rdf:li xml:lang=\"x-default\">T</rdf:li></rdf:Alt></dc:title>\
             <xmp:Thumbnails rdf:parseType=\"Resource\"><xmp:a>1</xmp:a></xmp:Thumbnails>\
             </rdf:Description>",
        );
        assert_eq!(found, RdfSerialisation::default());
    }

    /// Section 7.2 keeps out every RDF term clause 7 does not present, section 7.9.3.3 names
    /// `rdf:_n`, and section 7.5 names `rdf:parseType="Literal"`.
    #[test]
    fn an_rdf_term_the_subset_does_not_present_is_a_departure() {
        let found = packet(
            "<rdf:Description rdf:about=\"\" rdf:ID=\"d\"><dc:subject><rdf:Bag>\
             <rdf:_1>a</rdf:_1></rdf:Bag></dc:subject>\
             <dc:rights rdf:parseType=\"Literal\">x</dc:rights></rdf:Description>",
        );
        assert_eq!(
            found.departures,
            [
                RdfDeparture::UnpresentedTerm("rdf:ID".to_owned()),
                RdfDeparture::UnpresentedTerm("rdf:_1".to_owned()),
                RdfDeparture::ParseType("Literal".to_owned()),
            ]
        );
    }

    /// Section 7.4 gives `rdf:RDF` only descriptions and `rdf:about` only at the top level, and
    /// section 7.8 keeps `xml:lang` off a container; section 7.9.2.5 forbids the top-level typed
    /// node.
    #[test]
    fn position_rules_are_read_where_the_element_sits() {
        let found = packet(
            "<dc:Thing rdf:about=\"\"/><rdf:Description rdf:about=\"\"><xmp:s>\
             <rdf:Description rdf:about=\"u\"><xmp:f>1</xmp:f></rdf:Description></xmp:s>\
             <dc:subject><rdf:Bag xml:lang=\"en\"><rdf:li>a</rdf:li></rdf:Bag></dc:subject>\
             </rdf:Description>",
        );
        assert_eq!(
            found.departures,
            [
                RdfDeparture::TopLevelElement("dc:Thing".to_owned()),
                RdfDeparture::NestedAbout,
                RdfDeparture::LanguageOn("rdf:Bag".to_owned()),
            ]
        );
    }

    /// Section 6.1's single resource, as section 7.4 spells it: two top-level descriptions naming
    /// different non-empty subjects describe two; an empty `rdf:about` names none.
    #[test]
    fn the_top_level_subjects_are_the_distinct_non_empty_abouts() {
        let found = packet(
            "<rdf:Description rdf:about=\"uuid:a\"/><rdf:Description rdf:about=\"\"/>\
             <rdf:Description rdf:about=\"uuid:a\"/><rdf:Description rdf:about=\"uuid:b\"/>",
        );
        assert_eq!(found.subjects, ["uuid:a", "uuid:b"]);
        assert_eq!(found.departures, []);
    }
}
