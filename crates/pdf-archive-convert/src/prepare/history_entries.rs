//! A recorded action of the catalog's `xmpMM:History` that leaves out a field ISO 19005-4 section
//! 6.7.5 requires is removed, at the loss `metadata-property` (ADRs 7471 and 8501).
//!
//! Section 6.7.5 requires every action the history records to state what was done and when.
//! Completing an entry would write down a provenance nobody has (`doc/questions/A48`); removing
//! it invents nothing, and what goes — the producer's record of that one step — is named in the
//! report and in this conversion's own history entry. The population is the row's own reading,
//! `pdf_archive::incomplete_history_entries`, asked of the bytes the packet writers before this
//! one left, so an entry cut here is exactly an entry the row faults; the cut is read back with
//! the same reading, and a packet that still faults is not written.

use std::collections::BTreeMap;

use pdf_archive::MisusedProperty;
use pdf_model::xmp::{self, Name as XmpName};
use pdf_syntax::Document;
use pdf_syntax::object::{Dictionary, Object, ObjectId};

use super::super::decision::Because;
use super::metadata::{Edited, document_packet};

/// Why the history is not cut: the catalog states no packet this conversion edits, or one whose
/// positions name no one array.
const NOT_CUT: &str = "ISO 19005-4 section 6.7.5 requires every action recorded in the XMP \
     history to state what was done and when. An entry missing either is never completed here: \
     that would be writing down a provenance nobody has (doc/questions/A48), so the incomplete \
     entry is removed instead, under the loss metadata-property (doc/adr/7471). This file's \
     history cannot be cut that way: the catalog's metadata is not a stream of its own whose \
     packet this tree reads, or the packet states xmpMM:History more than once, so no one array \
     holds the entries to remove";

/// Why a cut packet is not written: the row still faults what the cut left.
const NOT_READ_BACK: &str = "ISO 19005-4 section 6.7.5 requires every action recorded in the \
     XMP history to state what was done and when, and the incomplete entries were removed from \
     the catalog's packet under the loss metadata-property (doc/adr/7471) — but the packet read \
     back still holds an entry the requirement faults, so it is not written";

/// The catalog's packet with its incomplete history entries removed.
#[derive(Debug, Default)]
pub(crate) struct HistoryCut {
    /// The cut packet, keyed by the catalog's metadata stream; empty where the history states
    /// every field of every entry.
    pub(crate) packets: BTreeMap<ObjectId, Vec<u8>>,
    /// Each entry removed, as the report names a removed property: `xmpMM:History`, what the
    /// entry stated, and the row's sentence for it.
    pub(crate) removed: Vec<MisusedProperty>,
}

impl HistoryCut {
    /// This conversion's recorded action for the cut: each removed entry, in the history's order.
    pub(crate) fn history(&self) -> String {
        let entries: Vec<String> = self
            .removed
            .iter()
            .map(|entry| format!("({})", entry.stated))
            .collect();
        if entries.is_empty() {
            return String::new();
        }
        format!(
            "removed from xmpMM:History {} entr{} stating no action or no time, which ISO \
             19005-4 section 6.7.5 requires of each: {}",
            entries.len(),
            if entries.len() == 1 { "y" } else { "ies" },
            entries.join("; ")
        )
    }
}

/// The cut, over the catalog's packet as the writers before it left it.
///
/// # Errors
///
/// [`NOT_CUT`] where the catalog states no metadata stream by reference, the packet does not
/// parse, or it states the history twice; [`NOT_READ_BACK`] where the cut packet still faults,
/// and the writer's own error where `pdf_model::xmp::remove_items` declines the packet.
pub(super) fn prepare(
    document: &Document,
    catalog: Option<&Dictionary>,
    edited: Edited<'_>,
) -> Result<HistoryCut, Because> {
    let not_cut = || Because::NotBuiltYet(NOT_CUT);
    let at = catalog
        .and_then(|catalog| catalog.get("Metadata"))
        .and_then(Object::as_reference)
        .ok_or_else(not_cut)?;
    let packet = document_packet(document, catalog, edited).ok_or_else(not_cut)?;
    let Some((cut, incomplete)) = cut(&packet)? else {
        return Ok(HistoryCut::default());
    };
    let removed = incomplete
        .into_iter()
        .map(|entry| MisusedProperty {
            name: history_name(),
            spelled: "xmpMM:History".to_owned(),
            stated: entry.stated,
            because: entry.because,
        })
        .collect();
    Ok(HistoryCut {
        packets: BTreeMap::from([(at, cut)]),
        removed,
    })
}

/// `xmpMM:History`, by namespace and local name.
fn history_name() -> XmpName {
    XmpName {
        namespace: xmp::XMP_MM.to_owned(),
        local: "History".to_owned(),
    }
}

/// A packet with entries cut from its history, and the entries cut.
type Cut = (Vec<u8>, Vec<pdf_archive::IncompleteAction>);

/// One packet with every history entry the row faults removed, and those entries; nothing where
/// the row faults none.
///
/// # Errors
///
/// As [`prepare`], for the packet alone.
fn cut(packet: &[u8]) -> Result<Option<Cut>, Because> {
    let incomplete =
        pdf_archive::incomplete_history_entries(packet).ok_or(Because::NotBuiltYet(NOT_CUT))?;
    if incomplete.is_empty() {
        return Ok(None);
    }
    let positions: Vec<usize> = incomplete.iter().map(|entry| entry.position).collect();
    let cut = xmp::remove_items(packet, &history_name(), &positions)
        .map_err(|error| Because::not_built_yet_from(NOT_READ_BACK, error))?;
    // Read back rather than trusted: the writer says what it removed and the packet says what it
    // holds, and only the second is what a validator will see.
    if pdf_archive::incomplete_history_entries(&cut).is_none_or(|left| !left.is_empty()) {
        return Err(Because::NotBuiltYet(NOT_READ_BACK));
    }
    Ok(Some((cut, incomplete)))
}

#[cfg(test)]
mod tests {
    use super::cut;

    /// veraPDF's `6-7-5-t01-pass-b` history, whose one entry spells its time `stEvt:When`.
    const WHEN_MISSPELLED: &str = "<?xpacket begin='\u{feff}' id='W5M0MpCehiHzreSzNTczkc9d'?>
<x:xmpmeta xmlns:x=\"adobe:ns:meta/\">
  <rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">
    <rdf:Description xmlns:xmpMM=\"http://ns.adobe.com/xap/1.0/mm/\" xmlns:stEvt=\"http://ns.adobe.com/xap/1.0/sType/ResourceEvent#\" rdf:about=\"\">
      <xmpMM:History>
        <rdf:Seq>
          <rdf:li rdf:parseType=\"Resource\">
            <stEvt:action>created</stEvt:action>
            <stEvt:when>2016-04-05T13:19:21+01:00</stEvt:when>
          </rdf:li>
          <rdf:li rdf:parseType=\"Resource\">
            <stEvt:action>saved</stEvt:action>
            <stEvt:When>2016-04-05T13:19:21+01:00</stEvt:When>
          </rdf:li>
        </rdf:Seq>
      </xmpMM:History>
    </rdf:Description>
  </rdf:RDF>
</x:xmpmeta>
<?xpacket end='w'?>";

    #[test]
    fn the_entry_stating_no_when_is_cut_and_the_complete_one_stays() {
        let cut = cut(WHEN_MISSPELLED.as_bytes());
        let Ok(Some((packet, removed))) = cut else {
            panic!("the history should be cut: {cut:?}");
        };
        let packet = String::from_utf8(packet).expect("the cut keeps UTF-8");
        assert_eq!(removed.len(), 1);
        assert_eq!(removed[0].position, 1);
        assert!(packet.contains("<stEvt:action>created</stEvt:action>"));
        assert!(!packet.contains("saved"));
    }
}
