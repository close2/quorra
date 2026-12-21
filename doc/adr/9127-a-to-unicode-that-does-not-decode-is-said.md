# 9127 — A `/ToUnicode` that does not decode, or builds on a name not carried, is said

Session 3116. Status: **accepted, built** (`pdf-font`'s `loading.rs` `to_unicode`, `read_to_unicode`,
`Chain`; `repair.rs` `TO_UNICODE_NOT_DECODED`, `TO_UNICODE_USE_CMAP_UNKNOWN`; `pdf-archive`'s
`repairs.rs` maps both to the base standard; tests `pdf-font` `tests/hostile_cmaps.rs`
`a_to_unicode_that_does_not_inflate_is_named_not_decoded`, `a_base_that_does_not_inflate_is_named_and_the_map_kept`,
`a_use_cmap_naming_no_published_map_is_named`). Review 2492's U13. Clause: ISO 32000-2 §9.10.3.

## The question

`to_unicode` noted a `/ToUnicode` that is not a stream, a damaged map, a chain past its depth and a
cycle. A stream whose data did not decode — a filter's refusal, the decode budget's, a decryption's
— came back as an empty map from `read_to_unicode`, neither damaged nor truncated, so nothing was
noted; inside a chain a base that did not decode, or a `/UseCMap` name (or a `usecmap` operator where
the entry is silent) naming none of the maps this binary carries, was dropped the same way. The font
then read back by §9.10.2's later methods and no report could say why.

## The decision

The walk carries a `Chain` of what it met — the cycle as before, a stream that did not decode, a base
name not carried — and `to_unicode` notes each at the font's `/ToUnicode` entry under a class of its
own: `font/to-unicode-not-decoded` ("read as no map, and a chain reaching one as building on
nothing") and `font/to-unicode-use-cmap-unknown` ("read without building on it"). The decode is
asked through `decoded_stream_data_reported`, so every refusal counts; a refusal the syntax layer
also records as a cut stays on the channel as that cut. Both classes map to the base standard in the
validator: a stream whose filter refuses its bytes, and a `/UseCMap` naming none of Adobe's published
maps, describe no map §9.10.3 can read.

## Cost

Two classes and a three-flag struct in place of one flag.
