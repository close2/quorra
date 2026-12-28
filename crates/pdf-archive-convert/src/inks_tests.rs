//! The comparisons [`definitions`] makes, and the names [`free_name`] gives.

use super::*;

/// `count` uses of one ink that state in turn the first and the second of two definitions.
fn uses(count: usize) -> Vec<SeparationUse> {
    (0..count)
        .map(|at| SeparationUse {
            colourant: b"Spot".to_vec(),
            alternate: Object::Name(Name::new(&b"DeviceRGB"[..])),
            transform: Object::Integer(i64::from(at % 2 == 1)),
        })
        .collect()
}

#[test]
fn four_hundred_uses_of_two_definitions_ask_at_most_twice_as_many_comparisons() {
    // Each use is held to one use of each definition already met, of which there are never more than two.
    let uses = uses(400);
    let uses: Vec<&SeparationUse> = uses.iter().collect();
    let mut asked = 0_usize;
    let found = definitions(&uses, |left, right| {
        asked += 1;
        left.transform == right.transform
    })
    .expect("two definitions are within the bound");
    assert_eq!(
        found.iter().map(|(_, count)| *count).collect::<Vec<_>>(),
        [200, 200]
    );
    assert!(asked <= 2 * 400, "{asked}");
}

#[test]
fn uses_that_name_the_same_objects_are_compared_once() {
    // A file of 100 000 arrays over 256 pairs of objects asks the 256 pairs' own question and no other.
    let uses: Vec<SeparationUse> = (0..100_000_u32)
        .map(|at| SeparationUse {
            colourant: b"Spot".to_vec(),
            alternate: Object::Name(Name::new(&b"DeviceRGB"[..])),
            transform: Object::Reference(pdf_syntax::ObjectId::new(10 + at % 256, 0)),
        })
        .collect();
    let uses: Vec<&SeparationUse> = uses.iter().collect();
    let mut asked = 0_usize;
    let found = definitions(&uses, |left, right| {
        asked += 1;
        left.transform == right.transform
    })
    .expect("256 definitions are within the bound");
    assert_eq!(found.len(), 256);
    assert_eq!(asked, 256 * 255 / 2);
}

#[test]
fn more_definitions_than_the_bound_are_not_compared() {
    let uses: Vec<SeparationUse> = (0..=MOST_DEFINITIONS)
        .map(|at| SeparationUse {
            colourant: b"Spot".to_vec(),
            alternate: Object::Null,
            transform: Object::Integer(i64::try_from(at).expect("a small number")),
        })
        .collect();
    let uses: Vec<&SeparationUse> = uses.iter().collect();
    let same = |left: &SeparationUse, right: &SeparationUse| left.transform == right.transform;
    assert!(definitions(&uses, same).is_none());
    assert_eq!(
        definitions(&uses[1..], same).map(|found| found.len()),
        Some(MOST_DEFINITIONS)
    );
}

#[test]
fn a_name_given_is_free_and_within_the_bound() {
    let mut taken = BTreeSet::from([b"Spot".to_vec(), b"Spot (2)".to_vec()]);
    let mut number = 1;
    assert_eq!(free_name(b"Spot", &mut number, &mut taken), b"Spot (3)");
    assert_eq!(free_name(b"Spot", &mut number, &mut taken), b"Spot (4)");
    // 127 bytes with the mark, cut before the character that would not fit whole.
    let long = "é".repeat(100);
    let name = free_name(long.as_bytes(), &mut 1, &mut taken);
    assert!(name.len() <= LONGEST);
    assert_eq!(
        String::from_utf8(name).expect("UTF-8"),
        format!("{} (2)", "é".repeat(61))
    );
}
