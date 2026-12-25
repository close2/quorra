//! §7.4: a stream's filter chain run to the end, and the bounded cache of what it produced.

use std::sync::Arc;

use super::{DecodedStreamCache, Document, StreamRefusal, read, write};
use crate::filter::Decoded;
use crate::object::{Dictionary, Name, Object, Stream};
use crate::parser::Limits;
use crate::repair::{self, Cut, Site};
use crate::shared_bytes::SharedBytes;

impl Document {
    /// Returns a stream's decoded data.
    ///
    /// # Errors
    ///
    /// Returns `None` when a filter in the chain is not supported, rather than returning
    /// the encoded bytes. Handing back compressed data as if it were decoded would produce
    /// garbage that looks like a rendering bug. Also for a stream whose data lives in an
    /// external file — see [`Self::is_external`]. [`Self::decoded_stream_data_reported`] says
    /// which of [`StreamRefusal`]'s answers it was.
    #[must_use]
    pub fn decoded_stream_data(&self, stream: &Stream) -> Option<Arc<[u8]>> {
        // not a repair: a decline — the stream is refused, nothing stands in for its data, and
        //   `decoded_stream_data_reported` names the refusal for a caller that reports it.
        self.decoded_stream_data_reported(stream)
            .ok()
            .map(|decoded| decoded.data)
    }

    /// The same, naming what refused.
    ///
    /// The distinction a caller needs is [`crate::filter::FilterRefusal::TooLarge`]: a stream this reader
    /// *could* have decoded and declined to, which is a statement about the file rather than
    /// about this program's filter table. Reporting it as an unsupported filter would be the
    /// silent-fallback failure one layer up from the one ADR 0306 removed.
    ///
    /// The second distinction is [`Decoded::damage`], which is not a refusal at all: bytes
    /// came out, and they stop short of what the file says the stream is. ADR 0343.
    ///
    /// # Errors
    ///
    /// [`StreamRefusal`], whose variants are the reasons.
    pub fn decoded_stream_data_reported(&self, stream: &Stream) -> Result<Decoded, StreamRefusal> {
        self.decoded_under(stream, self.limits)
    }

    /// The same, decoding no more than `most` bytes to answer, for a reader that can use no more.
    ///
    /// [`Self::decoded_stream_data_reported`] decodes up to the document's own
    /// [`Limits::max_stream_len`], a gibibyte by default, and a reader whose own bound is far
    /// below that — an `ICCBased` profile's, a Type 4 program's — would otherwise inflate the
    /// whole gibibyte before asking its own question, and inflate it again on every reference,
    /// because the memo keeps no decode that large (review 2495's L03, ADR 5687).
    ///
    /// Past `most` the answer is [`crate::filter::FilterRefusal::TooLarge`] naming `most`, the
    /// refusal the document's own bound gives at its own figure, and it is not charged to the
    /// document's allowance for refused decodes: it is this caller's bound, not the file's. A
    /// decode the memo already holds is handed out as it is held, whatever its length, since
    /// holding it cost nothing more; a caller that must not read past `most` checks the length.
    ///
    /// # Errors
    ///
    /// [`StreamRefusal`], whose variants are the reasons.
    pub fn decoded_within(&self, stream: &Stream, most: usize) -> Result<Decoded, StreamRefusal> {
        let limits = Limits {
            max_stream_len: most.min(self.limits.max_stream_len),
            ..self.limits
        };
        self.decoded_under(stream, limits)
    }

    /// The first `most` bytes of a stream's decoded data, for a reader that uses no more.
    ///
    /// ISO 32000-2 §7.10.2 sets a Type 0 function's stream a floor and no ceiling — "The stream
    /// data shall be long enough to contain the entire sample array" — so bytes past the array
    /// are the file's and not an error, and refusing them would refuse a valid function. They are
    /// also bytes no reader of the array uses, so they are not decoded: a stream that inflates to
    /// a gibibyte costs its reader the array and no more (review 2495's L03, ADR 5687).
    ///
    /// A decode within `most` is the whole decode, by [`Self::decoded_within`]'s route and memo.
    /// Past it, a chain a window can run (`Self::pumping`) is run through one until `most`
    /// bytes have come out, and the rest is never decoded; a chain no window can run (a
    /// predicted stage) keeps `TooLarge`. The answer may be longer than `most` where the memo
    /// already held the whole decode, and shorter where the stream is.
    ///
    /// # Errors
    ///
    /// [`StreamRefusal`], whose variants are the reasons.
    pub fn decoded_prefix(&self, stream: &Stream, most: usize) -> Result<Decoded, StreamRefusal> {
        let too_large = match self.decoded_within(stream, most) {
            Err(
                refusal @ StreamRefusal::Filter {
                    why: crate::filter::FilterRefusal::TooLarge { .. },
                    ..
                },
            ) => refusal,
            answer => return answer,
        };
        let Some(pumpable) = self.pumping(stream) else {
            return Err(too_large);
        };
        let mut pump = crate::filter::Pump::new(
            pumpable.pumping,
            stream.data.clone(),
            self.limits.max_stream_len,
        );
        let mut data = vec![0u8; most];
        let mut filled = 0usize;
        let mut damage = None;
        // Every `Wrote` is progress (`Pump::pump` answers otherwise once nothing moves), and the
        // encoded bytes are finite, so the loop ends at `most` or at the stream's own end.
        while let Some(room) = data.get_mut(filled..).filter(|room| !room.is_empty()) {
            match pump.pump(room) {
                crate::filter::Pumped::Wrote(wrote) => filled = filled.saturating_add(wrote),
                crate::filter::Pumped::Ended(wrote) => {
                    filled = filled.saturating_add(wrote);
                    break;
                }
                crate::filter::Pumped::Damaged(wrote, found) => {
                    filled = filled.saturating_add(wrote);
                    damage = Some(found);
                    break;
                }
                // The chain's stages together reached the document's bound before `most` bytes
                // came out of it: the bound the whole-buffer attempt above already refused by.
                crate::filter::Pumped::TooLarge { .. } => return Err(too_large),
            }
        }
        data.truncate(filled);
        Ok(Decoded {
            data: data.into(),
            damage,
        })
    }

    /// The same, under bounds that need not be the document's.
    ///
    /// The one caller that passes anything else is [`Self::nested_content_source`], which asks
    /// for a decode no larger than the memo would keep — see there for why that is the whole of
    /// the routing rule. The bytes are the same bytes: a decode that succeeds under a smaller
    /// bound is byte for byte the decode that succeeds under a larger one, so what it puts in
    /// the memo is what the memo would have held anyway.
    pub(super) fn decoded_under(
        &self,
        stream: &Stream,
        limits: Limits,
    ) -> Result<Decoded, StreamRefusal> {
        let chain = self.stated_chain(&stream.dict)?;
        self.decoded_chain(stream, chain, limits)
    }

    /// The same again, over a chain the caller has already read out of the dictionary.
    ///
    /// [`Self::nested_content_source`] has one in hand — [`Self::pumping`] read the same
    /// `/Filter` and the same `/DecodeParms` to decide the route — and reading them a second
    /// time here would resolve every indirect reference in both twice for one decode.
    pub(super) fn decoded_chain(
        &self,
        stream: &Stream,
        chain: Vec<(Vec<u8>, Option<Dictionary>)>,
        limits: Limits,
    ) -> Result<Decoded, StreamRefusal> {
        if stream.decryption_failed {
            return Err(StreamRefusal::DecryptionFailed);
        }
        if self.is_external(stream) {
            return Err(StreamRefusal::External);
        }
        if chain.is_empty() || self.states_no_data(stream) {
            return Ok(Decoded {
                data: self.unfiltered(&stream.data),
                damage: None,
            });
        }

        self.chain_over(&stream.data, chain, limits)
    }

    /// A stream's data with no filter to run, as the `Arc<[u8]>` a decode answers: the data
    /// itself where it is a whole buffer, and otherwise one copy out of the file, kept in the
    /// decoded memo so that a stream asked for again is not copied again (ADR 4593).
    ///
    /// The memo is what keeps a page that draws one unfiltered stream many times — a Type 3
    /// glyph's procedure, a tiling's cell — at one copy per stream rather than one per draw.
    pub(super) fn unfiltered(&self, data: &SharedBytes) -> Arc<[u8]> {
        // A whole shared slice is handed out as it is, and a memo entry for it would hold the
        // same bytes twice and charge them twice.
        if let Some(whole) = data.whole_slice() {
            return whole;
        }
        if let Some(Ok(held)) = write(&self.decoded).get(data, &[], usize::MAX) {
            return held.data;
        }
        let decoded = Decoded {
            data: data.to_arc(),
            damage: None,
        };
        write(&self.decoded).put(data, Vec::new(), &decoded);
        decoded.data
    }

    /// Runs one filter chain over one buffer, through [`super::cache::DecodedStreams`].
    ///
    /// **The one place a chain is run, so that the two callers cannot memoise it differently.**
    /// [`Self::decoded_under`] asks for a stream's whole `/Filter`; [`Self::image_stream`] asks
    /// for the part of it in front of an image codec, which is the same kind of work over the
    /// same bytes and was the one filter chain in this crate with no memo at all (ADR 0585).
    ///
    /// The chain is passed by value because the memo keeps it: it is half of what identifies a
    /// decode, and [`super::cache::DecodedEntry::chain`] compares it on every hit.
    ///
    /// **One entry per range of a buffer, and a second chain over the same range replaces the
    /// first.**
    /// That is [`super::cache::DecodedStreams::held`]'s key rather than a decision made here, and no shipped
    /// path asks both of one stream: an image `XObject`'s bytes reach this by the image route
    /// and a font program's, an `ICCBased` profile's and a content stream's by the other.
    /// `pdf_model::thumbnail::significant` builds the one second `Stream` over another's `data`
    /// and leaves `/Filter` untouched, so its chain is equal and it *shares* the entry.
    pub(super) fn chain_over(
        &self,
        encoded: &SharedBytes,
        chain: Vec<(Vec<u8>, Option<Dictionary>)>,
        limits: Limits,
    ) -> Result<Decoded, StreamRefusal> {
        if let Some(held) = write(&self.decoded).get(encoded, &chain, limits.max_stream_len) {
            return held;
        }
        // **Past the document's allowance for thrown-away work, a chain is refused before it
        // runs** (`doc/questions/A1711`, ADR 4463). Whether a chain will be refused is known only
        // by running it — `TooLarge` is answered at the bound — so the chain the allowance stops
        // is every one the memo does not already hold. A valid document never gets here: its
        // decodes succeed, and a success is never charged.
        if let Some(cut) = read(&self.refused_decodes).exhausted {
            self.record_cut(cut);
            return Err(StreamRefusal::Cut(cut));
        }

        // The first stage reads the encoded bytes where they are, a view of the file (ADR 4593);
        // each later stage reads the one before's output.
        let mut data: Option<Arc<[u8]>> = None;
        // The *first* damage in the chain is the one kept, because it is the one that caused
        // the rest: a stage fed a truncated prefix has no way to end well either, and naming
        // the last stage's complaint would describe the symptom rather than the file. A missing
        // framing changed no byte and causes nothing, so it gives way (`Damage::in_a_chain`).
        let mut damage = None;
        let mut refused = None;
        let mut budget = crate::filter::ChainBudget::new(limits);
        for (filter, parms) in &chain {
            // not a repair: no stage has run yet, so the first reads the encoded bytes themselves.
            match budget.decode_stage(filter, data.as_deref().unwrap_or(encoded), parms.as_ref()) {
                Ok(stage) => {
                    data = Some(stage.data);
                    damage = crate::filter::Damage::in_a_chain(damage, stage.damage);
                }
                Err(why) => {
                    // Data a filter finds corrupt, or parameters it cannot take, is the file's
                    // departure from §7.4; a filter this reader lacks, or a bound it keeps, is not.
                    if matches!(
                        why,
                        crate::filter::FilterRefusal::Corrupt
                            | crate::filter::FilterRefusal::Parameter { .. }
                    ) {
                        self.record_repair(&repair::STREAM_DATA_UNDECODABLE, Site::WholeFile);
                    }
                    refused = Some(StreamRefusal::Filter {
                        name: String::from_utf8_lossy(filter).into_owned(),
                        why,
                    });
                    break;
                }
            }
        }
        // The refusal is memoised for the same reason the bytes are, and it is the more
        // expensive of the two to reach: `FilterRefusal::TooLarge` is answered only after
        // inflating to the bound, so a stream refused on page one is a gibibyte per page
        // without this. ADR 0437.
        if let Some(why) = refused {
            write(&self.decoded).refuse(encoded, chain, &why, limits.max_stream_len);
            // `TooLarge` under a bound smaller than the document's is not a refusal of the file
            // but [`Self::nested_content_source`]'s routing probe, whose stream a window then
            // reads; only a refusal the document's own bound or the file's data made is charged.
            let probe = matches!(
                why,
                StreamRefusal::Filter {
                    why: crate::filter::FilterRefusal::TooLarge { .. },
                    ..
                }
            ) && limits.max_stream_len < self.limits.max_stream_len;
            if !probe {
                self.charge_refused_decode(budget.spent());
            }
            return Err(why);
        }
        // A stream is handed here without its object, so the site is the file: what a reader
        // of the log needs from this class is that some stream's data was cut short, and the
        // caller holding the object has `Decoded::damage` to say which.
        if damage.is_some() {
            self.record_repair(&repair::STREAM_DATA_DAMAGED, Site::WholeFile);
        }
        let decoded = Decoded {
            data: data.unwrap_or_else(|| encoded.to_arc()),
            damage,
        };
        write(&self.decoded).put(encoded, chain, &decoded);
        Ok(decoded)
    }

    /// Whether this document's allowance for refused decodes is spent, so that a stream not decoded
    /// already is refused without being tried (`doc/questions/A1711`, ADR 4463).
    ///
    /// What was decoded before it was spent is answered still, so from here on what a stream reads
    /// as depends on what was asked for first.
    #[must_use]
    pub fn refuses_to_decode(&self) -> bool {
        read(&self.refused_decodes).exhausted.is_some()
    }

    /// Charges `bytes` a refused chain decoded and threw away to this document's allowance, and
    /// records the cut where it runs out (`doc/questions/A1711`, ADR 4463).
    ///
    /// The chain that crosses the figure keeps its own refusal, which is what happened to it; the
    /// cut is what happens to the chains after it, so it is recorded once, here, and every chain
    /// [`Self::chain_over`] refuses with it records it again only as the same site.
    fn charge_refused_decode(&self, bytes: usize) {
        // not a repair: a count of this reader's own output, which saturates rather than wraps.
        let bytes = u64::try_from(bytes).unwrap_or(u64::MAX);
        let cut = {
            let mut account = write(&self.refused_decodes);
            if account.exhausted.is_some() {
                return;
            }
            match account.allowance.charge(bytes, Site::WholeFile) {
                Ok(()) => return,
                Err(cut) => {
                    account.exhausted = Some(cut);
                    cut
                }
            }
        };
        self.record_cut(cut);
    }

    /// What this document's decoded-stream cache is holding, and how it has been used.
    ///
    /// An instrument rather than something a reader draws with; `viewer-core/examples/find_cost`
    /// prints it after a sweep. See `super::cache::DecodedStreams` for what the numbers mean.
    #[must_use]
    pub fn decoded_streams(&self) -> DecodedStreamCache {
        read(&self.decoded).report()
    }

    /// Whether the file *states* that this stream holds nothing, ISO 32000-2 §7.3.8.1.
    ///
    /// > A stream shall consist of a dictionary followed by zero or more bytes bracketed between
    /// > the keywords stream (followed by newline) and endstream :
    ///
    /// So an empty stream is conforming, and Table 5's `/Filter` names the filters "that shall be
    /// applied in processing the stream data found between the keywords stream and endstream ".
    /// With no data found there, there is nothing for a filter to process and the decoded result
    /// is the empty sequence — which is *not* the same as a filter refusing its input, and the
    /// difference is a report a page either does or does not deserve. `FlateDecode` refuses zero
    /// bytes, because RFC 1950 gives a zlib stream a six-byte floor, so without this a page whose
    /// producer wrote `<< /Filter /FlateDecode /Length 0 >>` was reported as missing drawing that
    /// an empty part cannot be missing.
    ///
    /// **Both halves of the condition are load-bearing, and the second is the whole argument.**
    /// A stream *truncated* to nothing also arrives here holding no bytes: [`crate::Parser`]
    /// recovers a wrong `/Length` by searching for `endstream`, so a file cut off mid-stream
    /// yields an empty slice as readily as an empty stream does. §7.3.8.2 tells the two apart —
    ///
    /// > Every stream dictionary shall have a Length entry that indicates how many bytes of the
    /// > PDF file are used for the stream's data.
    ///
    /// — because a truncation leaves `/Length` stating a number the bytes do not support, and
    /// "\[a]ll of these constraints shall be consistent" is then false. Only a stated zero that the
    /// bytes agree with is silence the producer asked for. Two documents of the 5944 `SafeDocs`
    /// members on disk do this and two more are truncations; ADR 0266 names all four.
    ///
    /// Deliberately not applied on [`Self::image_stream`]'s path: §7.3.8.2 also says "streams are
    /// used to represent many objects from whose attributes a length can be inferred", and an
    /// image's `/Width`, `/Height` and `/BitsPerComponent` infer one, so for an image a stated
    /// zero contradicts the dictionary rather than agreeing with it.
    pub(crate) fn states_no_data(&self, stream: &Stream) -> bool {
        stream.data.is_empty()
            && self
                .get_key(&stream.dict, "Length")
                .as_integer()
                .is_some_and(|length| length == 0)
    }

    /// §7.4's chain as Table 5 states it: each filter beside its own `/DecodeParms`, every
    /// indirect value resolved.
    ///
    /// **So may every value inside a parameter dictionary be indirect**, and it is resolved here,
    /// once, so that no filter reads a `/Predictor` or a `/Columns` with a bare `get` and takes a
    /// reference for an absent entry. ISO 32000-2 §7.3.10:
    ///
    /// > Except where documented to the contrary, any object value may be a direct or an
    /// > indirect reference; the semantics are equivalent.
    ///
    /// A value that resolves to a stream (Table 12's `/JBIG2Globals`) stays the reference it
    /// was, because a stream is only ever read through [`Self::get_key`], which resolves it, and
    /// copying its dictionary into every stage's parameters would buy nothing.
    ///
    /// **Half of what identifies a decode**, the other half being the bytes — see
    /// [`super::cache::DecodedEntry::chain`] — so it is built in one place and the memo's key and
    /// the work the memo remembers come from the same call: an entry has to be keyed on all of
    /// what produced it.
    ///
    /// # Errors
    ///
    /// [`StreamRefusal::Chain`] where `/Filter` or `/DecodeParms` is stated in a form Table 5
    /// does not admit — see [`chain_of`] — and [`StreamRefusal::Cut`] where `/Filter` names more
    /// stages than [`MAX_FILTER_STAGES`], before any of them is read (ADR 5805).
    pub(crate) fn stated_chain(&self, dict: &Dictionary) -> Result<Chain, StreamRefusal> {
        let filter = self.get_key(dict, "Filter");
        self.stages_within_bound(&filter)?;
        let parms = self.get_key(dict, "DecodeParms");
        let chain = chain_of(&filter, &parms, |object| self.resolve(object))
            .inspect_err(|_| {
                self.record_repair(&repair::STREAM_DATA_UNDECODABLE, Site::WholeFile);
            })
            .map_err(StreamRefusal::Chain)?;
        // Table 5: an array of parameters "shall" match the array of filters entry for entry, and
        // a single dictionary goes with a single filter; `chain_of` pairs either as far as it
        // can.
        let matched = match &parms {
            Object::Array(items) => items.len() == chain.len(),
            Object::Dictionary(_) => chain.len() == 1,
            _ => true,
        };
        if !matched {
            self.record_repair(&repair::DECODE_PARMS_MISMATCHED, Site::WholeFile);
        }
        Ok(chain
            .into_iter()
            .map(|(filter, parms)| (filter, parms.map(|parms| self.with_values_resolved(parms))))
            .collect())
    }

    /// The filter names alone, in application order, as [`Self::stated_chain`] reads them.
    ///
    /// # Errors
    ///
    /// [`StreamRefusal`], as there.
    pub(crate) fn filter_chain(&self, dict: &Dictionary) -> Result<Vec<Vec<u8>>, StreamRefusal> {
        let filter = self.get_key(dict, "Filter");
        self.stages_within_bound(&filter)?;
        filter_names(&filter, |object| self.resolve(object)).map_err(StreamRefusal::Chain)
    }

    /// Refuses a `/Filter` naming more stages than [`MAX_FILTER_STAGES`], and records the cut on
    /// this document's channel (ADR 5805).
    ///
    /// Asked of the array's length before any element is resolved or copied, so the refusal costs
    /// nothing a longer array makes larger.
    fn stages_within_bound(&self, filter: &Object) -> Result<(), StreamRefusal> {
        let stages = stated_stages(filter);
        if stages <= MAX_FILTER_STAGES {
            return Ok(());
        }
        let cut = Cut {
            bound: &repair::FILTER_CHAIN_STAGES,
            at: Site::WholeFile,
            // not a repair: a length that does not fit in u64 saturates, and is past the bound
            // whichever figure it is read as.
            spent: u64::try_from(stages).unwrap_or(u64::MAX),
            limit: MAX_FILTER_STAGES_U64,
        };
        self.record_cut(cut);
        Err(StreamRefusal::Cut(cut))
    }

    /// `parms` with each indirect value replaced by the object it names, streams excepted, and
    /// each real of integral value by the integer it spells: every number in Tables 8, 11, 12 and
    /// 13 is typed as an integer (ADR 9716).
    fn with_values_resolved(&self, parms: Dictionary) -> Dictionary {
        let resolved: Vec<(Name, Object)> = parms
            .iter()
            .filter(|(_, value)| matches!(value, Object::Reference(_) | Object::Real(_)))
            .map(|(key, value)| {
                let value = self.read_as_integer(self.resolve(value), Site::WholeFile);
                (key.clone(), value)
            })
            // not a repair: a parameter whose value is a stream — `/JBIG2Globals`, Table 22 — is
            // read by its filter as the reference it is.
            .filter(|(_, value)| !matches!(value, Object::Stream(_)))
            .collect();
        let mut parms = parms;
        for (key, value) in resolved {
            parms.insert(key, value);
        }
        parms
    }
}

/// The most stages one `/Filter` chain may name, past which no stage of it is run (ADR 5805).
///
/// ISO 32000-2 §7.3.8.2 and Table 5 set no length on `/Filter`, so this figure is a choice and not
/// a reading. It is argued from what a stage costs: the pumped route allocates a window of
/// [`crate::filter::Pump`]'s link and a decoder engine for every stage but the last, so without a
/// cap a file of 2^20 three-byte names asks for gibibytes before a byte is decoded (review 2490,
/// N07). Table 6 names ten standard filters, and §7.4.1's own cascades are two stages long; a
/// chain of 64 has repeated a decoder dozens of times, which no producer's encoder needs, and
/// its links come to half a mebibyte.
pub const MAX_FILTER_STAGES: usize = 64;

/// [`MAX_FILTER_STAGES`] as the figure a [`Cut`] carries.
const MAX_FILTER_STAGES_U64: u64 = MAX_FILTER_STAGES as u64;

/// How many stages a `/Filter` value names, read from its shape alone: an array its length, a
/// name one, and an absent entry none. A value of any other type names one malformed entry, which
/// [`filter_names`] refuses by name.
pub(crate) fn stated_stages(filter: &Object) -> usize {
    match filter {
        Object::Null => 0,
        Object::Array(items) => items.len(),
        _ => 1,
    }
}

/// §7.4's chain as Table 5 states it: each filter's name beside its own parameter dictionary, in
/// application order.
pub(crate) type Chain = Vec<(Vec<u8>, Option<Dictionary>)>;

/// How a stream's `/Filter` or `/DecodeParms` fails to state a chain in Table 5's form.
///
/// ISO 32000-2 §7.3.8.2, Table 5: `/Filter` is "\[t]he name, or an array of zero, one or several
/// names, of filter(s) that shall be applied", and `/DecodeParms` is "\[a] parameter dictionary or
/// an array of such dictionaries, used by the filters specified by Filter, respectively", whose
/// array holds "either the parameter dictionary for that filter, or the null object". A chain
/// stated otherwise names no decode a reader can run as stated, and running what is left of it —
/// a chain with an element dropped, or no chain at all — hands back bytes the file did not state
/// as a whole decode (trap 5). So it is refused, by what is wrong with it. ADR 3274.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MalformedChain {
    /// `/Filter` is present and is neither a name nor an array.
    Filter,
    /// The `/Filter` array's element at `index` is not a name.
    FilterEntry {
        /// Its position in the array, from zero.
        index: usize,
    },
    /// `/DecodeParms` is present and is neither a dictionary, an array nor `null`.
    Parms,
    /// The `/DecodeParms` array's element at `index` is neither a dictionary nor `null`.
    ParmsEntry {
        /// Its position in the array, from zero.
        index: usize,
    },
    /// One `/DecodeParms` dictionary for a chain in which more than one filter takes parameters.
    ///
    /// Table 5: "If there are multiple filters and any of the filters has parameters set to
    /// nondefault values, `DecodeParms` shall be an array with one entry for each filter". Where
    /// only one filter of the chain takes parameters at all (Table 6's Parameters column), the
    /// dictionary can parameterise that filter and no other, and is read as its own; where two
    /// or more do, the file has not said which it is, and either answer would be a guess.
    SharedParms,
    /// A `/Crypt` stage at `index`, past the chain's first position.
    ///
    /// ISO 32000-2 §7.4.10: "The Crypt filter shall be the first filter in the Filter array
    /// entry." A chain that names it later — or names it twice — has not stated which bytes are
    /// ciphertext, and decrypting before the first stage would be a guess at what it meant
    /// (ADR 3987).
    CryptNotFirst {
        /// Its position in the array, from zero.
        index: usize,
    },
}

/// The filter names of a `/Filter` value, each element resolved by `resolve`.
///
/// # Errors
///
/// [`MalformedChain::Filter`] or [`MalformedChain::FilterEntry`].
pub(crate) fn filter_names(
    filter: &Object,
    resolve: impl Fn(&Object) -> Object,
) -> Result<Vec<Vec<u8>>, MalformedChain> {
    match filter {
        // §7.3.9: a null value is the entry omitted, and an omitted `/Filter` is no filter.
        Object::Null => Ok(Vec::new()),
        Object::Name(name) => Ok(vec![name.as_bytes().to_vec()]),
        Object::Array(items) => items
            .iter()
            .enumerate()
            .map(|(index, item)| match resolve(item) {
                Object::Name(name) => Ok(name.as_bytes().to_vec()),
                _ => Err(MalformedChain::FilterEntry { index }),
            })
            .collect(),
        _ => Err(MalformedChain::Filter),
    }
}

/// §7.4's chain of a `/Filter` and a `/DecodeParms` value, each filter beside the parameter
/// dictionary Table 5 gives it, elements resolved by `resolve`.
///
/// A `/DecodeParms` array shorter than the chain leaves the stages past its end their defaults,
/// as a `null` entry does. A single dictionary is the one filter's for a one-filter chain; for a
/// longer chain it is the dictionary of the one filter Table 6 gives parameters
/// ([`crate::filter::takes_parameters`]) and of no other, and refused where more than one takes
/// them ([`MalformedChain::SharedParms`], ADR 3274).
///
/// The cross-reference stream's route (§7.5.8.2's direct-only values) passes a `resolve` that
/// resolves nothing, so an indirect element there is not the name or dictionary it would have to
/// be.
///
/// # Errors
///
/// [`MalformedChain`], naming what Table 5 does not admit.
pub(crate) fn chain_of(
    filter: &Object,
    parms: &Object,
    resolve: impl Fn(&Object) -> Object,
) -> Result<Chain, MalformedChain> {
    let filters = filter_names(filter, &resolve)?;
    // §7.4.10: "The Crypt filter shall be the first filter in the Filter array entry." (ADR 3987)
    if let Some(index) = filters.iter().skip(1).position(|name| name == b"Crypt") {
        return Err(MalformedChain::CryptNotFirst {
            index: index.saturating_add(1),
        });
    }
    let parms: Vec<Option<Dictionary>> = match parms {
        Object::Null => Vec::new(),
        Object::Dictionary(shared) => {
            let mut taking = filters
                .iter()
                .enumerate()
                .filter(|(_, name)| crate::filter::takes_parameters(name))
                .map(|(index, _)| index);
            let owner = if filters.len() == 1 {
                Some(0)
            } else {
                match (taking.next(), taking.next()) {
                    (owner, None) => owner,
                    (_, Some(_)) => return Err(MalformedChain::SharedParms),
                }
            };
            (0..filters.len())
                .map(|index| (Some(index) == owner).then(|| shared.clone()))
                .collect()
        }
        Object::Array(items) => items
            .iter()
            .enumerate()
            .map(|(index, item)| match resolve(item) {
                Object::Null => Ok(None),
                Object::Dictionary(entry) => Ok(Some(entry)),
                _ => Err(MalformedChain::ParmsEntry { index }),
            })
            .collect::<Result<_, _>>()?,
        _ => return Err(MalformedChain::Parms),
    };
    // Each dictionary is moved to its stage rather than cloned a second time: this runs for every
    // stream a document decodes, `Document::open`'s cross-reference streams among them (ADR 3305).
    let mut parms = parms.into_iter();
    Ok(filters
        .into_iter()
        .map(|filter| (filter, parms.next().flatten()))
        .collect())
}
