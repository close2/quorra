//! `fuzz/seed_confined_wire.py` states every question, and the commands before them, as this side reads them.
//!
//! The seeder states each question's bytes by hand, as a second implementation of the format (ADR 0223),
//! and runs only where somebody seeds the fuzzer. A question it did not know stopped it there, months
//! after the question arrived, and the target ran over an empty corpus meanwhile (ADR 11200).

use super::super::{decode_command, decode_method, decode_query};

#[test]
fn the_seeder_states_every_message_as_it_is_read() {
    let seeder = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fuzz/seed_confined_wire.py"
    );
    let stated = std::process::Command::new("python3")
        .args([seeder, "--messages"])
        .output()
        .expect("python3 runs the seeder");
    assert!(
        stated.status.success(),
        "{}",
        String::from_utf8_lossy(&stated.stderr)
    );
    let stated = String::from_utf8(stated.stdout).expect("names and digits");
    assert!(!stated.is_empty(), "the seeder states no message");
    for line in stated.lines() {
        let mut words = line.split(' ');
        let (Some(what), Some(name), Some(digits)) = (words.next(), words.next(), words.next())
        else {
            panic!("a kind, a name and its bytes: {line}");
        };
        let bytes: Vec<u8> = (0..digits.len())
            .step_by(2)
            .map(|at| u8::from_str_radix(&digits[at..at + 2], 16).expect("two digits"))
            .collect();
        let refused = match what {
            "question" => decode_query(&bytes).err(),
            "method" => decode_method(&bytes).err(),
            "command" => decode_command(&bytes).err(),
            _ => panic!("{line}"),
        };
        assert!(refused.is_none(), "{what} {name}: {refused:?}");
    }
}
