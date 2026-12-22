Status: complete
Given: 2026-12-22, in conversation — transcribed by the round
Owes: for `graphics/destination-profile-class-and-colour-space` where this reader draws through the producer's profile: (1) under `preserve` (option 2), move valid ICC.1-class profiles (such as `scnr`) to `DefaultRGB`/`DefaultGray`/`DefaultCMYK` in page resources and give the output intent the supplied or shipped replacement, refusing (`stop`, option 3) non-ICC.1 classes (such as `xxxx`) under `no-data-loss`; (2) build the configurable direct-replacement mitigation (option 1 / `discard`, keeping the rejected profile attached at 4f/4e and reported everywhere) and enable the site in `doc/profiles/as-shown.toml` and `doc/profiles/as-if-printed.toml` so both convert rather than refuse (while `no-data-loss` refuses non-ICC.1 classes) (acting round)

> Q2659: option 2 with fallback option 3 sounds only good, if there is a mitigation option, which still allows conversion (unless I misunderstood the question)
>
> I thought that our profiles are just config files where every way a conversion can fail has an option which remedy (if the profiles wants a remedy) is written.
> In that case I would by default set a mitigation for the colors which will not refuse for as shown and as printed but will refuse for no-data-loss.

Reading: confirms that shipped profiles are configuration files (`doc/profiles/*.toml`) choosing per-site remedies, and adopts Q2659's option 2 together with a configurable replacement mitigation (option 1) for non-ICC.1 classes:
- **Valid ICC.1 class** (e.g. `scnr` on `6-2-3-t03-fail-a`): move the producer's profile to `DefaultRGB`/`DefaultGray`/`DefaultCMYK` in the page resources and put the supplied/shipped profile in the output intent (option 2, preserving rendered colours with zero pixel shift).
- **Non-ICC.1 class** (e.g. `xxxx` on `6-2-2-t03-fail-a`, which cannot be written as an `ICCBased` default colour space): provide direct replacement (option 1 / `discard`, keeping the rejected profile attached at 4f/4e and named in the report and `xmpMM:History`) as a configurable site remedy, configured by default in `as-shown` and `as-if-printed` so they convert rather than refuse, while `no-data-loss` refuses (option 3) when moving to a default colour space is not possible.
