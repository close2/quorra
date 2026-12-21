# `pdf-model`'s examples: two programs to learn from, and the instruments

**Start with these two.** Each is a whole program a student can read in one sitting and run on a
file of their own, and the teaching walks under `doc/teaching/` run them:

| program | what it shows | run |
|---|---|---|
| [`render_at.rs`](render_at.rs) | a page opened, interpreted and drawn to a PNG at a chosen scale | `cargo run -p pdf-model --example render_at -- <file.pdf> <page> <scale> <out.png>` |
| [`readback.rs`](readback.rs) | what one page's text reads back as, §9.10.2's answer for every code it showed | `cargo run -p pdf-model --example readback -- <file.pdf> [page]` |

**Everything else here is an instrument**, not an example: a census over a corpus, a cost or a
price probe, a callgrind driver, a dump. Each exists because a decision was measured with it, and
its first doc line says which measurement. Most say so in their names — a `_census`, `_cost`,
`_price` or `_probe` suffix, a `callgrind_` prefix — and the rest are named for what they measure
(`compare_rasters`, `parallel_sweep`, `raster_digest`, `window_lexer_spike` and their like).
`open_one.rs` is the diagnostic that isolates one pathological file in a process that can be
killed.

They stay in `examples/` rather than a directory of their own because `cargo run --example` is
how Cargo runs a program that is not the product, and the records that cite them must keep working
(ADR 9254).
