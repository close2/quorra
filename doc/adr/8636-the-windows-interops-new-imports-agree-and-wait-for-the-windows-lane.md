# 8636 — The Windows interop's revocation and settings imports agree with the header, and wiring them is the Windows lane's

Session 3053. Status: **accepted**. Finding 2474-G07 (answered, no code change). Context: RFC 0010 step N3a; review 2396-I01; `hosts/windows/Quorra.Interop/`; `crates/viewer-ffi/include/quorra.h`.

## What was asked

Whether the eight new imports (`quorra_revocation_locations`, `_location`, `_material`, `quorra_document_memo`, `quorra_annotation_author`, `quorra_save_fresh_copy`, `quorra_settings_accept_phased_out_suites`, `quorra_settings_real_time_revocation`) are right, given that the app calls none of them.

## Answer

Re-read on this branch, each import against `quorra.h` and the Rust definition: return `int32_t`/`int`, `cdecl`, `size_t` as `nuint`, `uint64_t` as `ulong`, `const char*` as UTF-8 `string?`, `bool` as `[MarshalAs(UnmanagedType.U1)]` — all eight agree, and `QUORRA_ACT_FETCH_REVOCATION` (26), `_SAVE_REVOCATION` (27), `QUORRA_OWED_PREFERENCES` (20) and `_FRESH_COPY` (21) equal the header's. None has a caller under `hosts/windows`; nor do 322 of the interop's 470 imports — the port is staged by RFC 0010, and the acts it does not take yet fall to `WindowAct`'s default arm, which says "not in this window yet (RFC 0010 step N3a)" out loud. That is a parity gap said, not a silence, and the code that closes it can only be built and run on the Windows machine. A sweep demanding a caller for every import would fail on 322 today and say nothing the default arm does not.

What stands, for the Windows lane, in order: review 2396-I01 (`LIST_OPENS`, `OPEN_FILE`, `OPEN_URI` read with an empty text, `QuorraWindow.cs`), then Shift+R's two acts through these imports.
