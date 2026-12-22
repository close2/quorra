//! A stream's rewrite: its dictionary, its filter chain and its data.
use std::collections::BTreeMap;

use pdf_syntax::object::{Dictionary, Name, Object, ObjectId, Stream};
use pdf_syntax::serialize::flate_encode;

use super::super::COMPRESSION_LEVEL;
use super::super::prepare::metadata_stream;
use super::{
    Rewrite, Rewriter, Rewritten, chain_of, count, decode_parms, filter_names,
    filter_names_spelled_out, holds_reference, parms_at, with_flate,
};

impl Rewriter<'_> {
    /// A stream object: the `XObject` rules, and the filter chain.
    #[expect(
        clippy::too_many_lines,
        reason = "one branch per rewrite that replaces a whole stream, each with the two or \
                  three sentences saying why its bytes and its dictionary change together, and \
                  the branches are tried in an order a reader has to be able to see. Splitting \
                  them across functions would hide that order behind calls"
    )]
    pub(super) fn rewrite_stream(
        &self,
        id: ObjectId,
        stream: &Stream,
        applied: &mut BTreeMap<Rewrite, usize>,
    ) -> Rewritten {
        // ISO 32000-1's 8.8.2 defines a PostScript XObject as an XObject stream whose
        // `/Subtype` is `PS`, and says that its fragments have no effect when the document is
        // viewed on screen or printed to a non-PostScript device; ISO 32000-2 defines no such
        // object at all. So a form with no content draws on every page exactly what it drew —
        // nothing — and, written at the same object, keeps every resource entry naming it
        // defined, which a `Do` the producer wrote needs (`doc/adr/2115`).
        // A stream whose filter no reader of the standard decodes drew nothing, and is written
        // as what it drew at the same object, so every name for it stays defined (`doc/adr/2689`).
        if let Some(absent) = self.written_absent(id, stream) {
            count(applied, Rewrite::UndecodableStreamRemoved);
            return Rewritten::Changed(absent);
        }
        if self.wants(Rewrite::PostScriptXObject) && self.subtype_is(&stream.dict, b"PS") {
            count(applied, Rewrite::PostScriptXObject);
            return Rewritten::Changed(drawing_nothing());
        }
        // The destination profile this reader could not draw through, written as the profile a
        // file stating no intent is given, at the object every entry names (`doc/adr/2007`).
        if self.wants(Rewrite::DestinationProfileReplaced)
            && let Some(replaced) = self
                .replaced_destination
                .filter(|replaced| replaced.at == id)
        {
            count(applied, Rewrite::DestinationProfileReplaced);
            return Rewritten::Changed(replaced.written.clone());
        }
        // The same object's header restated as what its bytes are, where it was not replaced
        // outright above (`doc/adr/2021`).
        if self.wants(Rewrite::DestinationProfileRestated)
            && let Some(restated) = self
                .restated_destination
                .filter(|restated| restated.at == id)
        {
            count(applied, Rewrite::DestinationProfileRestated);
            return Rewritten::Changed(restated.written.clone());
        }
        // The attachment a tool derived: a whole new stream rather than a dictionary edit, because
        // its bytes, its `/Length`, its `/Subtype` and its `/Params` all change together. The
        // construction and the four edits are `super::super::remedies::derived_stream`.
        if self.wants(Rewrite::DerivedEmbeddedFile)
            && let Some(derived) = self.remedies.derived.get(&id)
        {
            count(applied, Rewrite::DerivedEmbeddedFile);
            return Rewritten::Changed(derived.clone());
        }
        // A name-keyed CFF written CID-keyed: new bytes, a new `/Filter` and a new `/Subtype`
        // together, so a whole stream (ADR 3446). Asked before every other writer of a program,
        // because it is made from the one of them that writes at the object and the `CIDFont`
        // loses its map whichever is written (`doc/adr/9775`).
        if self.wants(Rewrite::CidKeyedProgramWritten)
            && let Some(written) = self
                .cid_keyed_programs
                .and_then(|rekeyed| rekeyed.programs.get(&id))
        {
            count(applied, Rewrite::CidKeyedProgramWritten);
            self.count_restated_program(id, applied);
            self.count_carried(id, applied);
            return Rewritten::Changed(written.clone());
        }
        // A CFF program restated in Technical Note #5176's layout, its digitless reals restated
        // with it, so asked before the reals alone (ADR 7277).
        if self.wants(Rewrite::CompactFontLayoutFollowed)
            && let Some(followed) = self
                .compact_layout
                .and_then(|followed| followed.programs.get(&id))
        {
            count(applied, Rewrite::CompactFontLayoutFollowed);
            self.count_carried(id, applied);
            return Rewritten::Changed(followed.clone());
        }
        // A Type 1 program restated to follow Adobe Type 1 Font Format, made from what the metrics
        // route, the refiling or the embedding writes at the object, so asked before each (ADR
        // 7325).
        if self.wants(Rewrite::Type1FontFormatFollowed)
            && let Some(followed) = self
                .type1_format
                .and_then(|followed| followed.programs.get(&id))
        {
            count(applied, Rewrite::Type1FontFormatFollowed);
            self.count_carried(id, applied);
            return Rewritten::Changed(followed.clone());
        }
        // An sfnt program's font directory laid out again, made from what the metrics route, the
        // refiling or the embedding writes at the object, so asked before each (ADR 7557).
        if self.wants(Rewrite::SfntFontFormatFollowed)
            && let Some(followed) = self
                .sfnt_format
                .and_then(|followed| followed.programs.get(&id))
        {
            count(applied, Rewrite::SfntFontFormatFollowed);
            self.count_carried(id, applied);
            return Rewritten::Changed(followed.clone());
        }
        // A CFF program's digitless DICT reals restated in their own bytes: new bytes and a new
        // `/Filter` together, so a whole stream (ADR 3426).
        if self.wants(Rewrite::CompactFontRealsRestated)
            && let Some(restated) = self
                .compact_reals
                .and_then(|restated| restated.programs.get(&id))
        {
            count(applied, Rewrite::CompactFontRealsRestated);
            self.count_carried(id, applied);
            return Rewritten::Changed(restated.clone());
        }
        // A damaged `/ToUnicode` `CMap`, or a damaged encoding `CMap`, written again as the
        // mappings this reader read: new bytes and a new `/Filter` together, so a whole stream
        // (ADRs 3781 and 3804). Asked before the restatement of `bfchar` sections below, because
        // an encoding map written from its reading states those sections as `cidchar` already,
        // and the restatement alone would keep the damage (ADR 3827).
        if self.wants(Rewrite::FontMapsAsRead)
            && let Some(written) = self
                .font_maps
                .and_then(|restated| restated.streams.get(&id))
        {
            count(applied, Rewrite::FontMapsAsRead);
            return Rewritten::Changed(written.clone());
        }
        // An Encoding CMap's bfchar sections restated as cidchar: new bytes and a new `/Filter`
        // together, so a whole stream (ADR 3428).
        if self.wants(Rewrite::EncodingCmapRestated)
            && let Some(restated) = self
                .encoding_cmaps
                .and_then(|restated| restated.streams.get(&id))
        {
            count(applied, Rewrite::EncodingCmapRestated);
            return Rewritten::Changed(restated.clone());
        }
        // The operator said the dictionary's writing mode stands, so the program's own entry is
        // restated: new bytes and a new `/Filter` together, so a whole stream (`doc/adr/1286`).
        if self.wants(Rewrite::WriteModeAgreed)
            && let Some(restated) = self.remedies.restated_programs.get(&id)
        {
            count(applied, Rewrite::WriteModeAgreed);
            return Rewritten::Changed(restated.clone());
        }
        // The profile given the text tags it lacked: its bytes, its `/Filter` and its `/Length`
        // change together, so a whole stream (`doc/adr/1990`).
        if self.wants(Rewrite::ProfileTextSupplied)
            && let Some(supplied) = self.remedies.supplied_profiles.get(&id)
        {
            count(applied, Rewrite::ProfileTextSupplied);
            return Rewritten::Changed(supplied.clone());
        }
        // The stream whose data was outside the file: its bytes, its `/Filter`, its
        // `/DecodeParms` and its `/Length` all change together, so a whole stream crosses rather
        // than a dictionary edit. `super::super::external`'s construction is Table 5 read straight.
        if self.wants(Rewrite::ExternalDataEmbedded)
            && let Some(embedded) = self.external_data.and_then(|external| external.at.get(&id))
        {
            count(applied, Rewrite::ExternalDataEmbedded);
            return Rewritten::Changed(embedded.clone());
        }
        // A property list's `/Lang` respelled inside the stream: new bytes and a new `/Filter`
        // together, so a whole stream. Asked before the hexadecimal repair because a stream both
        // reach was respelled from the repaired bytes, so this one carries the two
        // (`doc/adr/2067`).
        if self.wants(Rewrite::MarkedLanguagesRestated)
            && let Some(restated) = self.languages
            && let Some(respelled) = restated.streams.get(&id)
        {
            if restated.carries_hexadecimal.contains(&id) {
                count(applied, Rewrite::HexadecimalDigitCompleted);
            }
            return Rewritten::Changed(self.with_its_dictionary_rewritten(id, respelled, applied));
        }
        // The same shape, for the same reason: the repaired bytes, their `/Filter` and their
        // `/Length` change together, so what crosses is a stream rather than a dictionary edit.
        if let Some(repaired) = self.hexadecimal_repair(id) {
            count(applied, Rewrite::HexadecimalDigitCompleted);
            return Rewritten::Changed(self.with_its_dictionary_rewritten(id, &repaired, applied));
        }
        // The same shape once more: the stream written with the number this reader draws in place
        // of each run it salvages. `super::super::as_drawn` refuses a stream either repair above
        // also rewrites, so no stream reaching here carries two (`doc/adr/2638`).
        if self.wants(Rewrite::RunWrittenAsDrawn)
            && let Some(drawn) = self.as_drawn.and_then(|drawn| drawn.at.get(&id))
        {
            return Rewritten::Changed(self.with_its_dictionary_rewritten(id, drawn, applied));
        }
        // And once more for a Type 3 glyph procedure written with its font's width, which
        // `super::super::type3_widths` refuses where any repair above also writes the stream
        // (`doc/adr/2907`).
        if self.wants(Rewrite::Type3WidthRestated)
            && let Some(restated) = self.type3_widths.and_then(|restated| restated.at.get(&id))
        {
            count(applied, Rewrite::Type3WidthRestated);
            return Rewritten::Changed(self.with_its_dictionary_rewritten(id, restated, applied));
        }
        // A metadata stream one of the packet writers edited. Asked before the two re-encodings of
        // decoded data below: a packet is edited from the same decode, so the stream it is written
        // into has left the damage behind, and either re-encoding alone would drop its edits.
        if let Some(written) = self.rewritten_packet(id, stream, applied) {
            self.count_decoded_data(id, applied);
            return Rewritten::Changed(written);
        }
        // And once more for a stream whose ASCII data stops before its end-of-data marker,
        // written as the bytes this reader decoded (`super::super::ascii_data`, `doc/adr/3462`).
        // A content repair above writes the stream from the same decoded bytes, so a stream one of
        // them reaches has left the cut behind already.
        if self.wants(Rewrite::AsciiDataAsDecoded)
            && let Some(restated) = self.ascii_data.and_then(|restated| restated.at.get(&id))
        {
            count(applied, Rewrite::AsciiDataAsDecoded);
            return Rewritten::Changed(self.with_its_dictionary_rewritten(id, restated, applied));
        }
        // And once more for a stream a stage decoded only in part, written as the bytes this
        // reader decoded (`super::super::base_standard`, ADR 3522), or for a content stream only
        // its window decodes, written as the prefix the window drew (ADR 6430). The search leaves
        // a stream whose one fault is cut ASCII data to the rewrite above, and a content repair
        // above writes from the same decoded bytes. Each of those reads a stream's whole decode,
        // which a window's prefix does not have, so none of them reaches such a stream and this
        // branch is its one writer (ADR 2803, ADR 6461).
        if self.wants(Rewrite::DamagedDataAsDecoded)
            && let Some(restated) = self.damaged_data.and_then(|restated| restated.at.get(&id))
        {
            count(applied, Rewrite::DamagedDataAsDecoded);
            return Rewritten::Changed(self.with_its_dictionary_rewritten(id, restated, applied));
        }
        // And once more for an inline image's `/I` written false, which
        // `super::super::inline_smoothing` refuses where any repair above also writes the stream
        // (`doc/adr/3373`). Counted by entry in `count_what_has_no_place`.
        if self.wants(Rewrite::InlineInterpolationOff)
            && let Some(unsmoothed) = self
                .inline_smoothing
                .and_then(|unsmoothed| unsmoothed.at.get(&id))
        {
            return Rewritten::Changed(self.with_its_dictionary_rewritten(id, unsmoothed, applied));
        }
        // And once more for an inline image's LZW data written as Flate, which
        // `super::super::inline_filters` refuses where any repair above also writes the stream
        // (`doc/adr/8453`). Counted by image in `count_inline_entries`.
        if self.wants(Rewrite::InlineFlateInsteadOfLzw)
            && let Some(reencoded) = self
                .inline_filters
                .and_then(|reencoded| reencoded.at.get(&id))
        {
            return Rewritten::Changed(self.with_its_dictionary_rewritten(id, reencoded, applied));
        }
        // And once more for an integer past ISO 19005-2 section 6.1.13's bound written as a real,
        // which `super::super::integer_reals` refuses where any repair above also writes the
        // stream (`doc/adr/3533`). Counted by integer in `count_inline_entries`.
        if self.wants(Rewrite::IntegerWrittenAsReal)
            && let Some(restated) = self.integer_reals.and_then(|restated| restated.at.get(&id))
        {
            return Rewritten::Changed(self.with_its_dictionary_rewritten(id, restated, applied));
        }
        // The font program itself, restated: a whole new stream rather than a dictionary edit,
        // because its bytes, its `/Length` and its `/Length1` all change together.
        // One stream whichever of the two requirements asked for it, and counted under each
        // that did: a font whose dictionary disagrees with its program in both directions is
        // restated twice into one set of bytes, and writing it twice would drop the first.
        if let Some(metrics) = self.metrics
            && let Some(restated) = metrics.at.get(&id)
        {
            let horizontal =
                self.wants(Rewrite::RestateFontMetrics) && metrics.horizontal.contains(&id);
            let vertical =
                self.wants(Rewrite::RestateVerticalFontMetrics) && metrics.vertical.contains(&id);
            if horizontal {
                count(applied, Rewrite::RestateFontMetrics);
            }
            if vertical {
                count(applied, Rewrite::RestateVerticalFontMetrics);
            }
            if horizontal || vertical {
                return Rewritten::Changed(restated.clone());
            }
        }
        // A font collection's program, now the one face its descriptor names written out as a
        // program of its own: a whole stream, because its bytes and both lengths change (ADR
        // 2343). It is filed under the row that face's format takes, and a TrueType program's row
        // is under the key it was already filed by with no `/Subtype` to state.
        if self.wants(Rewrite::FontProgramRefiled)
            && let Some(face) = self.font_files.and_then(|refiled| refiled.faces.get(&id))
        {
            count(applied, Rewrite::FontProgramRefiled);
            return Rewritten::Changed(face.clone());
        }
        // The JPEG 2000 data itself, with the colour specification boxes the part directs a
        // processor to ignore taken out: the bytes and the `/Length` change together, so it is a
        // whole stream for the same reason the font program above is.
        // ADR 1400: the whole image, written again under `FlateDecode` in the colour space its
        // dictionary states. Before the colour box reduction, which edits the data this replaces.
        if self.wants(Rewrite::Jpeg2000TranscodedToFlate)
            && let Some(transcoded) = self
                .transcodes
                .and_then(|transcodes| transcodes.at.get(&id))
        {
            count(applied, Rewrite::Jpeg2000TranscodedToFlate);
            return Rewritten::Changed(transcoded.clone());
        }
        if self.wants(Rewrite::Jpeg2000ColourSpecifications)
            && let Some(reduced) = self
                .specifications
                .and_then(|specifications| specifications.at.get(&id))
        {
            count(applied, Rewrite::Jpeg2000ColourSpecifications);
            return Rewritten::Changed(reduced.clone());
        }
        let mut changed = false;
        let mut dict = match self.rewrite_dictionary(id, &stream.dict, applied) {
            Some(rewritten) => {
                changed = true;
                rewritten
            }
            None => stream.dict.clone(),
        };
        changed |= self.rewrite_xobject(&mut dict, applied);
        // The name of the format the program's own bytes are in, and for a program moving to
        // `/FontFile3` the three lengths §9.9 says a compact program "shall not" state: the data
        // crosses as the producer wrote it (ADR 2307).
        if self.wants(Rewrite::FontProgramRefiled)
            && let Some(row) = self.font_files.and_then(|refiled| refiled.at.get(&id))
        {
            if let Some(subtype) = row.subtype {
                dict.insert(
                    Name::new(&b"Subtype"[..]),
                    Object::Name(Name::new(subtype.as_bytes())),
                );
            }
            if self
                .font_files
                .is_some_and(|refiled| refiled.moved_programs.contains(&id))
            {
                for length in ["Length1", "Length2", "Length3"] {
                    dict.remove(length);
                }
            }
            changed = true;
            count(applied, Rewrite::FontProgramRefiled);
        }
        // Before the re-encoding, which carries whatever image codec follows the stages it
        // decodes under the name this has just written out.
        if (self.wants(Rewrite::FilterNamesSpelledOut)
            || self.wants(Rewrite::UndecodableStreamRemoved))
            && let Some(spelled) = filter_names_spelled_out(&dict)
        {
            dict = spelled;
            changed = true;
            count(applied, Rewrite::FilterNamesSpelledOut);
        }
        if self.wants(Rewrite::FlateInsteadOfLzw)
            && let Some(reencoded) = self.reencode(stream, &dict)
        {
            count(applied, Rewrite::FlateInsteadOfLzw);
            return Rewritten::Changed(reencoded);
        }
        if changed {
            return Rewritten::Changed(Object::Stream(std::sync::Arc::new(Stream {
                dict,
                data: stream.data.clone(),
                decryption_failed: stream.decryption_failed,
            })));
        }
        Rewritten::Carried
    }

    /// Counts the framing edits one metadata stream carries — the two cuts, the restatement in
    /// UTF-8 and the header's `begin` respelled — wherever the branch that writes it is: their
    /// bytes are what every later packet writer starts from, so whichever of them writes the
    /// stream writes these edits too.
    fn count_framing(&self, id: ObjectId, applied: &mut BTreeMap<Rewrite, usize>) {
        let Some(headers) = self.packet_headers else {
            return;
        };
        if self.wants(Rewrite::PacketHeaderAttributes) && headers.header_cut.contains(&id) {
            count(applied, Rewrite::PacketHeaderAttributes);
        }
        if self.wants(Rewrite::StrayCharacterDataRemoved) && headers.strays_cut.contains(&id) {
            count(applied, Rewrite::StrayCharacterDataRemoved);
        }
        if self.wants(Rewrite::PacketRestatedInUtf8) && headers.restated.contains(&id) {
            count(applied, Rewrite::PacketRestatedInUtf8);
        }
        if self.wants(Rewrite::PacketHeaderBeginRespelled) && headers.begins_respelled.contains(&id)
        {
            count(applied, Rewrite::PacketHeaderBeginRespelled);
        }
    }

    /// Counts the restatement a CID-keyed program was made from: the first of them that writes at
    /// the object, as `prepare` read it.
    fn count_restated_program(&self, id: ObjectId, applied: &mut BTreeMap<Rewrite, usize>) {
        let restated = [
            (
                Rewrite::CompactFontLayoutFollowed,
                self.compact_layout.map(|followed| &followed.programs),
            ),
            (
                Rewrite::SfntFontFormatFollowed,
                self.sfnt_format.map(|followed| &followed.programs),
            ),
            (
                Rewrite::CompactFontRealsRestated,
                self.compact_reals.map(|restated| &restated.programs),
            ),
        ]
        .into_iter()
        .find(|(_, programs)| programs.is_some_and(|programs| programs.contains_key(&id)));
        if let Some((rewrite, _)) = restated {
            count(applied, rewrite);
        }
    }

    /// The metadata stream at `id` with its packet as the packet writers left it, or `None` where
    /// none of them edited it.
    fn rewritten_packet(
        &self,
        id: ObjectId,
        stream: &Stream,
        applied: &mut BTreeMap<Rewrite, usize>,
    ) -> Option<Object> {
        // **Five writers over one packet, and the last of them is what carries the others'
        // work.** `super::super::prepare` folds the replacement into the bytes the header cut starts
        // from, those into the property removal's, those into the container respelling's, those
        // into the amendment cut's and the container's, and those into the bytes the
        // identification schema is restated into — so whichever of the branches below writes
        // this stream is writing every edit, and a rewrite that happened has to be counted
        // wherever it is carried, not only where it is the sole reason the stream changed. The
        // three `doc/adr/1245` and `doc/adr/1246` added are counted in
        // [`count_what_has_no_place`] instead, from their own preparations, because the branch
        // that writes the catalog's stream returns before any of them is reached.
        let framing_cut = (self.wants(Rewrite::PacketHeaderAttributes)
            || self.wants(Rewrite::StrayCharacterDataRemoved)
            || self.wants(Rewrite::PacketRestatedInUtf8)
            || self.wants(Rewrite::PacketHeaderBeginRespelled))
            && self
                .packet_headers
                .is_some_and(|headers| headers.packet(id).is_some());
        // The producer's own packet, with the identification schema's properties cut out of it
        // and this target's put in — every other byte of it the producer's. The removal of
        // section 6.6.2.3.1's properties has already been folded into these bytes, because the
        // catalog's packet is one of the packets it edits.
        if self.wants_metadata()
            && let Some(metadata) = self.metadata
            && metadata.written.is_none()
            && metadata.at == id
        {
            self.count_framing(id, applied);
            return Some(metadata_stream(&stream.dict, &metadata.packet));
        }
        // Every *other* metadata stream one of the packet writers edited: an object's own packet
        // is not the document's, and no part restricts any of these requirements to the catalog's.
        // **Asked in reverse writing order**, because each writer's bytes carry every edit before
        // it — so the last of them is the one branch that writes the whole of what was done.
        // The field descriptions are the last, and therefore the first asked (`doc/adr/2050`).
        if self.wants(Rewrite::ExtensionFieldDescribed)
            && let Some(packet) = self
                .fields_described
                .and_then(|fields| fields.packets.get(&id))
        {
            self.count_framing(id, applied);
            return Some(metadata_stream(&stream.dict, packet));
        }
        // The container, which ran before the field descriptions and after the amendment cut.
        if self.wants(Rewrite::ExtensionSchemaDescribed)
            && let Some(packet) = self
                .described
                .and_then(|described| described.packets.get(&id))
        {
            self.count_framing(id, applied);
            return Some(metadata_stream(&stream.dict, packet));
        }
        if (self.wants(Rewrite::ExtensionSchemaSpellings)
            || self.wants(Rewrite::ExtensionContainerDiscarded))
            && let Some(packet) = self
                .respelled
                .and_then(|respelled| respelled.packets.get(&id))
        {
            self.count_framing(id, applied);
            return Some(metadata_stream(&stream.dict, packet));
        }
        if (self.wants(Rewrite::PropertyOutsideItsSchema)
            || self.wants(Rewrite::OneItemArrayOrdered)
            || self.wants(Rewrite::OneItemArrayUnordered)
            || self.wants(Rewrite::DateZoneInOneFormat)
            || self.wants(Rewrite::DateFromThePdfGrammar)
            || self.wants(Rewrite::ValueInItsTypesSpelling)
            || self.wants(Rewrite::OneItemArrayAsItsItem))
            && let Some(packet) = self.cleaned.and_then(|cleaned| cleaned.packets.get(&id))
        {
            self.count_framing(id, applied);
            return Some(metadata_stream(&stream.dict, packet));
        }
        // A stream whose packet this tree cannot read carries the one this conversion composed.
        // **No header cut is counted here**, unlike the branches above: the replacement skips
        // such a stream in every one of the other writers, so nothing of the producer's header
        // survived to be cut.
        if self.wants(Rewrite::FreshMetadataPacket)
            && let Some(packet) = self.fresh.and_then(|fresh| fresh.packet(id))
        {
            return Some(metadata_stream(&stream.dict, packet));
        }
        // And a packet whose *only* edit is the header's, which is the common case: neither
        // attribute has anything to do with the RDF, so a file whose metadata is otherwise
        // conforming fails this requirement on its own.
        if framing_cut
            && let Some(packet) = self.packet_headers.and_then(|headers| headers.packet(id))
        {
            self.count_framing(id, applied);
            return Some(metadata_stream(&stream.dict, packet));
        }
        None
    }

    /// Counts the restatement of decoded data that another writer of the stream at `id` carried.
    fn count_decoded_data(&self, id: ObjectId, applied: &mut BTreeMap<Rewrite, usize>) {
        if self.wants(Rewrite::AsciiDataAsDecoded)
            && self
                .ascii_data
                .is_some_and(|restated| restated.at.contains_key(&id))
        {
            count(applied, Rewrite::AsciiDataAsDecoded);
        }
        if self.wants(Rewrite::DamagedDataAsDecoded)
            && self
                .damaged_data
                .is_some_and(|restated| restated.at.contains_key(&id))
        {
            count(applied, Rewrite::DamagedDataAsDecoded);
        }
    }

    /// Counts the rewrites a font program restated to follow its format's specification carries:
    /// it is made from what the metrics route, or else the refiling, writes at the object, so the
    /// branch that writes it writes their edits too (ADRs 7277 and 7325).
    fn count_carried(&self, id: ObjectId, applied: &mut BTreeMap<Rewrite, usize>) {
        if let Some(metrics) = self.metrics
            && metrics.at.contains_key(&id)
        {
            if self.wants(Rewrite::RestateFontMetrics) && metrics.horizontal.contains(&id) {
                count(applied, Rewrite::RestateFontMetrics);
            }
            if self.wants(Rewrite::RestateVerticalFontMetrics) && metrics.vertical.contains(&id) {
                count(applied, Rewrite::RestateVerticalFontMetrics);
            }
        } else if self.wants(Rewrite::FontProgramRefiled)
            && self
                .font_files
                .is_some_and(|refiled| refiled.faces.contains_key(&id))
        {
            count(applied, Rewrite::FontProgramRefiled);
        }
    }

    /// A content stream whose bytes one of the three content repairs wrote, with the edits every
    /// other rewrite makes to the dictionary of the same object.
    ///
    /// A repair of a content stream's bytes changes its `/Filter`, `/DecodeParms` and `/Length`
    /// and nothing else of its dictionary, and the dictionary still answers to every row that
    /// asks something of it: a form's `/Resources` may hold a font written directly inside it
    /// that `sites::cid_to_gid_maps` named the form a holder of (ADR 2722), and a form's own
    /// entries are `rewrite_xobject`'s. So the replacement's dictionary is given the same edits
    /// the stream's would have been given had its bytes crossed untouched (ADR 2860). Anything
    /// other than a stream is returned as it stands.
    fn with_its_dictionary_rewritten(
        &self,
        id: ObjectId,
        replacement: &Object,
        applied: &mut BTreeMap<Rewrite, usize>,
    ) -> Object {
        let Object::Stream(written) = replacement else {
            return replacement.clone();
        };
        let mut dict = self
            .rewrite_dictionary(id, &written.dict, applied)
            .unwrap_or_else(|| written.dict.clone());
        self.rewrite_xobject(&mut dict, applied);
        Object::Stream(std::sync::Arc::new(Stream {
            dict,
            data: written.data.clone(),
            decryption_failed: written.decryption_failed,
        }))
    }

    /// The image and form `XObject` keys ISO 19005 forbids.
    fn rewrite_xobject(
        &self,
        dict: &mut Dictionary,
        applied: &mut BTreeMap<Rewrite, usize>,
    ) -> bool {
        let mut changed = false;
        if self.subtype_is(dict, b"Image") {
            if self.wants(Rewrite::ImageAlternatesAndOpi) {
                for key in ["Alternates", "OPI"] {
                    if dict.remove(key).is_some() {
                        count(applied, Rewrite::ImageAlternatesAndOpi);
                        changed = true;
                    }
                }
            }
            // §8.9.5.1's Table 87 makes `/Interpolate` "[a] flag indicating whether image
            // interpolation shall be performed by a PDF processor", default false. Stating it
            // false says what ISO 19005 requires in the entry the file already has.
            if self.wants(Rewrite::InterpolationOff)
                && dict.get("Interpolate").is_some()
                && self.document.get_key(dict, "Interpolate") != Object::Boolean(false)
            {
                dict.insert(Name::new(&b"Interpolate"[..]), Object::Boolean(false));
                count(applied, Rewrite::InterpolationOff);
                changed = true;
            }
        }
        if self.subtype_is(dict, b"Form") {
            if self.wants(Rewrite::FormOpi) && dict.remove("OPI").is_some() {
                count(applied, Rewrite::FormOpi);
                changed = true;
            }
            if self.wants(Rewrite::FormPostScript) {
                if dict.remove("PS").is_some() {
                    count(applied, Rewrite::FormPostScript);
                    changed = true;
                }
                let is_postscript = self.subtype_is_named(dict, "Subtype2", b"PS");
                if is_postscript && dict.remove("Subtype2").is_some() {
                    count(applied, Rewrite::FormPostScript);
                    changed = true;
                }
            }
        }
        changed
    }

    /// One stream decoded through the filters this tree reads and re-encoded as one
    /// `FlateDecode`, where its chain names `LZWDecode`.
    ///
    /// `None` where the stream does not name that filter, or where [`reencoded_through_flate`]
    /// cannot re-encode it. Every one of those leaves the requirement failed, which the output's
    /// own verdict then reports rather than this function guessing.
    fn reencode(&self, stream: &Stream, dict: &Dictionary) -> Option<Object> {
        let is_lzw =
            |filter: &Vec<u8>| filter.as_slice() == b"LZWDecode" || filter.as_slice() == b"LZW";
        let chain = chain_of(self.document, &stream.dict);
        // An image codec after the LZW stage would leave its bytes inside the new outer filter,
        // which is right — but the LZW stage has to be one of the ones that was decoded, or
        // nothing has been fixed.
        let decoded = decoded_stages(&chain);
        if !chain.get(..decoded)?.iter().any(is_lzw) {
            return None;
        }
        reencoded_through_flate(self.document, stream, dict, Cut::Refused)
    }

    /// The content stream `super::super::hexadecimal` repaired for this object, where it repaired one.
    fn hexadecimal_repair(&self, id: ObjectId) -> Option<Object> {
        if !self.wants(Rewrite::HexadecimalDigitCompleted) {
            return None;
        }
        self.hexadecimal
            .and_then(|completed| completed.at.get(&id))
            .cloned()
    }
}

/// Whether a stage that stopped before its end-of-data may still be re-encoded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Cut {
    /// Every stage must reach its end-of-data, as `LZWDecode`'s re-encoding requires.
    Refused,
    /// An `ASCIIHexDecode` or `ASCII85Decode` stage may stop before its marker, and what it
    /// decoded is what is written (`doc/adr/3462`); every other stage must still end whole.
    AsciiAdmitted,
    /// Any stage may report damage, and what this reader decoded through it is what is written:
    /// section 5.1's restatement of a damaged stream (`super::super::base_standard`, ADR 3522).
    DamageAdmitted,
}

/// How many of a chain's stages are decoded before it is re-encoded: every one in front of the
/// first image codec, whose bytes stay inside the new outer filter.
fn decoded_stages(chain: &[Vec<u8>]) -> usize {
    chain
        .iter()
        .position(|filter| pdf_syntax::filter::is_image_codec(filter))
        .unwrap_or(chain.len())
}

/// One stream decoded through every stage in front of its first image codec and re-encoded as
/// one `FlateDecode`, with `dict`'s other entries and the image codec's stages kept.
///
/// `None` where the re-encoding cannot be done without changing what the file refers to — an
/// external or undecryptable stream, a chain whose `/Filter` is not a name or an array of names,
/// a `/DecodeParms` entry that names another object, a stage this tree does not decode, or a
/// stage whose bytes are in doubt beyond what `cut` admits. With [`Cut::AsciiAdmitted`] an ASCII
/// stage that ran out before its marker hands on what it decoded; a stage after it that then
/// reports damage of its own still answers `None`, because its bytes are no longer the file's.
pub(crate) fn reencoded_through_flate(
    document: &pdf_syntax::Document,
    stream: &Stream,
    dict: &Dictionary,
    cut: Cut,
) -> Option<Object> {
    if document.is_external(stream) || stream.decryption_failed {
        return None;
    }
    let chain = chain_of(document, &stream.dict);
    let names = filter_names(dict)?;
    if names.len() != chain.len() {
        return None;
    }
    let stop = decoded_stages(&chain);
    let mut whole = true;
    let data = each_stage_in_front_of_the_codec(document, stream, |filter, damage| {
        let admitted = match cut {
            Cut::Refused => false,
            Cut::AsciiAdmitted => {
                damage == Some(pdf_syntax::Damage::Truncated)
                    && matches!(
                        filter,
                        b"ASCIIHexDecode" | b"AHx" | b"ASCII85Decode" | b"A85"
                    )
            }
            Cut::DamageAdmitted => true,
        };
        if !admitted && damage.is_some_and(pdf_syntax::Damage::questions_the_bytes) {
            whole = false;
        }
    })
    .ok()?;
    if !whole {
        return None;
    }
    let parms = decode_parms(dict, names.len())?;
    if parms
        .get(..stop)
        .unwrap_or_default()
        .iter()
        .any(|value| holds_reference(value, 0))
    {
        return None;
    }
    let encoded = flate_encode(&data, COMPRESSION_LEVEL)?;
    Some(Object::Stream(std::sync::Arc::new(Stream {
        dict: with_flate(dict, &names, &parms, stop, encoded.len()),
        data: encoded.into(),
        decryption_failed: false,
    })))
}

/// `data` written as one `FlateDecode` stream under `dict`, with every filter and every parameter
/// dictionary `dict` names gone: the prefix a content stream's window drew where the whole decode
/// refuses the data, which [`reencoded_through_flate`] cannot decode again
/// (`super::super::base_standard`, ADR 6430). The bytes are past every stage the stream names, and
/// a content stream has no image codec to keep.
///
/// `None` where the encoder fails.
pub(crate) fn written_through_flate(dict: &Dictionary, data: &[u8]) -> Option<Object> {
    let encoded = flate_encode(data, COMPRESSION_LEVEL)?;
    Some(Object::Stream(std::sync::Arc::new(Stream {
        dict: with_flate(dict, &[], &[], 0, encoded.len()),
        data: encoded.into(),
        decryption_failed: false,
    })))
}

/// A stream's data decoded through every stage in front of its first image codec, `each` told
/// each stage's filter name and the damage it reported; the first stage's refusal where one refuses
/// the data.
///
/// The one walk of a chain both [`reencoded_through_flate`] and section 5.1's search for a damaged
/// stream make (`super::super::base_standard`), so that the stream the search names is the one the
/// re-encoding reads.
pub(crate) fn each_stage_in_front_of_the_codec(
    document: &pdf_syntax::Document,
    stream: &Stream,
    mut each: impl FnMut(&[u8], Option<pdf_syntax::Damage>),
) -> Result<std::sync::Arc<[u8]>, pdf_syntax::FilterRefusal> {
    let chain = chain_of(document, &stream.dict);
    let mut data: std::sync::Arc<[u8]> = stream.data.to_arc();
    // One budget across the chain's stages, as the reader's own chain spends it (ADR 3949).
    let mut budget = pdf_syntax::filter::ChainBudget::new(document.limits());
    for (index, filter) in chain.iter().enumerate().take(decoded_stages(&chain)) {
        let stage = budget.decode_stage(
            filter,
            &data,
            parms_at(document, &stream.dict, index).as_ref(),
        )?;
        each(filter, stage.damage);
        data = stage.data;
    }
    Ok(data)
}

/// The form `XObject` a PostScript `XObject` is written as: §8.10's form with an empty content
/// stream and an empty `/BBox`, which paints nothing wherever a `Do` invokes it (`doc/adr/2115`).
pub(super) fn drawing_nothing() -> Object {
    let mut dict = Dictionary::new();
    dict.insert(
        Name::new(&b"Type"[..]),
        Object::Name(Name::new(&b"XObject"[..])),
    );
    dict.insert(
        Name::new(&b"Subtype"[..]),
        Object::Name(Name::new(&b"Form"[..])),
    );
    dict.insert(
        Name::new(&b"BBox"[..]),
        Object::Array(vec![Object::Integer(0); 4].into()),
    );
    dict.insert(Name::new(&b"Length"[..]), Object::Integer(0));
    Object::Stream(std::sync::Arc::new(Stream {
        dict,
        data: Vec::new().into(),
        decryption_failed: false,
    }))
}

#[cfg(test)]
mod tests {
    use pdf_syntax::filter::FilterRefusal;
    use pdf_syntax::serialize::flate_encode;
    use pdf_syntax::{Document, Limits, ObjectId};

    use super::each_stage_in_front_of_the_codec;

    /// What a chain's innermost stage emits.
    const STAGE: usize = 64 * 1024;

    /// A file whose object 4 is `stream` under `dict`, opened with `max_stream_len` as its bound.
    fn document_with_stream(dict: &str, stream: &[u8], max_stream_len: usize) -> Document {
        let mut out = b"%PDF-1.7\n".to_vec();
        let mut offsets = Vec::new();
        for chunk in [
            "1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n",
            "2 0 obj\n<< /Type /Pages /Count 1 /Kids [3 0 R] >>\nendobj\n",
            "3 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 10 10] >>\nendobj\n",
        ] {
            offsets.push(out.len());
            out.extend_from_slice(chunk.as_bytes());
        }
        offsets.push(out.len());
        out.extend_from_slice(
            format!("4 0 obj\n<< {dict} /Length {} >>\nstream\n", stream.len()).as_bytes(),
        );
        out.extend_from_slice(stream);
        out.extend_from_slice(b"\nendstream\nendobj\n");
        let table = out.len();
        out.extend_from_slice(b"xref\n0 5\n0000000000 65535 f \n");
        for offset in offsets {
            out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
        }
        out.extend_from_slice(
            format!("trailer\n<< /Size 5 /Root 1 0 R >>\nstartxref\n{table}\n%%EOF\n").as_bytes(),
        );
        let limits = Limits {
            max_stream_len,
            ..Limits::default()
        };
        Document::open_with_limits(out, limits).expect("the file is well formed")
    }

    /// Two `FlateDecode` stages over [`STAGE`] zeros: the inner a stored-block zlib stream, so
    /// that each stage emits a little more than [`STAGE`] and the two together about twice it.
    fn two_flate_stages() -> Vec<u8> {
        let inner = flate_encode(&vec![0u8; STAGE], 0).expect("a stored zlib stream of zeros");
        flate_encode(&inner, 9).expect("a compressed zlib stream of stored blocks")
    }

    /// What the walk answers for object 4 of a two-stage chain opened under `bound`.
    fn walked_under(bound: usize) -> Result<usize, FilterRefusal> {
        let document = document_with_stream(
            "/Filter [/FlateDecode /FlateDecode]",
            &two_flate_stages(),
            bound,
        );
        let object = document.get(ObjectId::new(4, 0));
        let stream = object.as_stream().expect("object 4 is the stream");
        each_stage_in_front_of_the_codec(&document, stream, |_, _| {}).map(|data| data.len())
    }

    /// **A chain whose two stages each fit the bound, but whose sum does not, is refused as
    /// too large under the chain's bound**: ISO 32000-2 §7.3.8.2 Table 5 makes each stage's output
    /// the next one's input, so the chain is the work, and the walk spends the one budget the
    /// reader's own chain does (ADR 3949). Charged per stage, both fit and the walk answers
    /// [`STAGE`] bytes.
    #[test]
    fn a_chain_whose_stages_together_pass_the_bound_is_refused_though_each_fits() {
        let bound = STAGE * 3 / 2;
        assert_eq!(
            walked_under(bound),
            Err(FilterRefusal::TooLarge { limit: bound })
        );
    }

    /// The control: the same chain under a bound that holds both stages is walked whole.
    #[test]
    fn a_chain_whose_stages_together_fit_is_walked_whole() {
        assert_eq!(walked_under(STAGE * 4), Ok(STAGE));
    }
}
