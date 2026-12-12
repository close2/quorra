# 7070 — A redaction's JPEG 2000 refusal names the budget only where the grid is past it

Session 2858. Status: **accepted**. Context: ADRs 1333, 2293, 2609; ADR 7053 §3's third item.
Code: `pdf-transform`'s `Walk::jpx_whole` and `past_the_sample_budget`. Test:
`a_jpx_image_the_decoder_refuses_within_the_budget_is_refused_in_the_decoders_words`.

`ImageError::Sandboxed` carries every refusal a worker that was reached can give: the budget, the
decoder rejecting the data, a timeout. `jpx_whole` gave all of them the budget's sentence, ending
with `--image-samples`, so a codestream the decoder could not parse sent the operator after a flag
that could never help. The worker's answer is one string (`SandboxError::Undecodable`), and typing
the budget's refusal across the pipe would change the protocol for one sentence. Instead, the
redaction reads `SIZ` itself (`pdf_model::jpeg2000::Headers`): the image area times `Csiz` is the
count the decoder checks against the budget before decoding, wherever no palette re-addresses the
components. If that count is past the budget, the budget's sentence is used; otherwise the
refusal is "the decoder said …" with the decoder's words. Both sentences quote the decoder's
words, so where a palette makes the two counts differ, the words still name the budget when it was
the cause.
