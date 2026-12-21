//! Fuzzes the ICC profile reader, ICC.1:2022's header, tag table and the transforms its tags
//! state, as ISO 32000-2 §8.6.5.5 requires of an `ICCBased` colour space's stream.
//!
//! The profile is a stream in the document, and the reader follows a tag table of offsets and
//! sizes the file states, reads curves, matrices and look-up tables of grids it states, and
//! builds the transforms a colour is later converted through. The first byte chooses the intent
//! and whether black point compensation is on, the next four are a colour's components, and the
//! rest is the profile. Beyond never panicking — overflow checks stay on in this profile — three
//! properties are under test:
//!
//! - **The reading is a function of the bytes**: parsed twice, the same profile (identified by
//!   the digest of what it carries) or the same absence comes back.
//! - **A profile is only read out of bytes that are one**: where `parse` answers, the
//!   identification reader answers too, since both decide it on the signature at offset 36.
//! - **A converted colour is a colour**: every component of what a profile answers is a finite
//!   number inside `0.0..=1.0`, whatever the profile's tables hold.

#![no_main]

use libfuzzer_sys::fuzz_target;
use pdf_colour::icc::{
    A2b, Identification, Profile, Rendering, computed_id, has_tag, profile_id, stated_id,
};

fuzz_target!(|data: &[u8]| {
    let Some((head, profile)) = data.split_first_chunk::<5>() else {
        return;
    };
    let [choice, c0, c1, c2, c3] = *head;
    let transform = match choice % 3 {
        0 => A2b::Colorimetric,
        1 => A2b::Perceptual,
        _ => A2b::Saturation,
    };
    let rendering = Rendering::new(transform, choice & 0x80 != 0);

    // The identity readers take the bytes as they stand, so they are asked of every input.
    let _ = (
        stated_id(profile),
        computed_id(profile),
        profile_id(profile),
    );
    let _ = has_tag(profile, *b"A2B0");
    let identification = Identification::read(profile);

    let parsed = Profile::parse(profile);
    assert_eq!(
        parsed.as_ref().map(Profile::identity),
        Profile::parse(profile).as_ref().map(Profile::identity),
        "the same profile read two ways"
    );
    let Some(parsed) = parsed else {
        return;
    };
    assert!(
        identification.is_some(),
        "a profile was parsed from bytes the identification reader declines"
    );

    // As many components as the profile has, which is how a colour space asks.
    let components = [f32::from(c0), f32::from(c1), f32::from(c2), f32::from(c3)]
        .map(|component| component / 255.0);
    let values = components.get(..parsed.channels().min(components.len()));
    let values = values.unwrap_or_default();
    let colour = parsed.to_rgb_with(values, rendering);
    for component in [colour.r, colour.g, colour.b] {
        assert!(
            component.is_finite() && (0.0..=1.0).contains(&component),
            "a converted colour has the component {component}"
        );
    }
    let xyz = parsed.to_xyz_with(values, rendering);
    assert!(xyz.iter().all(|value| value.is_finite()), "XYZ {xyz:?}");
    // The way back, for the profiles that carry a table for it.
    if let Some(device) = parsed.to_device(xyz, rendering) {
        assert!(
            device.iter().all(|value| value.is_finite()),
            "device {device:?}"
        );
    }
});
