//! `tools/drive-windows.sh` draws every window on software Vulkan, pinned by both halves.
//!
//! The drive starts the shipped windows, which install no lock hook (ADR 2664), and each holds
//! the device it brought up for its whole life. Unpinned, wgpu picks the shared RX 580, and
//! another process's allocation during that life corrupts a job and can reset the card (ADR
//! 2675). So the drive pins lavapipe, and ADR 2663 is why the pin has two halves: a driver file
//! named with no `WGPU_BACKEND=vulkan`, or a backend named with no driver file, leaves wgpu on
//! OpenGL on the hardware card without a word. Review 2394's U05 found neither half; ADR 4049
//! chose the pin over the lock.

use std::path::Path;

#[test]
fn every_window_the_drive_starts_draws_on_pinned_software_vulkan() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("the conformance crate is two directories below the repository root");
    let script = std::fs::read_to_string(root.join("tools/drive-windows.sh"))
        .expect("tools/drive-windows.sh reads");
    let lines: Vec<&str> = script.lines().collect();
    let pin = lines
        .iter()
        .position(|line| {
            line.starts_with("export ")
                && line.contains("WGPU_BACKEND=vulkan")
                && line.contains("VK_ICD_FILENAMES=")
        })
        .expect("the drive exports WGPU_BACKEND=vulkan and VK_ICD_FILENAMES on one line");
    assert!(
        lines[..pin]
            .iter()
            .any(|line| line.trim_start().starts_with("LAVAPIPE=") && line.contains("lvp_icd.json")),
        "the driver file the pin names is lavapipe's"
    );
    // Every launch reads `$BIN/<window>`; the pin is exported before the first, and nothing after
    // it takes either half away.
    let first_launch = lines
        .iter()
        .position(|line| line.contains("\"$BIN/$WINDOW\"") && !line.contains("[ -x"))
        .expect("the drive launches its windows from $BIN");
    assert!(
        pin < first_launch,
        "the pin is exported after a window starts"
    );
    let loosened = loosened_after(&lines, pin);
    assert!(
        loosened.is_empty(),
        "tools/drive-windows.sh: a line after the pin states the pin's variables again or starts \
         a window without the environment it was given: {loosened:?}"
    );
    // The pin is the environment; the window's own line names the adapter it took, and the drive
    // judges that (review 2474's G06).
    assert!(
        script.contains("\"(Cpu,\"") && script.contains("device_drawn_on\n"),
        "the drive judges the adapter each window names, and does so before its steps"
    );
}

/// The variables that choose a device. After the pin, a line that mentions any of them is a line
/// that can change the choice, whatever its spelling: `WGPU_BACKEND=gl "$BIN/$WINDOW"`, an
/// `export`, an `unset`, an `env -u`.
const CHOOSERS: [&str; 5] = [
    "WGPU_BACKEND",
    "VK_ICD_FILENAMES",
    "VK_DRIVER_FILES",
    "WGPU_ADAPTER_NAME",
    "WGPU_POWER_PREF",
];

/// The lines after `pin` (counted from one) that state a device chooser again or start a command
/// on an empty environment, which takes the pin away without naming it. A comment says what it
/// likes.
fn loosened_after(lines: &[&str], pin: usize) -> Vec<usize> {
    let mut found = Vec::new();
    for (at, line) in lines.iter().enumerate().skip(pin.saturating_add(1)) {
        let code = line.trim_start();
        if code.starts_with('#') {
            continue;
        }
        let empties = code
            .split_whitespace()
            .zip(code.split_whitespace().skip(1))
            .any(|(word, next)| {
                word == "env" && matches!(next, "-i" | "-" | "--ignore-environment")
            });
        if empties || CHOOSERS.iter().any(|name| code.contains(name)) {
            found.push(at.saturating_add(1));
        }
    }
    found
}

#[test]
fn a_launch_that_restates_or_empties_the_pin_is_named() {
    let pin = "export WGPU_BACKEND=vulkan VK_ICD_FILENAMES=$LAVAPIPE";
    let clean = [
        pin,
        "# WGPU_BACKEND is said above, and a comment may say it again",
        "env -u RAYON_NUM_THREADS \"$BIN/$WINDOW\" --trace=launch \"$file\" &",
        "\"$BIN/$WINDOW\" --trace=launch \"$file\" &",
    ];
    assert_eq!(loosened_after(&clean, 0), Vec::<usize>::new());
    for planted in [
        "WGPU_BACKEND=gl \"$BIN/$WINDOW\" \"$file\" &",
        "env -i \"$BIN/$WINDOW\" \"$file\" &",
        "env - \"$BIN/$WINDOW\" \"$file\" &",
        "export VK_ICD_FILENAMES=/usr/share/vulkan/icd.d/radeon_icd.x86_64.json",
        "env WGPU_ADAPTER_NAME=radeon \"$BIN/$WINDOW\" &",
    ] {
        let lines = [pin, clean[3], planted];
        assert_eq!(loosened_after(&lines, 0), vec![3], "{planted}");
    }
}
