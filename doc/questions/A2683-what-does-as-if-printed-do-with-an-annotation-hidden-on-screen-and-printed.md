Status: complete
Given: 2026-12-22, in conversation — transcribed by the round
Owes: add the fourth annotation flag shape `hidden-on-screen` (`NoView` and `Print` set, `Hidden` clear) as a configurable site entry offering `preserve` (keep the annotation with `NoView` cleared) or `discard` (remove it), and configure both shipped profiles (`as-if-printed` and `as-shown`) to answer `preserve` (showing the annotation and reporting the change per annotation and in `xmpMM:History` as in A2551) (acting round)

> Q2683: these profiles are just configurations of what is allowed to be lost.  In the configuration file there must be an entry for this situation with a mitigation.  And the mitigation is either to show it, or to lose it.  I think we should show it in both profiles.

Reading: adopts the fourth flag shape `hidden-on-screen` (`NoView` and `Print` set, `Hidden` clear) as a configurable entry in the profile configuration files offering `preserve` (show it, clearing `NoView`) or `discard` (remove it), and overrules Q2683's recommendation for `as-shown`: **both** `as-if-printed` and `as-shown` answer `hidden-on-screen` with `preserve` (clearing `NoView` so the annotation is shown and kept, reported per annotation and in `xmpMM:History` as for `hidden-on-hover` in A2551).
