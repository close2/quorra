# 2969 — A rounding carries, and a path on a map is measured on the earth

An audit round, lane 6: queue Q039, review 2377's M01, M02, M03 and M05 (measurement and
geospatial) and review 2378's A07 (attachments). All five still held on main and are fixed; M05's
annotation half is answered.

- **M01** (ADR 7957): §12.9.2's walk pushed each unit before the last had rounded, so 2.999 ft under
  `[ft, in /F /F /D 8]` was "2 ft 12 in". The last leftover is rounded once, a rounding that reaches
  one `/C` is carried into the unit before and on, and the units it leaves at nothing are dropped
  (step c) on the rounded value). Test `a_rounding_in_the_last_unit_carries_into_the_units_before_it`.
- **M02** (ADR 7958, a choice): a geographic registration is fitted the shorter way round the earth,
  answers written within ±180°, a given position counted from the map's centre; a map naming both
  ±180° is a whole turn and read as stated. Test `a_registration_across_the_antimeridian_is_read_across_it`.
- **M03** (ADR 7959, a choice): `Located::At::longitude` is east of Greenwich, the system's own plus
  its `PRIMEM`'s (`Geospatial::prime_meridian`), so "E" and "W" are true on a Paris or Ferro
  system. Test `a_position_on_a_ferro_system_is_counted_from_greenwich`.
- **M05** (ADR 7960, a choice): `Geographic` gains `length` and `area` — the geodesics between the
  points on the system's ellipsoid and the region they bound (`geospatial::surface`, `∮ G(φ) dλ` by
  Simpson along each geodesic) — carried over `quorra-confined`'s wire and written by
  `viewer_host::measuring` in `/PDU`'s linear and area units (the area unit is now read). An
  annotation's GEO measure is answered, not measured: `/LPTS`'s unit square belongs to a viewport or
  an XObject. Tests in `surface.rs`, `a_path_on_a_map_has_a_length_and_an_area_on_the_earth`,
  `a_path_on_a_map_states_its_length_and_area_in_the_preferred_units`.
- **A07** (ADR 7961): `hand_over` reads `decoded_stream_data_reported` and says a damage beside the
  bytes. Test `a_damaged_attachment_is_said_to_be_damaged_when_it_is_saved`.
- Ledger rows §12.9.2 and §7.11.4 `implemented`, §12.10.2 `departed` (A271), unchanged; their
  notes now state the carry, the antimeridian, Greenwich, the measured length and area, the damage.

**Gates.** `final.sh` on the final source (stamps equal at start and end): fmt 0, clippy 0, bins 0,
windows 0, nextest 0 (9268 passed, 85 skipped; audit-diff: failed 0, expected 0), doc 0, fuzz 0,
corpus 0, raster_golden 0, drawn_while_read 0. conf 100: this paragraph's placeholder alone; the
paragraph was written and conformance alone rerun on it: exit 0 (555 passed). Re-read whole and stamped:
the page walk's stage 7 (the confined measurement codec gained two fields; its text is unchanged).

**Left.** Nothing of Q039. M04, M06 and M07 of review 2377 are not this queue's.
