# ffmpeg aac: al03_48 (14496-26 conformance) differs from its reference where the window sequence changes out of order

Status: **fixed upstream** (2026-12-24) — filed 2026-12-20 as https://code.ffmpeg.org/FFmpeg/FFmpeg/issues/27028,
closed on 2026-12-24 when PR https://code.ffmpeg.org/FFmpeg/FFmpeg/pulls/26811 merged. FFmpeg's bug
tracking has moved from Trac to Forgejo; the text below the line is the draft, and the filed body follows
the Forgejo template's headings (Summary of the bug, Steps to reproduce) with the same content.

**Upstream status (2026-12-24).** Fixed and closed: triaged with labels `bug`, `new`, `repro/yes` and
assigned to `Lynne`; Baptiste Coudurier (`bcoudurier`) added a fix commit (`avcodec/aac: respect unequal
window slopes ...`) referencing `#27028` to PR https://code.ffmpeg.org/FFmpeg/FFmpeg/pulls/26811, which
merged on 2026-12-24, closing `#27028`.

**Checked before drafting (2026-12-19).** No FFmpeg ticket mentions it: trac queries (and, on 2026-12-20, searches of code.ffmpeg.org's issues) over summaries and
descriptions for `window_sequence`, `EIGHT_SHORT_SEQUENCE`, `LONG_START_SEQUENCE`, `14496-26`,
`conformance`, `irregular`, `transition` and `overlap` return nothing about AAC windowing, and the open
`avcodec` AAC tickets are about other things; a web search of ffmpeg-devel finds only the 2011 LTP patch
that introduced the comment quoted below. The behaviour was reproduced on FFmpeg master `0fdbea2`
(minimal `--disable-everything` build with the native `aac` decoder, no x86 asm). The second decoder this
was found with, `rusty_aac`, fixed the same defect in 2.1.6 (Remade-With-Rust/remade_ffmpeg_rs#208/#209).
ISO/IEC 14496-3 is not held by this project, so the text quotes no clause of it.

---

**Title**: aac: output differs from the ISO/IEC 14496-26 reference (al03_48) for blocks whose window_sequence does not follow the previous one

**Summary**

`al03_48.mp4` from the ISO/IEC 14496-26 conformance bitstreams decodes to the reference WAV's
values (within 0.004 of a 16-bit LSB) for 361 of the 384 whole blocks compared, and differs by up to 2800
16-bit LSB in the other 23.
Every differing block is one whose `window_sequence` does not follow the previous block's in the
usual order. The cause looks to be `imdct_and_windowing`'s choice of the left window half from the
*previous* block's sequence as well as the current one's.

**Reproduce**

    base=https://standards.iso.org/ittf/PubliclyAvailableStandards/ISO_IEC_14496-26_2010_Bitstreams
    curl -O $base/DVD1/mpeg4audio-conformance/compressedMp4/al03_48.mp4
    curl -O $base/DVD2/mpeg4audio-conformance/referencesWav/al03_48.wav     # 24-bit PCM
    ffmpeg -i al03_48.mp4 -c:a pcm_s24le out.wav

AAC LC, 48 kHz, mono. Compare `out.wav` with the reference at a lag of 2048 samples (the decoder
delay; `out.wav` is 2048 samples longer because FFmpeg does not trim it), per 1024-sample block:

- 361 of 384 whole 1024-sample blocks within 0.004 LSB (of 16 bits);
- 23 blocks differ: access units 15, 30, 62, 63, 95, 126, 142, 143, 158, 159, 175, 190, 191, 207,
  238, 239, 254, 286, 303, 318, 319, 335, 350 — max error 2800 LSB, RMS over the stream 88.3 LSB.

The 23 are exactly the blocks `rusty_aac` 2.1.5 got wrong, and the numbers match to the digit, so two
independent decoders share this defect. Each differing block is one whose `window_sequence` is
ONLY_LONG or LONG_STOP followed by EIGHT_SHORT or LONG_STOP; LONG_START followed by ONLY_LONG or
LONG_START; or EIGHT_SHORT followed by ONLY_LONG or LONG_START (read from each access unit's
`ics_info`). (`rusty_aac`'s author reports that the other 401 LC conformance streams it decoded did not change with its
fix; FFmpeg was not run on them here.)

**Where**

`libavcodec/aac/aacdec_dsp_template.c`, `imdct_and_windowing` (and the `_768` and `_960` variants, the same
test at lines 448 and 513 of the same revision), lines 377–400 at `0fdbea2`:

    /* window overlapping
     * NOTE: To simplify the overlapping code, all 'meaningless' short to long
     * and long to short transitions are considered to be short to short
     * transitions. ... */
    if ((ics->window_sequence[1] == ONLY_LONG_SEQUENCE || ics->window_sequence[1] == LONG_STOP_SEQUENCE) &&
            (ics->window_sequence[0] == ONLY_LONG_SEQUENCE || ics->window_sequence[0] == LONG_START_SEQUENCE)) {
        vector_fmul_window(out, saved, buf, lwindow_prev, 512);
    } else {
        memcpy(out, saved, 448 * sizeof(*out));
        ... swindow_prev over 64 samples at offset 448 ...

The comment dates from the 2011 LTP patch. Any pair outside the first branch is treated as short-to-short:
the previous block's saved half is copied flat for 448 samples and cross-faded over 64, which is the
right half of a LONG_START or EIGHT_SHORT block. For a previous block that is ONLY_LONG or LONG_STOP
(whose `saved` is the unwindowed long half) followed by EIGHT_SHORT or LONG_STOP, that appears to give the
previous block a short right slope it was not coded with (read from the code, not confirmed by a patch), and symmetrically for LONG_START and EIGHT_SHORT
followed by a long-left block.

**What the reference does**

It matches a decoder that windows each half of a block by the block's *own* sequence: the left half of
the current block with the current sequence's left slope, the right half of the previous block with the
previous sequence's right slope (both slopes in the previous block's window_shape), and adds the two.
Where the two slopes have the same length (every regular transition) this is today's path, so nothing
else changes. That is how `rusty_aac` 2.1.6 now reads it: 0.004 LSB max against the reference on this
stream, all 23 blocks, and no other conformance stream changes (its fix is
https://github.com/Remade-With-Rust/remade_ffmpeg_rs/pull/209, `irregular_overlap` in `src/decode/synth.rs`).
That decoder's author cites ISO/IEC 14496-3 §4.6.11 for it; this report has not read the clause.

**Question**

Is the short-to-short simplification intended for streams that, like the conformance suite's `al03`
family (1024-sample frames, and `al03sf` with 960), change window sequence out of the usual order? If the
reference output is what FFmpeg is meant to reproduce, the overlap should follow each block's own
sequence in the else branch; `al03_*` streams are absent from FATE, so nothing guards it today.

(Not tested here: the `_768`/`_960` variants against `al03sf`, and the fixed-point decoder. The float
decoder was built and run.)
