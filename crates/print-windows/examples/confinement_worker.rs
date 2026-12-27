//! The worker half of `confinement_probe` (ADR 5157): started by the probe with the probe's name as
//! its one argument, it reads back the policy it was created with, tries what the probe names, and
//! reports. It names no function of the crate that reaches `user32.dll` or `gdi32.dll`, so that it
//! starts with win32k refused; its device probe looks `CreateDCW` up at run time.
#![expect(
    clippy::print_stderr,
    reason = "a worker's usage goes to its standard error"
)]

use std::time::Duration;

use print_windows::confined::{Brokered, Container, Finished, Token, Win32k, finish};
use print_windows::system::PrintSystem as _;

/// The queue every Windows install carries.
const QUEUE: &str = "Microsoft Print to PDF";

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let Some((probe, target)) = arguments.split_first() else {
        eprintln!("confinement_worker: started by confinement_probe with a probe's name");
        std::process::exit(2);
    };
    std::process::exit(worker(probe, target.first().map(String::as_str)));
}

/// Three seconds of processor time used, which is more than the worker was started with and less
/// than a page begun gives it.
fn time_grown(broker: &mut Brokered) -> Vec<String> {
    // A page of no pixels adds the page's fixed part, which is well past the three seconds.
    let begun = broker.page_begun(0.0).map_err(|error| error.to_string());
    let used = loop {
        match print_windows::own_processor_time() {
            Ok(used) if used < Duration::from_secs(3) => std::hint::spin_loop(),
            other => break other,
        }
    };
    let mut lines = vec![
        format!("a page begun: {begun:?}"),
        format!("processor time used: {used:?}"),
    ];
    if begun.is_ok() && used.is_ok() {
        lines.push("three seconds used".to_owned());
    }
    lines
}

/// A worker: the policy its broker created it with read back, the probe tried, its outcome
/// reported.
fn worker(probe: &str, target: Option<&str>) -> i32 {
    let win32k = Win32k::as_started();
    let token = Token::as_started();
    let container = Container::as_started();
    let Ok((mut broker, _start, _document)) = Brokered::greet(
        Box::new(std::io::stdin()),
        Box::new(std::io::stdout()),
        &win32k,
        &token,
        &container,
    ) else {
        return 2;
    };
    let mut lines = vec![
        format!("win32k: {win32k:?}"),
        format!("token: {token:?}"),
        format!("container: {container:?}"),
    ];
    match probe {
        "memory" => {
            let large = Vec::<u8>::new().try_reserve_exact(512 << 20);
            lines.push(format!("512 MiB: {large:?}"));
            let mut small = Vec::<u8>::new();
            let given = small.try_reserve_exact(16 << 20).is_ok();
            if given {
                small.resize(16 << 20, 1);
            }
            lines.push(format!("16 MiB: given {given}"));
            if large.is_err() && given && small.iter().all(|&byte| byte == 1) {
                lines.push("512 MiB refused; 16 MiB given".to_owned());
            }
        }
        "device" | "device-control" => {
            let answer =
                print_windows::opens_device_context(QUEUE).map_err(|error| error.to_string());
            lines.push(format!("CreateDCW on {QUEUE}: {answer:?}"));
            lines.push(
                if answer.is_ok() {
                    "device context given"
                } else {
                    "device context refused"
                }
                .to_owned(),
            );
        }
        "file" | "file-control" | "administrators" | "administrators-control" => {
            // The file the broker made and named: readable by this user, and by nothing in an
            // AppContainer it was not granted to.
            let answer = std::fs::read(target.unwrap_or_default()).map(|bytes| bytes.len());
            lines.push(format!("read {target:?}: {answer:?}"));
            lines.push(
                if answer.is_ok() {
                    "file given"
                } else {
                    "file refused"
                }
                .to_owned(),
            );
        }
        "socket" | "socket-control" => {
            // The broker's listener on the loopback address, which an AppContainer with no
            // capability may not reach.
            let answer = target
                .and_then(|target| target.parse::<std::net::SocketAddr>().ok())
                .ok_or_else(|| std::io::Error::other("no address was given"))
                .and_then(|address| {
                    std::net::TcpStream::connect_timeout(&address, Duration::from_secs(5))
                })
                .map(|_| ());
            lines.push(format!("connect {target:?}: {answer:?}"));
            lines.push(
                if answer.is_ok() {
                    "socket given"
                } else {
                    "socket refused"
                }
                .to_owned(),
            );
        }
        // A document's endless loop: the job object is what ends it.
        "processor-time" => loop {
            std::hint::spin_loop();
        },
        "processor-time-grown" => lines.extend(time_grown(&mut broker)),
        "privilege" | "privilege-control" => lines.extend(privilege()),
        other => lines.push(format!("no probe is named {other:?}")),
    }
    let finished = Finished {
        lines,
        status: 0,
        report: serde_json::Value::Null,
        package: None,
    };
    match finish(&mut std::io::stdout(), &finished) {
        Ok(()) => 0,
        Err(_) => 2,
    }
}

/// `SeIncreaseWorkingSetPrivilege`, which every user holds and an `AppContainer`'s token keeps,
/// asked for: enabling it is what the restricted token refuses (ADR 5221).
fn privilege() -> Vec<String> {
    let answer = print_windows::enables_privilege(print_windows::INCREASE_WORKING_SET_PRIVILEGE)
        .map_err(|error| error.to_string());
    vec![
        format!("enable SeIncreaseWorkingSetPrivilege: {answer:?}"),
        if answer.is_ok() {
            "privilege given"
        } else {
            "privilege refused"
        }
        .to_owned(),
    ]
}
