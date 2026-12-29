//! The file a list lies in: read back as it was written, and at no other length and with no other bit.

use std::time::{Duration, UNIX_EPOCH};

use viewer_core::Prefix;

use super::file::{About, Unreadable, read, written};

fn about(saved: bool) -> About {
    let part = |length, digest| Prefix {
        length,
        digest: [digest; 32],
    };
    About {
        opened: part(7_000, 1),
        saved: saved.then(|| part(90, 2)),
        at: UNIX_EPOCH
            .checked_add(Duration::from_hours(500_000))
            .unwrap_or(UNIX_EPOCH),
    }
}

#[test]
fn a_list_is_read_back_whole_or_not_at_all() {
    for about in [about(false), about(true)] {
        let bytes = written(&about, b"the list");
        assert_eq!(read(&bytes), Ok((about, &b"the list"[..])));
        for length in 0..bytes.len() {
            assert_eq!(read(&bytes[..length]), Err(Unreadable::Damaged), "{length}");
        }
        for at in 0..bytes.len() {
            let mut turned = bytes.clone();
            turned[at] ^= 0x10;
            assert_eq!(read(&turned), Err(Unreadable::Damaged), "{at}");
        }
    }
}

/// A list that is whole and says that another format or version wrote it.
#[test]
fn another_versions_list_is_told_from_a_damaged_one() {
    use sha2::Digest as _;
    let bytes = written(&about(false), b"");
    for at in [16, 20] {
        let mut other = bytes[..bytes.len() - 32].to_vec();
        other[at] ^= 1;
        let sum = sha2::Sha256::digest(&other);
        other.extend(sum);
        assert_eq!(read(&other), Err(Unreadable::OfAnotherVersion), "{at}");
    }
}
