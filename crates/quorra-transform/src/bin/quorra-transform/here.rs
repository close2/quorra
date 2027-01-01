//! This machine, as the program's world: the files, the terminal, the streams and the outputs.
//!
//! What the in-process route hands the program, and what the broker answers a confined worker's
//! requests from — so a request the fences admit is carried out by exactly the code the program
//! would have run itself, and its bytes are the same (ADR 2140).

use std::io::{BufRead as _, IsTerminal as _};
use std::path::Path;

use pdf_transform::Sinks;
use pdf_transform::confined::{AskedFor, Reading, World};
use pdf_transform::passwords::MOST_LIST_BYTES;
use pdf_transform::tool::{ToolRequest, ToolResult};

use super::StdoutSinks;
use super::files::{FileSinks, Guard};

/// This machine, and what the run's outputs may replace on it.
#[derive(Debug, Default)]
pub(super) struct Here {
    /// The rule every pass's file outputs are held to (A1413).
    pub(super) guard: Guard,
    /// What `--show-changes` holds on to for its comparison, where it was asked for.
    pub(super) changes: Option<super::changes::Changes>,
}

#[expect(
    clippy::print_stdout,
    clippy::print_stderr,
    reason = "the program's own standard output and error, whose entire output is a report"
)]
impl World for Here {
    fn read(&mut self, path: &Path, how: Reading) -> std::io::Result<Vec<u8>> {
        match how {
            Reading::Bytes => std::fs::read(path),
            Reading::Whole => pdf_syntax::read_file(path),
        }
    }

    fn document(&mut self, path: &Path) -> std::io::Result<pdf_syntax::FileBytes> {
        // On disk rather than read whole: ADR 0809's window, so that a merge of six-gigabyte
        // inputs costs each one's trailer, table and selected pages rather than its bytes.
        let bytes = pdf_syntax::FileBytes::on_disk(path)?;
        if let Some(changes) = &mut self.changes {
            changes.read(&bytes);
        }
        Ok(bytes)
    }

    fn password(&mut self, descriptor: u32) -> std::io::Result<String> {
        terminal_password::from_descriptor(descriptor).map(|line| line.reveal().to_owned())
    }

    fn ask_for_password(&mut self, which: &AskedFor) -> std::io::Result<Option<String>> {
        if !terminal_password::somebody_is_there() {
            return Ok(None);
        }
        terminal_password::ask(&which.question())
            .map(|typed| typed.map(|typed| typed.reveal().to_owned()))
    }

    fn password_list(&mut self, named: &Path) -> std::io::Result<Vec<u8>> {
        if named == Path::new("-") {
            bounded_list(std::io::stdin().lock())
        } else {
            bounded_list(std::fs::File::open(named)?)
        }
    }

    fn is_terminal(&mut self) -> bool {
        std::io::stdin().is_terminal()
    }

    fn answer(&mut self) -> std::io::Result<String> {
        let mut answer = String::new();
        std::io::stdin().lock().read_line(&mut answer)?;
        Ok(answer)
    }

    // The document's words are in both, whichever process read it: they reach the terminal through
    // the escape the confined route's broker writes them with (ADRs 4040, 10413).
    fn print(&mut self, text: &str) {
        print!("{}", confined_transport::untrusted::lines(text.as_bytes()));
    }

    fn say(&mut self, text: &str) {
        eprint!("{}", confined_transport::untrusted::lines(text.as_bytes()));
    }

    fn sinks(&self, to_stdout: bool) -> Box<dyn Sinks> {
        if to_stdout {
            Box::new(StdoutSinks::default())
        } else {
            let sinks = FileSinks::new(self.guard.clone());
            Box::new(match &self.changes {
                Some(changes) => sinks.telling(changes.written()),
                None => sinks,
            })
        }
    }

    fn to_compare(&mut self, password: &str, lost: &[String]) {
        if let Some(changes) = &mut self.changes {
            changes.told(password, lost);
        }
    }

    fn execute(&mut self, request: &ToolRequest) -> Result<ToolResult, String> {
        pdf_transform::executor::execute(request).map_err(|error| error.to_string())
    }

    fn read_beside(&mut self, path: &Path) -> std::io::Result<Vec<u8>> {
        read_plain_file(path)
    }
}

/// Reads a list of passwords, and refuses one longer than any list is before reading the rest.
fn bounded_list(from: impl std::io::Read) -> std::io::Result<Vec<u8>> {
    use std::io::Read as _;
    let mut bytes = Vec::new();
    let most = MOST_LIST_BYTES as u64;
    from.take(most.saturating_add(1)).read_to_end(&mut bytes)?;
    if bytes.len() > MOST_LIST_BYTES {
        return Err(std::io::Error::new(
            std::io::ErrorKind::FileTooLarge,
            format!("it is longer than {MOST_LIST_BYTES} bytes, the most a list of passwords is"),
        ));
    }
    Ok(bytes)
}

/// Reads `path` only if its last component is a plain file and not a link to one (ADR 9220).
///
/// `Fences::beside` holds the *name* to one component in the document's own directory, and a name
/// says nothing about what the directory holds under it: an archive unpacked beside the document
/// can put a symbolic link there under the name the stream's `/F` gives, pointing anywhere this
/// unconfined process may read. So the check is made of the descriptor, not the path: the file is
/// opened without following a link in its last component and without waiting on a pipe, and what
/// was opened is asked whether it is a plain file. Nothing is checked first and opened after, so
/// there is no moment between the two for the name to change under.
fn read_plain_file(path: &Path) -> std::io::Result<Vec<u8>> {
    use std::io::Read as _;
    let mut file = open_without_following(path).map_err(|error| refused_or(path, error))?;
    let metadata = file.metadata()?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err(not_a_plain_file(path));
    }
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)?;
    Ok(bytes)
}

/// Opens `path` for reading without following a symbolic link in its last component.
#[cfg(unix)]
fn open_without_following(path: &Path) -> std::io::Result<std::fs::File> {
    use std::os::unix::fs::OpenOptionsExt as _;
    // `O_NOFOLLOW` fails the open on a link; `O_NONBLOCK` keeps a pipe under the name from holding
    // the broker in `open` until a writer comes, and is no change for a plain file's reads.
    std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)
}

/// Opens `path` for reading without following a symbolic link in its last component.
#[cfg(windows)]
fn open_without_following(path: &Path) -> std::io::Result<std::fs::File> {
    use std::os::windows::fs::OpenOptionsExt as _;
    /// `FILE_FLAG_OPEN_REPARSE_POINT`: the handle is the link itself, which the descriptor's
    /// metadata then names as one, rather than whatever it points at.
    const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
    std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)
}

/// Opens `path` for reading, on a system with neither flag: refused when the name is a link now.
#[cfg(not(any(unix, windows)))]
fn open_without_following(path: &Path) -> std::io::Result<std::fs::File> {
    if std::fs::symlink_metadata(path)?.file_type().is_symlink() {
        return Err(not_a_plain_file(path));
    }
    std::fs::File::open(path)
}

/// The refusal for a name that is a link, a directory, a pipe or a device.
fn not_a_plain_file(path: &Path) -> std::io::Error {
    std::io::Error::new(
        std::io::ErrorKind::PermissionDenied,
        format!(
            "{} is not a plain file beside the document (a link, a directory, a pipe or a \
             device), and only a plain file is read",
            path.display()
        ),
    )
}

/// The open's error, said as the refusal when it is the link `O_NOFOLLOW` refused.
fn refused_or(path: &Path, error: std::io::Error) -> std::io::Error {
    #[cfg(unix)]
    if error.raw_os_error() == Some(libc::ELOOP) {
        return not_a_plain_file(path);
    }
    #[cfg(not(unix))]
    let _ = path;
    error
}

#[cfg(all(test, unix))]
#[expect(
    clippy::expect_used,
    reason = "test code: a test that cannot make its own files has not found a defect"
)]
mod tests {
    use super::read_plain_file;

    /// A directory of this test's own, removed when the test ends.
    struct Directory(std::path::PathBuf);

    impl Directory {
        fn new(name: &str) -> Self {
            let path = std::env::temp_dir().join(format!(
                "quorra-transform-beside-{}-{name}",
                std::process::id()
            ));
            // not a repair: a directory left by an earlier run of this test is removed first.
            let _ = std::fs::remove_dir_all(&path);
            std::fs::create_dir_all(&path).expect("a test directory");
            Self(path)
        }
    }

    impl Drop for Directory {
        fn drop(&mut self) {
            // not a repair: a temporary directory that cannot be removed fails nothing here.
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn a_plain_file_beside_the_document_is_read() {
        let directory = Directory::new("plain");
        let data = directory.0.join("data.bin");
        std::fs::write(&data, b"external stream bytes").expect("a test file");
        assert_eq!(
            read_plain_file(&data).expect("a plain file reads"),
            b"external stream bytes"
        );
    }

    #[test]
    fn a_link_under_the_streams_name_is_refused_and_its_target_is_not_read() {
        let directory = Directory::new("link");
        let secret = directory.0.join("secret");
        std::fs::write(&secret, b"what the link points at").expect("a test file");
        let link = directory.0.join("data.bin");
        std::os::unix::fs::symlink(&secret, &link).expect("a symbolic link");
        let error = read_plain_file(&link).expect_err("a link is refused");
        assert_eq!(error.kind(), std::io::ErrorKind::PermissionDenied);
        assert!(error.to_string().contains("not a plain file"), "{error}");
    }

    #[test]
    fn a_directory_under_the_streams_name_is_refused() {
        let directory = Directory::new("directory");
        let inner = directory.0.join("data.bin");
        std::fs::create_dir(&inner).expect("a directory");
        let error = read_plain_file(&inner).expect_err("a directory is refused");
        assert_eq!(error.kind(), std::io::ErrorKind::PermissionDenied);
    }
}
