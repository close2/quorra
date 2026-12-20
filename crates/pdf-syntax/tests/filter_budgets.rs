//! A `/Filter` chain spends one budget: [`Limits::max_stream_len`] bounds the bytes every stage
//! of the chain decodes, summed, rather than each stage's output alone (review 2307 S05, ADR
//! 3949).
//!
//! ISO 32000-2 §7.3.8.2's Table 5 has a stream's filters "specified in the order in which they
//! are to be applied", each stage's output the next stage's input, so a chain of n expanding
//! stages is n decodes; a bound charged per stage lets the chain cost n times the bound. Each
//! fixture is built here from bytes, the stored-block layers written by `flate_encode` at level 0
//! so that each stage emits the size the test names.

#![expect(
    clippy::expect_used,
    reason = "test code: a fixture that cannot be built must fail loudly"
)]

use pdf_syntax::filter::FilterRefusal;
use pdf_syntax::serialize::flate_encode;
use pdf_syntax::{Document, Limits, MAX_FILTER_STAGES, ObjectId, StreamRefusal};

/// What each stage of the three-stage chain emits.
const STAGE: usize = 4 * 1024 * 1024;

/// A file whose object 4 is `stream` under `dict`, with a classic table over its four objects.
fn file_with_stream(dict: &str, stream: &[u8]) -> Vec<u8> {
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
    out
}

/// Three `FlateDecode` stages, each emitting about [`STAGE`] bytes: the innermost decodes to
/// zeros, and the two around it are stored-block zlib streams of what they hold.
fn three_stage_chain() -> Vec<u8> {
    let innermost = vec![0u8; STAGE];
    let middle = flate_encode(&innermost, 0).expect("a stored zlib stream of zeros");
    let outer = flate_encode(&middle, 0).expect("a stored zlib stream of a stored one");
    flate_encode(&outer, 9).expect("a compressed zlib stream of stored blocks")
}

/// The refusal, or the decoded length, of object 4 under `max_stream_len`.
fn decode_under(max_stream_len: usize) -> Result<usize, StreamRefusal> {
    let bytes = file_with_stream(
        "/Filter [/FlateDecode /FlateDecode /FlateDecode]",
        &three_stage_chain(),
    );
    let limits = Limits {
        max_stream_len,
        ..Limits::default()
    };
    let document = Document::open_with_limits(bytes, limits).expect("the file is well formed");
    let object = document.get(ObjectId::new(4, 0));
    let stream = object.as_stream().expect("object 4 is the stream");
    document
        .decoded_stream_data_reported(stream)
        .map(|decoded| decoded.data.len())
}

/// **The chain's three stages together decode about three times [`STAGE`], and a bound of two
/// and a half times it refuses the chain, though each stage alone is under it.** The refusal
/// names the bound the document was opened with, because that is the budget the chain spent.
///
/// Calibrated per trap 13: with each stage charged against the whole bound again, every stage
/// fits and the decode returns the innermost stage's [`STAGE`] bytes.
#[test]
fn a_chain_whose_stages_together_pass_the_bound_is_refused_though_each_fits() {
    let bound = STAGE * 5 / 2;
    assert_eq!(
        decode_under(bound),
        Err(StreamRefusal::Filter {
            name: "FlateDecode".to_owned(),
            why: FilterRefusal::TooLarge { limit: bound },
        }),
        "the chain decoded past one budget"
    );
}

/// The control: the same chain under a bound that holds all three stages decodes whole.
#[test]
fn a_chain_whose_stages_together_fit_decodes_whole() {
    assert_eq!(decode_under(STAGE * 4), Ok(STAGE));
}

/// A file whose object 4 names `stages` `ASCIIHexDecode` stages over the hex of nothing.
fn chain_of_stages(stages: usize) -> Document {
    let filter = vec!["/AHx"; stages].join(" ");
    let bytes = file_with_stream(&format!("/Filter [{filter}]"), b">");
    Document::open(bytes).expect("the file is well formed")
}

/// **A `/Filter` naming more stages than [`MAX_FILTER_STAGES`] is refused by name, on the whole
/// route and on the pumped one, and the cut is on the document's channel** (review 2490, N07; ADR
/// 5805). The plant is one stage past the bound, so a reader that runs the chain however long it
/// is decodes it to nothing and hands that back as a whole decode.
#[test]
fn a_chain_past_the_stage_bound_is_refused_before_any_stage_runs() {
    let document = chain_of_stages(MAX_FILTER_STAGES + 1);
    let object = document.get(ObjectId::new(4, 0));
    let stream = object.as_stream().expect("object 4 is the stream");
    let past = |refusal: &StreamRefusal| {
        matches!(refusal, StreamRefusal::Cut(cut)
            if cut.bound.name == "syntax/filter-chain-stages"
                && cut.limit == u64::try_from(MAX_FILTER_STAGES).expect("64 fits")
                && cut.spent == cut.limit + 1)
    };
    let whole = document.decoded_stream_data_reported(stream);
    assert!(
        whole.as_ref().is_err_and(past),
        "the whole route ran the chain: {whole:?}"
    );
    let pumped = document.stream_source(stream);
    assert!(
        pumped.as_ref().is_err_and(past),
        "the pumped route ran the chain: {:?}",
        pumped.map(|_| ())
    );
    assert!(
        document
            .cuts()
            .iter()
            .any(|cut| cut.bound.name == "syntax/filter-chain-stages"),
        "the cut is not on the channel"
    );
}

/// The control: a chain at the bound is run.
#[test]
fn a_chain_at_the_stage_bound_is_run() {
    let document = chain_of_stages(MAX_FILTER_STAGES);
    let object = document.get(ObjectId::new(4, 0));
    let stream = object.as_stream().expect("object 4 is the stream");
    assert!(!matches!(
        document.decoded_stream_data_reported(stream),
        Err(StreamRefusal::Cut(_))
    ));
}

/// `[/FlateDecode /FlateDecode /ASCIIHexDecode]` whose `ASCIIHexDecode` input is `spaces` bytes of
/// white space and its EOD: §7.4.2 has the last stage ignore white space, so the chain decodes to
/// nothing while its middle stage inflates every one of those bytes.
fn white_space_behind_two_inflates(spaces: usize) -> Vec<u8> {
    let mut hex = vec![b' '; spaces];
    hex.push(b'>');
    let once = flate_encode(&hex, 9).expect("a zlib stream of white space");
    flate_encode(&once, 9).expect("a zlib stream of that one")
}

/// **The windowed route spends ADR 3949's one budget too** (review 2387 Y04, ADR 9041). A pumped
/// chain whose last stage emits nothing hands its reader nothing on every turn, so a bound over
/// what reaches the reader never comes; the pump charges every stage's output against the bound
/// it was made with and refuses the chain there, in a number of turns the bound sets.
///
/// Calibrated per trap 13: under the default bound the same chain runs to its end and decodes to
/// nothing, so the refusal is the budget's and not the chain's.
#[test]
fn a_pumped_chain_whose_last_stage_emits_nothing_is_refused_at_the_chains_bound() {
    use pdf_syntax::SharedBytes;
    use pdf_syntax::filter::{Pump, Pumped, Pumping, Stage};
    const SPACES: usize = 16 << 20;
    const BUDGET: usize = 4 << 20;
    let encoded = white_space_behind_two_inflates(SPACES);
    let run = |budget: usize| {
        let pumping = Pumping::of(vec![Stage::Inflate, Stage::Inflate, Stage::AsciiHex])
            .expect("a chain of three stages");
        let mut pump = Pump::new(pumping, SharedBytes::from(encoded.as_slice()), budget);
        let mut window = [0_u8; 4096];
        let mut turns = 0_usize;
        loop {
            turns = turns.saturating_add(1);
            match pump.pump(&mut window) {
                Pumped::Wrote(_) => {}
                ended => return (ended, turns),
            }
        }
    };
    let (ended, turns) = run(BUDGET);
    assert_eq!(ended, Pumped::TooLarge { limit: BUDGET });
    assert!(
        turns <= BUDGET / 1024,
        "{turns} turns spent a {BUDGET}-byte budget"
    );
    let (ended, _) = run(Limits::default().max_stream_len);
    assert_eq!(ended, Pumped::Ended(0), "the chain decodes to nothing");
}
