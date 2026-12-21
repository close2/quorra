//! The XML this crate reads, over a stranger's namespace declaration (review 2499's G06) and a
//! stranger's count of attributes (G08).
//!
//! XML Namespaces 1.0 section 6.2 puts an element in the namespace of the binding in scope: one
//! declaration's value is the namespace of every element under it. A reader that copies that value
//! into each element holds elements × URI length, which a TS 119 172-2 policy stored in a
//! signature and a trusted list served by anyone both choose. The suite holds that the bytes held
//! are bounded by the bytes read and the elements counted, whatever the URI's length (ADR 6053),
//! and that an ordinary attribute is charged to the entry budget as a declaration is (ADR 9126).
//!
//! Each test runs alone in a child under a processor-time and a counted memory bound (review
//! 2498's harness C8, ADR 4325).

#[path = "../../../tools/conformance/test-support/counting_allocator.rs"]
mod counting_allocator;
#[path = "../../../tools/conformance/test-support/hostile_shapes.rs"]
mod hostile_shapes;

use std::fmt::Write as _;
use std::time::Duration;

use pdf_signature::policy_rules::ts_119_172_2::{self, Reading};
use pdf_signature::policy_rules::{MAX_ENTRIES, MAX_POLICY_OCTETS, PolicyDocumentError};
use pdf_signature::trusted_list::{self, TrustedList, TrustedListError};

/// A document whose root, in `namespace`, declares the prefix `p` with a URI of `uri_octets`
/// octets, followed by `children` empty `<p:a/>` elements.
fn declared_once(root: &str, namespace: &str, uri_octets: usize, children: usize) -> Vec<u8> {
    let mut text = format!(
        "<{root} xmlns=\"{namespace}\" xmlns:p=\"{}\">",
        "u".repeat(uri_octets)
    );
    for _ in 0..children {
        text.push_str("<p:a/>");
    }
    text.push_str("</");
    text.push_str(root);
    text.push('>');
    text.into_bytes()
}

/// A policy at the policy bounds: a 230 000-octet URI and as many `<p:a/>` as the entry budget
/// leaves after the root and its two declarations. Held as one copy per element it is about
/// 1.8 GiB; read, it is the input and 4 093 elements, so 2 MiB counted is the claim.
#[test]
fn a_policy_holds_its_namespace_once() {
    let children = MAX_ENTRIES - 3;
    let octets = declared_once(
        "SignaturePolicy",
        ts_119_172_2::NAMESPACE[0],
        230_000,
        children,
    );
    assert!(
        octets.len() <= MAX_POLICY_OCTETS,
        "the policy fits the policy bound"
    );
    let bounds = hostile_shapes::Bounds::new(Duration::from_secs(30), 2 << 20).counted_by(
        counting_allocator::count_from_here,
        counting_allocator::peak,
    );
    let outcome = hostile_shapes::in_a_child(bounds, move || {
        // Whatever the reading decides of a policy with no members, the read is what is measured.
        drop(Reading::parse(&octets));
    });
    println!(
        "G06 in a policy: peak {:?} bytes, {:?}",
        outcome.peak, outcome.processor
    );
    outcome.assert_within_bounds();
}

/// A trusted list of a 1 MiB URI and 2^17 `<p:a/>`: about 256 GiB as a copy per element; read,
/// the input and the elements, each charged to the entry budget, so 64 MiB counted is the claim.
#[test]
fn a_trusted_list_holds_its_namespace_once() {
    let octets = declared_once(
        "TrustServiceStatusList",
        trusted_list::NAMESPACE,
        1 << 20,
        1 << 17,
    );
    let bounds = hostile_shapes::Bounds::new(Duration::from_secs(30), 64 << 20).counted_by(
        counting_allocator::count_from_here,
        counting_allocator::peak,
    );
    let outcome = hostile_shapes::in_a_child(bounds, move || {
        let read = TrustedList::read(&octets);
        assert!(read.is_err(), "the list has no scheme information");
    });
    println!(
        "G06 in a trusted list: peak {:?} bytes, {:?}",
        outcome.peak, outcome.processor
    );
    outcome.assert_within_bounds();
}

/// A root in `namespace` with `count` empty attributes, each of its own name, and nothing else.
fn attributed(root: &str, namespace: &str, count: usize) -> Vec<u8> {
    let mut text = format!("<{root} xmlns=\"{namespace}\"");
    for index in 0..count {
        // Writing to a `String` cannot fail.
        let _ = write!(text, " a{index:x}=\"\"");
    }
    text.push_str("/>");
    text.into_bytes()
}

/// A policy whose one element holds more ordinary attributes than the entry budget: each is two
/// strings and a slot, so each is charged as an element and a declaration are, and the read is
/// refused by name rather than holding them all.
#[test]
fn a_policys_attributes_are_charged_to_its_entries() {
    let octets = attributed(
        "SignaturePolicy",
        ts_119_172_2::NAMESPACE[0],
        2 * MAX_ENTRIES,
    );
    assert!(
        octets.len() <= MAX_POLICY_OCTETS,
        "the policy fits the policy bound"
    );
    assert!(
        matches!(
            Reading::parse(&octets),
            Err(PolicyDocumentError::TooManyEntries)
        ),
        "a policy of more attributes than entries is refused by its entry budget"
    );
}

/// A trusted list whose root holds one attribute more than the entry budget leaves after the root
/// and its declaration: refused by the budget, within the list's octet bound.
#[test]
fn a_trusted_lists_attributes_are_charged_to_its_entries() {
    let octets = attributed(
        "TrustServiceStatusList",
        trusted_list::NAMESPACE,
        trusted_list::MAX_ENTRIES - 1,
    );
    assert!(
        octets.len() <= trusted_list::MAX_LIST_OCTETS,
        "the list fits the list bound"
    );
    assert!(
        matches!(
            TrustedList::read(&octets),
            Err(TrustedListError::TooManyEntries)
        ),
        "a list of more attributes than entries is refused by its entry budget"
    );
}
