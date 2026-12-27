//! The classes of repair this crate's readers make, on `pdf_syntax`'s one channel (ADR 3477,
//! ADR 6397).
//!
//! # Why this crate declares its own
//!
//! This crate reads document objects through the [`pdf_syntax::Document`] it is handed — shading
//! dictionaries, functions, colour spaces, ICC profiles, transfer and black-generation functions —
//! at a level `pdf_syntax` cannot name, and its bounds are on the same channel already
//! (`bound_classes!` in [`crate::function`] and [`crate::icc`], ADR 4393). So it is one of the
//! reader crates of ADR 3477: its classes are declared here, in the `colour/` family its bounds
//! carry, and listed in [`CLASSES`], so a validator maps every class by its stable name.
//!
//! # Who records a class
//!
//! A reader of this crate that repairs an object it reads on its own account — a shading's
//! dictionary — records the class on the document it was handed, at that object, where it makes
//! the repair: the viewer, the validator and the print path all build shadings, and a class only
//! some of them recorded would be a repair the log hears of by accident (the argument of
//! `pdf_font::repair`, ADR 3565). A reader that parses one entry for a caller that owns the
//! dictionary — [`crate::shading::matrix_of`], which reads a pattern's `/Matrix` for
//! `pdf_model`'s interpreter — returns a typed refusal instead, and the caller records its own
//! class at its own site, as `pdf_syntax`'s lexer hands its repairs to whoever placed the bytes.
//!
//! What is **not** a class is said beside the code, with a `// not a repair:` comment naming the
//! clause that makes the reading the specification's own.

use pdf_syntax::RepairClass;

macro_rules! classes {
    ($($(#[$doc:meta])* $item:ident = $name:literal, $clause:literal, $instead:literal;)*) => {
        $(
            $(#[$doc])*
            pub static $item: RepairClass = RepairClass {
                name: $name,
                clause: $clause,
                read_instead: $instead,
            };
        )*
        /// Every class this crate records, in declaration order (ADR 3477).
        pub static CLASSES: &[&RepairClass] = &[$(&$item),*];
    };
}

classes! {
    /// A type 1 shading's `/Matrix` that is present and is not an array of six numbers.
    SHADING_MATRIX_MALFORMED = "colour/shading-matrix-malformed", "ISO 32000-2 §8.7.4.5.2",
        "a function-based shading's /Matrix that is not an array of six numbers was read as the \
         identity, the entry's default";
    /// An `ICCBased` space's stream that states no transform this reader can take: no profile, a
    /// damaged one, or one of a class Table 67 does not admit. A profile of a later version than
    /// Table 66's is none of these: the clause has it replaced by the alternate.
    ICC_PROFILE_UNUSABLE = "colour/icc-profile-unusable", "ISO 32000-2 §8.6.5.5",
        "an ICC profile that is damaged, or is not of a kind Table 67 admits, was not used, and \
         its /Alternate, or else the device space of /N, was drawn";
    /// An `ICCBased` space whose `/N` is not its profile's number of components.
    ICC_COMPONENTS_MISMATCHED = "colour/icc-components-mismatched", "ISO 32000-2 §8.6.5.5",
        "an ICC profile was used by its own number of components, which is not the /N stated \
         beside it";
    /// An `ICCBased` space whose `/N` is absent, or is not 1, 3 or 4 where nothing else states how
    /// many components the space has.
    ICC_COMPONENTS_UNUSABLE = "colour/icc-components-unusable", "ISO 32000-2 §8.6.5.5",
        "an ICC profile stream whose /N is absent, or is not 1, 3 or 4, was read with the \
         components of its profile or of its /Alternate, or else as DeviceRGB";
    /// An `ICCBased` space's `/Alternate` that stood in for its profile and has another number of
    /// components than `/N`.
    ICC_ALTERNATE_MISMATCHED = "colour/icc-alternate-mismatched", "ISO 32000-2 §8.6.5.5",
        "an ICC profile's /Alternate was drawn by its own number of components, which is not the \
         /N stated beside it";
    /// A profile's table for a rendering intent, or into the profile's space, that does not run
    /// between the profile's components and the connection space's three, or that ends before the
    /// values it states.
    ICC_TABLE_PASSED_OVER = "colour/icc-table-passed-over", "ISO 32000-2 §8.6.5.5",
        "a table of an ICC profile that does not fit the profile was passed over, as though the \
         profile did not state it";
    /// A profile whose header names no device class.
    ICC_DEVICE_CLASS = "colour/icc-device-class", "ISO 32000-2 §8.6.5.5",
        "an ICC profile whose header names no device class was read by what its tags are";
    /// A colour space named by an inline image's word for its family outside one, or by the name of a
    /// CIE-based family without its dictionary, where the resources define nothing under that name.
    FAMILY_NAMED_IN_SHORT = "colour/family-named-in-short", "ISO 32000-2 §8.6.8",
        "a colour space named G, RGB, CMYK or I outside an inline image, or CalGray or CalRGB \
         without a dictionary, and defined by no resource, was read as the device space or the \
         Indexed space the name comes nearest";
    /// A `CalGray`, `CalRGB` or `Lab` space without a usable `/WhitePoint`.
    WHITE_POINT_UNUSABLE = "colour/white-point-unusable", "ISO 32000-2 §8.6.5.3",
        "a CIE-based colour space whose /WhitePoint is missing, or is not three positive numbers, \
         was read against D50";
    /// A `/WhitePoint` whose second number is not 1.0.
    WHITE_POINT_NOT_UNIT = "colour/white-point-not-unit", "ISO 32000-2 §8.6.5.3",
        "a /WhitePoint whose Y is not 1.0 was used as it is written";
    /// An `Indexed` space's table that ends before its last entry.
    INDEXED_TABLE_SHORT = "colour/indexed-table-short", "ISO 32000-2 §8.6.6.3",
        "an Indexed colour space's table ends early, and 0.0 was read for each component it does \
         not state";
    /// An `Indexed` space's `hival` past 255.
    INDEXED_HIVAL_PAST_255 = "colour/indexed-hival-past-255", "ISO 32000-2 §8.6.6.3",
        "an Indexed colour space's largest index was read as 255";
}

#[cfg(test)]
mod tests {
    use super::CLASSES;

    /// Every name is this crate's, unique, and every clause is ISO 32000-2's.
    #[test]
    fn every_class_is_named_once_under_this_crate() {
        let mut names = std::collections::BTreeSet::new();
        for class in CLASSES {
            assert!(class.name.starts_with("colour/"), "{}", class.name);
            assert!(
                class.clause.starts_with("ISO 32000-2 \u{a7}"),
                "{}",
                class.name
            );
            assert!(names.insert(class.name), "{} twice", class.name);
        }
    }
}
