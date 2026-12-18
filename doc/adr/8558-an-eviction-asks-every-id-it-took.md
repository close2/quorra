# 8558 — An eviction asks every id it took, and returns the first refusal

Session 3044. Status: **accepted**. Finding 2475-R05. Context: `crates/render-raster/src/cache.rs` (`evict_settled`), `present.rs` (`release_all`).

## What was wrong

`evict_settled` removed each entry from its map and then returned at the first `device.release` that refused, so every id after it was neither in the cache nor released, charged to the device's budget for its life.

## Decision

Every id is asked and the first refusal is kept and returned at the end, in both passes — `release_all`'s rule.

## Tests

`cache::entries::a_refused_release_leaves_none_of_the_others_held`: two outlines stored in two frames on a device whose budget is their bytes (measured first on a probe device), the older released behind the cache's back; the budget pass, oldest first, is refused on it and must still release the newer. Without the change 1848 bytes stayed charged. The unreachable pass walks a map's order and could not discriminate.
