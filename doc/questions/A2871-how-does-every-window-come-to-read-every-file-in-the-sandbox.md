Status: complete
Given: 2026-12-27, in conversation — transcribed by the round
Owes: execute the A1128 confined-by-default migration across `quorra`, `quorra-qt`, `quorra-gtk`, and the C interface (Linux first, each window switched once measured): (1) delete `quorra-confined` and GTK's separate confined window once the ordinary windows provide confined mode (keeping `--confined` accepted); (2) grant confined windows host system fonts by default without prompting, with an option to turn it off (and C ABI leaving it off unless caller opts in); (3) require the worker binary beside the C ABI by default with an explicit unconfined call and a new C ABI version; (4) move the small-file open band by the re-measured confinement overhead (keeping page-turn bands unchanged) (acting rounds)

> q2871 agreed

Reading: adopts all four recommendations of Q2871:
1. Delete `quorra-confined` and GTK's separate confined window once unified, keeping `--confined` accepted.
2. Give confined windows host system fonts by default with an opt-out option, and leave it off by default in the C ABI until the caller enables it.
3. Require the worker binary beside the C ABI by default (with a separate unconfined call) under a new C ABI version.
4. Allow the small-file open band to move by the measured confinement overhead (~0.35–0.64 ms, re-measured before switching), leaving page-turn bands unchanged.
