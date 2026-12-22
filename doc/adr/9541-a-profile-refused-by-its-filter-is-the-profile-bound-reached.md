# 9541 — A profile refused while it inflates is the profile bound reached

Session 3176. Status: **accepted** and **built**. Context: ISO 32000-2 §8.6.5.5; review 3170's C22; ADRs
5687, 5958, 6010. Code: `crates/pdf-colour/src/colour/parsing.rs` (`read_profile`),
`icc.rs` (`Overrun::inflating_past_a_profile`). Test: `pdf-model`'s `tests/hostile_functions.rs`,
`a_profile_refused_while_it_inflates_is_reported_with_its_alternate`.

## Decision

ADR 5958 has every bound a profile's reading reaches recorded and reported. ADR 5687 then stopped the
decode at `MAX_PROFILE`, so a compressed profile past it never reached the parser that would have named the
bound, and the space fell to its `/Alternate` in silence. `read_profile` answers the filter's `TooLarge` as
the overrun of `colour/icc-profile-bytes`, stating one byte more than the bound, which is all that is
known — as the type 4 program reader beside it does (ADR 6010). A stream that is damaged or has a filter
this reader lacks is still the file's defect and no cut.
