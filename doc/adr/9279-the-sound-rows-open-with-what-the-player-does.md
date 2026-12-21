# 9279 — The sound rows open with what the player does

Status: accepted. Session 3135. Answers review 2389's S06. Clauses: ISO 32000-2 §12.6.4.9, §13.3.

## Context

`doc/questions/A946` brought audio decoded and presented by this program into scope, and the
quorra, GTK and Qt windows play a sound holding its own samples. The ledger notes of §12.6.4.9 and
§13.3 still opened with the exclusion that answer retired ("the playing is excluded", "whose entry
excludes the playing"), so a reader met the retired sentence before the one describing the player.

## Decision

Both notes open with what the code does: a sound holding its own samples is played by this
program, and a sound's file is handed to this machine's own player otherwise. The sentences that
said how the row came to be ("Since A946", "as before") are rewritten as what is.
`tools/conformance/tests/ledger_notes.rs`'s
`a_row_naming_the_sound_player_does_not_call_the_playing_excluded` holds every row naming
`viewer-host/src/sound.rs` to neither retired sentence.

## Consequences

The gate catches the two sentences and no paraphrase of them; a new paraphrase is a review's to
find, as with the rich media rows' list (ADR 4074).
