# 8029 — An image stream this reader declined is not called malformed

Session 2978. Status: **accepted**. Context: ADR 0306 (a bound's refusal kept apart from a corrupt
decode), ADR 3325 (the image report that tells the file's fault from this reader's), ADR 3273 (a
predicted stage is decoded whole), `doc/todo/10` §3. Ledger: §7.4.1.

## What was wrong

`pdf_model::image::dispatch::image_source` asked `Document::image_stream_reported` for the reason a
stream gave no samples and kept one bit of it: a filter that met bytes its grammar does not admit
became `ImageError::Malformed` with `NOT_WHAT_ITS_FILTER_ADMITS`, and **every other refusal became
`Malformed { detail: "stream did not decode" }`**. So an image whose `/FlateDecode` stage passed
`Limits::max_stream_len` was reported as `Im0: malformed image: stream did not decode` — the filter and
the bound gone, and the word *malformed* a claim about the file that the reader had not made.
Two readers of the sentence acted on it: the corpus walk's `an_image_refusal` classes "malformed image"
as `Whose::TheFile`, and the converter's `not_decoded` answers `Malformed` with
`NOT_THE_DICTIONARY_S_IMAGE`, a dictionary its codestream contradicts.

## The rule

ISO 32000-2 §7.4.1 has a filter "convert the information back to its original form". A decode this
reader stopped at its own bound had more of that form to give (`FilterRefusal::TooLarge`'s own
comment: "a corrupt stream gave everything it had, and this one had more to give"), and the same holds
for the refusals that are about this reader rather than the stream:

| refusal | variant | whose |
|---|---|---|
| `Filter { TooLarge { limit } }` | `NotDecoded`, "/F decoded past this reader's bound of N bytes" | this reader |
| `Filter { Unsupported }` | `NotDecoded`, "/F is not a filter this reader runs" | this reader |
| `Cut(cut)` | `NotDecoded`, the bound's name, spent and limit | this reader |
| `External` | `NotDecoded`, data in another file (§7.3.8.1) | this reader |
| `Filter { Corrupt }` | `Malformed`, `NOT_WHAT_ITS_FILTER_ADMITS` | the stream's bytes |
| `Filter { Parameter }`, `Chain`, `DecryptionFailed` | `Malformed`, as before | the stream as written |

`ImageError::NotDecoded { why }` is a new variant, `#[non_exhaustive]` already covering its users
outside the crate. The corpus walk's `an_image_refusal` places "its stream was not decoded" under
`Whose::ThisReader`; the converter's `not_decoded` reaches it through its wildcard, `NOT_DECODED`, which
is the honest sentence — no file of `pdf-archive-convert` changed.

**Only the decode a window cannot run reaches this.** An image behind no codec whose chain can be pumped
decodes as far as its grid and no further (ADR 5845), so the bound never refuses it; what reaches the
bound is a predicted stage (ADR 3273) or a chain in front of a codec. The test states the first.

## Held by

`pdf-model/tests/hostile_budgets.rs::an_image_past_its_stream_bound_is_declined_by_name_and_not_called_malformed`:
a 256 × 256 grey image under `/Predictor 12` (65 792 decoded bytes) against a bound of 16 384 is
reported exactly as `Im0: its stream was not decoded: /FlateDecode decoded past this reader's bound of
16384 bytes`, `is_a_fault_of_the_images_own_bytes` is false, and the same file under the default bound
draws one command and reports nothing. The exact-string assertion fails on the old mapping, whose
sentence was `Im0: malformed image: stream did not decode`.
