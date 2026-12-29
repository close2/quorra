//! Workers of several processes started at the same moment in a container nobody has made yet, as two
//! print jobs begun together after an install start theirs (ADR 11174).

use std::ffi::OsStr;
use std::io::{Read as _, Write as _};
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use windows::Win32::Security::Isolation::DeleteAppContainerProfile;
use windows::core::HSTRING;

use super::{Ceilings, Layers, NotStarted, exit, start};

/// The variable that makes this program one of the processes and names the container it starts in.
const CONTAINER: &str = "QUORRA_STARTED_TOGETHER";

/// How many processes start at once, more than a small machine has processors.
const TOGETHER: usize = 8;

/// How many containers are made that way: a race is lost some of the time.
const ROUNDS: usize = 6;

/// One worker in the container: a program of the system's own, which every container may run.
fn one_worker(container: &str) -> Result<u32, NotStarted> {
    let started = start(
        OsStr::new(r"C:\Windows\System32\hostname.exe"),
        &[],
        Ceilings {
            memory: 64 << 20,
            processor_time: Some(Duration::from_secs(10)),
        },
        Layers {
            refuse_win32k: false,
            restrict_token: true,
            container: Some(container),
        },
    )?;
    let mut said = String::new();
    // What it prints is not the question; reading to the end is waiting for it to end.
    let _ = (&started.output).read_to_string(&mut said);
    exit(&started.process, false).map_err(NotStarted::Created)
}

/// This program again, as one of the processes: it waits for its standard input to end.
fn process(container: &str) -> Child {
    Command::new(std::env::current_exe().expect("this program has a path"))
        .args([
            "--exact",
            "windows::started_together::workers_started_together_all_start",
            "--nocapture",
        ])
        .env(CONTAINER, container)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("this program starts again")
}

#[test]
fn workers_started_together_all_start() {
    if let Ok(container) = std::env::var(CONTAINER) {
        println!("ready");
        let mut line = String::new();
        std::io::stdin()
            .read_line(&mut line)
            .expect("the word to begin");
        one_worker(&container).expect("the worker starts");
        return;
    }
    let mut refused = Vec::new();
    for round in 0..ROUNDS {
        let container = format!("quorra-started-together-{}-{round}", std::process::id());
        let mut processes: Vec<Child> = (0..TOGETHER).map(|_| process(&container)).collect();
        // Each has said that it waits before any is told to begin.
        for waiting in &mut processes {
            let mut said = Vec::new();
            let output = waiting.stdout.as_mut().expect("its output is piped");
            while !said.ends_with(b"ready") {
                let mut byte = [0];
                output
                    .read_exact(&mut byte)
                    .expect("the process says that it waits");
                said.push(byte[0]);
            }
        }
        for waiting in &mut processes {
            let input = waiting.stdin.as_mut().expect("its input is piped");
            input.write_all(b"begin\n").expect("the word to begin");
        }
        for ended in processes {
            let ended = ended.wait_with_output().expect("the process ends");
            if !ended.status.success() {
                refused.push(format!(
                    "round {round}: {}{}",
                    String::from_utf8_lossy(&ended.stdout),
                    String::from_utf8_lossy(&ended.stderr)
                ));
            }
        }
        // SAFETY: the name is a NUL-terminated string that outlives the call. A profile that is
        // not there to delete leaves nothing behind either.
        let _ = unsafe { DeleteAppContainerProfile(&HSTRING::from(container)) };
    }
    assert!(refused.is_empty(), "{}", refused.join("\n"));
}
