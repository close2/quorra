//! What a `/Predictor` value says (ISO 32000-2 §7.4.4.4): the TIFF predictor at 2, a PNG one from 10
//! up, and nothing at any other.

use pdf_syntax::{Document, ObjectId};

/// Two PNG rows of three columns: `Sub` (type 1) over 1, 1, 1 and `Up` (type 2) over 1, 1, 1,
/// which undo to 1, 2, 3 and 2, 3, 4.
const ROWS: [u8; 8] = [1, 1, 1, 1, 2, 1, 1, 1];

/// The stream of [`ROWS`], deflated, under `parms`, decoded by a document that holds it.
fn decoded(parms: &str) -> Option<Vec<u8>> {
    use std::io::Write as _;
    let mut deflate = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    deflate.write_all(&ROWS).ok()?;
    let data = deflate.finish().ok()?;
    let mut file = b"%PDF-1.7\n1 0 obj\n<< /Type /Catalog >>\nendobj\n".to_vec();
    file.extend_from_slice(
        format!(
            "2 0 obj\n<< /Length {} /Filter /FlateDecode /DecodeParms << {parms} >> >>\nstream\n",
            data.len()
        )
        .as_bytes(),
    );
    file.extend_from_slice(&data);
    file.extend_from_slice(b"\nendstream\nendobj\ntrailer\n<< /Root 1 0 R >>\n%%EOF\n");
    let document = Document::open(file).ok()?;
    let object = document.get(ObjectId::new(2, 0));
    let data = document.decoded_stream_data(object.as_stream()?)?;
    Some(data.to_vec())
}

/// ISO 32000-2 §7.4.4.4:
///
/// > For LZWDecode and FlateDecode , a Predictor value greater than or equal to 10 shall indicate
/// > that a PNG predictor is in use; the specific predictor function used shall be explicitly
/// > encoded in the incoming data.
///
/// So the rows' own types are read whatever the value from 10 up, one Table 10 does not list among
/// them (ADR 9910).
#[test]
fn every_value_from_ten_up_says_the_rows_state_their_png_predictor() {
    for value in [10, 12, 15, 16, 255] {
        assert_eq!(
            decoded(&format!("/Predictor {value} /Columns 3")),
            Some(vec![1, 2, 3, 2, 3, 4]),
            "/Predictor {value}"
        );
    }
}

/// Table 10 gives 3 to 9 no meaning and the clause's sentence starts at 10, so a stream stating one
/// is refused rather than handed on with its predictions in it.
#[test]
fn a_value_between_the_two_groups_says_nothing() {
    for value in [3, 9] {
        assert_eq!(decoded(&format!("/Predictor {value} /Columns 3")), None);
    }
}
