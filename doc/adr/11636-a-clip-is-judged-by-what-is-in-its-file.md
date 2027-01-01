# 11636 — A clip is judged by what is in its file before it is played

Status: accepted, 2027-01-01. Amends [3350](3350-viability-is-judged-for-the-player-a-clip-reaches.md), [3384](3384-an-mp4-clip-of-sound-alone-is-played-here.md) and [3538](3538-a-clip-s-pictures-are-timed-on-the-host-and-kept-on-the-device-the-sink-s-shared-half.md).
Code: `pdf_model::media::container::undecoded`.

## What was wrong

This program's own player took a clip by Table 285's `/CT` alone. The type names a container: a WAVE file can hold ADPCM or MP3, an MP4 file MP3 or ALAC, and a film of type `video/mp4` HEVC or the fields of H.264. Such a clip was judged viable, and refused when it was played. So it was not played here, not handed to this machine's player, and not passed over for the next rendition, where §13.2.3.3 says "the first viable media rendition" is the one. For a film of fields the window even said that the clip was the other player's, and gave it to nobody.

## Decision

The judgement reads how the file says it is coded: the format tag of a WAVE file, the sample entry of an MP4 file's track, its MPEG-4 object type, whether it is in fragments, and for H.264 whether its pictures are fields. Where that is a way the confined media worker does not decode, the clip is judged as every other clip that is not ours: for this machine's player, at the level the reader set, with `/TF` and what must be honoured read for a player that is handed a file. The notes say which coding kept it from being played here.

It holds for a rendition and for §13.4's movie. A rich media annotation has no hand-off, and refuses such an asset with the coding in its sentence.

**Before and not after.** The other way is to let the player fail and then hand the file on. A person would then see a film begin and end, be asked about a player, and a selector would already have chosen wrongly.

**Fields are told by each picture.** `frame_mbs_only_flag` of 0 only allows fields, and x264 and some cameras state it over films that are all frames, which are decoded here as before. Where it is stated, the first slice header of each picture is read, a few bytes of each.

**A file that does not read as its type is left to the player**, which says what is wrong with it. So is a film whose pictures are decoded here and whose sound is not: its pictures are shown, and that it is silent is said.

## Cost

The file is undone from its filters once more, when a clip is judged and its type is one of ours; a press on a film of a hundred megabytes pays for that before it plays. The judgement reads headers in the process that reads the PDF, in safe Rust and bounded; no sample is decoded there.

A stream that changes to fields by parameter sets inside its samples (`avc3`) is still found only as it plays. It is refused by name, and no longer said to be anybody else's.
