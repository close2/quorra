Status: complete
Given: 2026-12-18, in conversation — transcribed by the round
Owes: bisect the rise of `doc/PDF20_AN001-BPC.pdf`'s `peak_anon_mib` on `main` from the 5.8 MiB baseline to the ~6.2 MiB current reading, then widen the band in `doc/checks/launch-path.toml` (five quiet runs of `main`, allocation rule) if the rise is accounted for (acting round)

> Q2517: your reccomendation

Reading: adopts Q2517's recommendation — *"2, then 1 if the rise is accounted for."* First bisect what raised `doc/PDF20_AN001-BPC.pdf`'s `peak_anon_mib` on `main` from the 4.879–5.785 MiB range (rounds 2259–2266) to the ~6.0–6.4 MiB `main` now reads while keeping the `4.0 .. 6.5` band in place; once the rise is accounted for, widen the band from five quiet runs of `main` under `doc/checks/launch-path.toml`'s allocation rule (~`5.5 .. 7.0`).
