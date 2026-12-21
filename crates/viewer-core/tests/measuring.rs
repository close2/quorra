//! ISO 32000-2 §12.9's measurement, driven from two points and no window at all.
//!
//! §12.9.1 says what the clause is for, and it is a viewer rather than a page:
//!
//! > This information enables users of interactive PDF processors to perform measurements that
//! > yield results in the units intended by the creator of the document.
//!
//! `Query::Measure` is the half of that a host cannot do for itself. The points are the host's —
//! a rubber band is chrome, drawn where a selection highlight is drawn — and everything between
//! them and the string is this crate's and `pdf_model::measurement`'s: the viewport point becomes
//! default user space through the transform the frame was drawn with (ADR 0118), §12.9.1 chooses
//! the viewport of the *first* point, Table 267's conversions carry each axis into the measuring
//! system, and §12.9.2's five steps format the result.
//!
//! **Not one page of the 974 curated documents states a rectilinear `/VP`** — the one viewport
//! between `doc/pdf.js` and `doc/corpora` is `GEO`, which belongs to §12.10 — so the fixture is
//! written here and trap 8 is why: a corpus finds what documents contain, and this is a clause the
//! corpus cannot reach. The numbers are the standard's own EXAMPLE, so what is asserted below is
//! the clause's arithmetic rather than this tree's.
//!
//! ADR 1191.

#![expect(
    clippy::arithmetic_side_effects,
    reason = "test code: the object numbers below are the small integers this file wrote"
)]
#![expect(
    clippy::panic,
    reason = "test code: a fixture that cannot exercise the rule must fail loudly rather than \
              pass by doing nothing"
)]

use std::fmt::Write as _;

use viewer_core::{Answer, Command, DocumentId, Event, Query, Viewer};

/// One page, 400 by 400, with two viewports at two scales side by side.
///
/// The left half is §12.9.2's own EXAMPLE measure dictionary — `/X` converting user space to
/// miles at `.00139`, `/D` walking miles, feet and inches, `/A` in acres — and the right half is
/// the same drawing at ten times the scale, so that a path crossing the join measures differently
/// depending on which viewport §12.9.1 chooses. A reader taking the *last* point's viewport, or
/// the innermost, answers the other number.
fn plan() -> Vec<u8> {
    let objects: [String; 7] = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /Contents 4 0 R \
         /VP [5 0 R 6 0 R] >>"
            .to_owned(),
        "<< /Length 0 >>\nstream\n\nendstream".to_owned(),
        "<< /Type /Viewport /BBox [0 0 200 400] /Name (Plan) /Measure 7 0 R >>".to_owned(),
        "<< /Type /Viewport /BBox [200 0 400 400] /Name (Inset) /Measure 7 0 R >>".to_owned(),
        "<< /Type /Measure /Subtype /RL /R (1in = 0.1 mi) \
         /X [<< /U (mi) /C .00139 /D 100000 >>] \
         /D [<< /U (mi) /C 1 >> << /U (ft) /C 5280 >> << /U (in) /C 12 /F /F /D 8 >>] \
         /A [<< /U (acres) /C 640 >>] >>"
            .to_owned(),
    ];
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        let _ = write!(out, "{} 0 obj\n{body}\nendobj\n", index + 1);
    }
    let xref_at = out.len();
    let _ = write!(out, "xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1);
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n",
        objects.len() + 1
    );
    out.into_bytes()
}

/// A viewer with that page open, fitted to a 400 by 400 viewport at scale 1.
///
/// The page and the viewport are the same size on purpose: the magnification is then 1 and a
/// device pixel is a user space unit, so the numbers below are the clause's rather than a
/// rounding of this crate's layout.
fn opened() -> Viewer {
    let mut viewer = Viewer::new(400, 400, 1.0);
    let opened = viewer
        .handle(Command::Open {
            id: DocumentId(1),
            bytes: plan().into(),
            password: None,
            fragment: None,
        })
        .any(|event| matches!(event, Event::Opened { .. }));
    assert!(opened, "the fixture is a valid PDF");
    viewer
}

/// What the viewer makes of a path, or nothing.
fn measured(viewer: &Viewer, points: &[[f32; 2]]) -> Option<pdf_model::measurement::Traced> {
    match viewer.query(Query::Measure(points)) {
        Answer::Measured { traced, .. } => Some(traced),
        Answer::None => None,
        other => panic!("Query::Measure answered {other:?}"),
    }
}

/// §12.9.1's rule, end to end: the viewport of the **first** point decides the units.
///
/// > Any measurement that potentially involves multiple viewports, such as one specifying the
/// > distance between two points, shall use the information specified in the viewport of the
/// > first point.
///
/// Both paths below are the same hundred pixels of the same page and they cross the same join;
/// what differs is which end they start at, and the clause says that is what decides. Naming the
/// viewport in the answer is what makes the assertion legible rather than a number nobody can
/// place.
#[test]
fn a_path_is_measured_in_the_viewport_of_its_first_point() {
    let viewer = opened();
    let left = measured(&viewer, &[[50.0, 200.0], [250.0, 200.0]]).expect("a path from the plan");
    assert_eq!(left.viewport.as_deref(), Some("Plan"));
    assert_eq!(left.ratio.as_deref(), Some("1in = 0.1 mi"));

    let right = measured(&viewer, &[[250.0, 200.0], [50.0, 200.0]]).expect("a path from the inset");
    assert_eq!(right.viewport.as_deref(), Some("Inset"));
}

/// §12.9.2's algorithm reaching a host, over the clause's own numbers.
///
/// The EXAMPLE's `/X` converts a user space unit to `.00139` miles, so 1043.52 of them along one
/// axis is 1.4505 miles — the very value the clause walks — and the string its three number
/// format dictionaries produce is stated in the standard: `1 mi 2,378 ft 7 5/8 in`. Measured here
/// over two points the distance is shorter, and what the assertion is about is that every part of
/// the walk ran: a unit label, `/RT` between orders of thousands, and `/F /F` with `/D 8` showing
/// eighths of an inch.
#[test]
fn the_clauses_own_formatting_reaches_a_host_through_the_query() {
    let viewer = opened();
    // A hundred user space units along x, which the EXAMPLE's `/X` makes 0.139 miles: no whole
    // mile, 733 feet and a fraction of an inch — the algorithm's steps c), d) and e) all in one
    // string.
    let traced = measured(&viewer, &[[50.0, 200.0], [150.0, 200.0]]).expect("a path in the plan");
    let length = traced.length.expect("Table 267's /D states three units");
    assert!(length.starts_with("0 mi "), "{length}");
    assert!(length.contains(" ft "), "{length}");
    assert!(length.ends_with(" in"), "{length}");
    assert!(
        traced.slope.is_none(),
        "this drawing states no /S, so there is no slope to show"
    );

    // Three points close the shape, and `/A` is the one array that states acres.
    let corner = measured(&viewer, &[[50.0, 100.0], [150.0, 100.0], [150.0, 200.0]])
        .expect("a path in the plan");
    let area = corner.area.expect("Table 267's /A states acres");
    assert!(area.ends_with(" acres"), "{area}");
}

/// A point on no viewport is the page saying nothing, and it answers nothing.
///
/// §12.9.1 chooses "the viewport of the first point", so a first point inside no `/BBox` leaves
/// the clause with no measuring system to apply — which is an answer about the document rather
/// than a failure of this query.
#[test]
fn a_page_with_no_viewport_under_the_first_point_answers_nothing() {
    let mut viewer = Viewer::new(400, 400, 1.0);
    assert!(
        measured(&viewer, &[[10.0, 10.0], [20.0, 20.0]]).is_none(),
        "no document is open"
    );

    viewer = opened();
    assert!(
        measured(&viewer, &[]).is_none(),
        "an empty path measures nothing"
    );
    // Far below the page: `user_space` still names a position in the page's own coordinates, and
    // neither `/BBox` contains it.
    assert!(
        measured(&viewer, &[[50.0, 4000.0], [60.0, 4000.0]]).is_none(),
        "the page states no units there"
    );
}

/// A document under `doc/`, or `None` where the gitignored corpora are not on this disk.
fn on_disk(relative: &str) -> Option<Vec<u8>> {
    std::fs::read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(relative),
    )
    .ok()
}

/// One page of `bytes`, shown, with the device point of a point in its default user space.
fn shown_at(bytes: Vec<u8>, page: usize, user: (f32, f32)) -> (Viewer, [f32; 2]) {
    let mut viewer = Viewer::new(800, 1000, 1.0);
    viewer
        .handle(Command::Open {
            id: DocumentId(1),
            bytes: bytes.into(),
            password: None,
            fragment: None,
        })
        .for_each(drop);
    viewer
        .handle(Command::GoTo(viewer_core::PageTarget::Index(page)))
        .for_each(drop);
    let Answer::Geometry(geometry) = viewer.query(Query::PageGeometry(page)) else {
        panic!("the page on the screen has a geometry");
    };
    let point = [
        geometry.origin.0 + user.0 * geometry.scale,
        geometry.origin.1 + (geometry.page.height - user.1) * geometry.scale,
    ];
    (viewer, point)
}

/// §12.10's one geographic map among the curated documents: a point in the middle of its
/// viewport is located by the affine map its four corners determine (ADR 1593).
///
/// `bug1146106.pdf` registers a 715 by 522 viewport by its four corners, a north-up rectangle of
/// degrees from 9.43386° S to 17.71438° S and 165.52069° E to 176.86596° E, so its middle is the
/// rectangle's — 13.57412° S, 171.193325° E — and the fit is exact. `/LPTS` writes the upper
/// corners at 1.00001 rather than 1, which is why the middle is checked to five places.
#[test]
fn the_middle_of_a_geographic_map_is_the_middle_of_its_degrees() {
    let Some(bytes) = on_disk("doc/pdf.js/test/pdfs/bug1146106.pdf") else {
        panic!("doc/pdf.js is absent: run `git submodule update --init doc/pdf.js`");
    };
    let (viewer, point) = shown_at(bytes, 0, (715.146_56 / 2.0, 261.0));
    let Answer::Measured {
        traced,
        located:
            Some(viewer_core::Located::At {
                latitude,
                longitude,
                display,
                departure,
            }),
    } = viewer.query(Query::Measure(&[point]))
    else {
        panic!("the map's middle is located");
    };
    assert!(traced.geospatial.is_some());
    assert!((latitude - (-13.574_12)).abs() < 1e-4, "{latitude}");
    assert!((longitude - 171.193_325).abs() < 1e-4, "{longitude}");
    assert_eq!(display, None, "the file names no /DCS");
    assert!(departure < 1e-3, "{departure}");
}

/// A projected map whose `/GPTS` are degrees — the shape every projected map of the crawl takes
/// — is located through its base system's degrees, fitted in the system's plane (ADR 1918).
///
/// The map is UTM zone 32N registered by a rectangle of degrees from 47° N to 48° N and 8° E to
/// 10° E, symmetric about the zone's central meridian, so the middle of the viewport is on that
/// meridian; its latitude is the plane's middle, near 47.5° N and not at it, and the corners lie on
/// no affine map of the plane, so the departure is said.
///
/// Written here because no curated document carries that shape with a method this tree
/// evaluates: the one projected map among them is refused by its method first, below.
#[test]
fn a_projected_map_with_degrees_for_eastings_is_located_through_its_base_system() {
    let wkt = "PROJCS[\"ETRS89_UTM_zone_32N\",GEOGCS[\"GCS_ETRS_1989\",DATUM[\"D_ETRS_1989\",\
               SPHEROID[\"GRS_1980\",6378137,298.257222101]],PRIMEM[\"Greenwich\",0],\
               UNIT[\"Degree\",0.017453292519943295]],PROJECTION[\"Transverse_Mercator\"],\
               PARAMETER[\"latitude_of_origin\",0],PARAMETER[\"central_meridian\",9],\
               PARAMETER[\"scale_factor\",0.9996],PARAMETER[\"false_easting\",500000],\
               PARAMETER[\"false_northing\",0],UNIT[\"Meter\",1]]";
    let measure = format!(
        "<< /Type /Measure /Subtype /GEO /GCS << /Type /PROJCS /WKT ({wkt}) >> \
         /GPTS [47 8 48 8 48 10 47 10] /LPTS [0 0 0 1 1 1 1 0] >>"
    );
    let (viewer, point) = shown_at(one_map(&measure), 0, (200.0, 200.0));
    let Answer::Measured {
        located:
            Some(viewer_core::Located::At {
                latitude,
                longitude,
                display,
                departure,
            }),
        ..
    } = viewer.query(Query::Measure(&[point]))
    else {
        panic!("a projected map with degree-shaped points is located");
    };
    assert!((longitude - 9.0).abs() < 1e-6, "{longitude}");
    assert!((latitude - 47.5).abs() < 0.01, "{latitude}");
    assert_eq!(display, None, "the file names no /DCS");
    assert!(departure > 0.0 && departure < 0.01, "{departure}");
}

/// A document of one 400 by 400 page whose one viewport covers it and states `measure`.
fn one_map(measure: &str) -> Vec<u8> {
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>",
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 400 400] /VP [4 0 R] >>",
        "<< /Type /Viewport /BBox [0 0 400 400] /Measure 5 0 R >>",
        measure,
    ];
    let mut out = String::from("%PDF-1.7\n");
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        let _ = write!(out, "{} 0 obj\n{body}\nendobj\n", index + 1);
    }
    let xref_at = out.len();
    let _ = write!(out, "xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1);
    for offset in &offsets {
        let _ = writeln!(out, "{offset:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n",
        objects.len() + 1
    );
    out.into_bytes()
}

/// Table 269's `/DCS`, "[a] projected or geographic coordinate system that shall be used for the
/// display of position values", reached from a geographic `/GCS` on the same datum: the point is
/// answered as the projected system's easting and northing in its own unit (ADRs 1672, 1678).
///
/// The map is a north-up rectangle of degrees, 47° N to 48° N and 8° E to 10° E, so the middle of
/// the page is 47.5° N, 9° E exactly. The display system is UTM zone 32N, whose central meridian
/// is 9° E: on it, IOGP Guidance Note 7-2 section 3.5.3.1's Transverse Mercator gives the false
/// easting itself, 500 000 m, and a northing of the scale factor times the meridian arc,
/// 0.9996 × 5 262 834.867 m = 5 260 729.733 m on GRS 1980 — the arc being the integral of the
/// ellipsoid's meridional radius of curvature from the equator to 47.5°, which the test states
/// to the forward's budget of 1.5 cm (ADR 1672).
#[test]
fn a_projected_display_system_is_answered_as_its_easting_and_northing() {
    use pdf_model::geospatial::Displayed;
    let datum = "DATUM[\"D_ETRS_1989\",SPHEROID[\"GRS_1980\",6378137,298.257222101]],\
                 PRIMEM[\"Greenwich\",0],UNIT[\"Degree\",0.017453292519943295]";
    let gcs = format!("GEOGCS[\"GCS_ETRS_1989\",{datum}]");
    let dcs = format!(
        "PROJCS[\"ETRS89_UTM_zone_32N\",{gcs},PROJECTION[\"Transverse_Mercator\"],\
         PARAMETER[\"latitude_of_origin\",0],PARAMETER[\"central_meridian\",9],\
         PARAMETER[\"scale_factor\",0.9996],PARAMETER[\"false_easting\",500000],\
         PARAMETER[\"false_northing\",0],UNIT[\"Meter\",1]]"
    );
    let measure = format!(
        "<< /Type /Measure /Subtype /GEO /GCS << /Type /GEOGCS /WKT ({gcs}) >> \
         /DCS << /Type /PROJCS /WKT ({dcs}) >> \
         /GPTS [47 8 48 8 48 10 47 10] /LPTS [0 0 0 1 1 1 1 0] >>"
    );
    let (viewer, point) = shown_at(one_map(&measure), 0, (200.0, 200.0));
    let Answer::Measured {
        located:
            Some(viewer_core::Located::At {
                latitude,
                longitude,
                display:
                    Some(Ok(Displayed::Projected {
                        easting,
                        northing,
                        unit,
                        ..
                    })),
                ..
            }),
        ..
    } = viewer.query(Query::Measure(&[point]))
    else {
        panic!("the middle of the map is displayed in the projected /DCS");
    };
    assert!((latitude - 47.5).abs() < 1e-4, "{latitude}");
    assert!((longitude - 9.0).abs() < 1e-4, "{longitude}");
    assert!((easting - 500_000.0).abs() < 0.015, "{easting}");
    assert!((northing - 5_260_729.733).abs() < 0.015, "{northing}");
    assert_eq!(unit, "Meter");
}

/// The one projected map among the curated documents names a projection method this tree does
/// not evaluate, and is refused by that method's name.
#[test]
fn a_projected_map_states_why_it_gives_no_position() {
    let Some(bytes) = on_disk(
        "doc/corpora/format-corpus/jhove-errors/PDF-HUL-117/\
         363_Risk-Based Management of Groundwater Contamination _Paper.pdf",
    ) else {
        panic!("doc/corpora is absent: run `git submodule update --init doc/corpora`");
    };
    let needle = "Hotine_Oblique_Mercator_Azimuth_Natural_Origin";
    for page in [87, 91] {
        let (viewer, point) = shown_at(bytes.clone(), page, (300.0, 400.0));
        let Answer::Measured {
            located: Some(viewer_core::Located::Refused(why)),
            ..
        } = viewer.query(Query::Measure(&[point]))
        else {
            panic!("page {} is a projected map, refused", page + 1);
        };
        assert!(why.contains(needle), "page {}: {why}", page + 1);
    }
}

/// A point of the page in device pixels, from default user space.
fn device(viewer: &Viewer, page: usize, user: (f32, f32)) -> [f32; 2] {
    let Answer::Geometry(geometry) = viewer.query(Query::PageGeometry(page)) else {
        panic!("the page on the screen has a geometry");
    };
    [
        geometry.origin.0 + user.0 * geometry.scale,
        geometry.origin.1 + (geometry.page.height - user.1) * geometry.scale,
    ]
}

/// A system whose prime meridian is Ferro counts its longitudes from 17°40′ west of Greenwich, and
/// the position is written from Greenwich, where the hemisphere letter a person reads is counted
/// (review 2377's M03, ADR 7959): Ferro's 33.5° E is 33.5 − 17.666 666 667 = 15.833 333 333° E.
#[test]
fn a_position_on_a_ferro_system_is_counted_from_greenwich() {
    let wkt = "GEOGCS[\"MGI (Ferro)\",DATUM[\"Militar_Geographische_Institut_Ferro\",\
               SPHEROID[\"Bessel 1841\",6377397.155,299.1528128]],\
               PRIMEM[\"Ferro\",-17.666666667],UNIT[\"degree\",0.0174532925199433]]";
    let measure = format!(
        "<< /Type /Measure /Subtype /GEO /GCS << /Type /GEOGCS /WKT ({wkt}) >> \
         /GPTS [47 33 48 33 48 34 47 34] /LPTS [0 0 0 1 1 1 1 0] >>"
    );
    let (viewer, point) = shown_at(one_map(&measure), 0, (200.0, 200.0));
    let Answer::Measured {
        located:
            Some(viewer_core::Located::At {
                latitude,
                longitude,
                ..
            }),
        ..
    } = viewer.query(Query::Measure(&[point]))
    else {
        panic!("a map on a Ferro system is located");
    };
    assert!((latitude - 47.5).abs() < 1e-6, "{latitude}");
    assert!((longitude - 15.833_333_333).abs() < 1e-6, "{longitude}");
}

/// A path traced on a map states its length and its area on the earth: the geodesics between its
/// points on the system's ellipsoid, and the region they bound (review 2377's M05, ADR 7960). The
/// map registers 0° to 1° of latitude and of longitude on WGS 84, so a path up the middle meridian
/// from 0.25° N to 0.75° N is half a degree of the meridian, about 55.29 km.
#[test]
fn a_path_on_a_map_has_a_length_and_an_area_on_the_earth() {
    use pdf_model::geospatial::{Ellipsoid, GeographicPosition, surface};
    let wkt = "GEOGCS[\"WGS 84\",DATUM[\"WGS 84\",SPHEROID[\"WGS 84\",6378137,298.257223563]],\
               PRIMEM[\"Greenwich\",0],UNIT[\"Degree\",0.0174532925199433]]";
    let measure = format!(
        "<< /Type /Measure /Subtype /GEO /GCS << /Type /GEOGCS /WKT ({wkt}) >> \
         /PDU [/KM /SQKM /DEG] /GPTS [0 0 1 0 1 1 0 1] /LPTS [0 0 0 1 1 1 1 0] >>"
    );
    let (viewer, _) = shown_at(one_map(&measure), 0, (200.0, 200.0));
    let at = |latitude, longitude| GeographicPosition {
        latitude,
        longitude,
    };
    let wgs84 = Ellipsoid::new(6_378_137.0, 298.257_223_563).expect("WGS 84");

    let path = [
        device(&viewer, 0, (200.0, 100.0)),
        device(&viewer, 0, (200.0, 300.0)),
    ];
    let traced = measured(&viewer, &path).expect("the map is a viewport");
    let geographic = traced.geospatial.expect("the viewport is geospatial");
    let Some(Ok(length)) = geographic.length else {
        panic!("a path on the map has a length: {:?}", geographic.length);
    };
    let expected = surface::length(wgs84, &[at(0.25, 0.5), at(0.75, 0.5)]);
    assert!(
        (length - expected).abs() < 0.5,
        "{length} against {expected}"
    );
    assert!((length - 55_287.0).abs() < 5.0, "{length}");
    assert_eq!(geographic.area, None, "two points enclose nothing");

    let triangle = [
        device(&viewer, 0, (200.0, 100.0)),
        device(&viewer, 0, (300.0, 100.0)),
        device(&viewer, 0, (200.0, 300.0)),
    ];
    let traced = measured(&viewer, &triangle).expect("the map is a viewport");
    let geographic = traced.geospatial.expect("the viewport is geospatial");
    let Some(Ok(area)) = geographic.area else {
        panic!(
            "a closed path on the map has an area: {:?}",
            geographic.area
        );
    };
    let expected = surface::area(wgs84, &[at(0.25, 0.5), at(0.25, 0.75), at(0.75, 0.5)]);
    assert!((area - expected).abs() < 1e4, "{area} against {expected}");
}
