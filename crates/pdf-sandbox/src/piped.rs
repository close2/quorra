//! A worker's two pipes, each on a thread that owns it, where the platform cannot poll one.
//!
//! On unix a poll before each read and each write is what makes a request's allowance interrupt
//! them. Windows has no poll that reaches an anonymous pipe, so there the calls block on threads
//! and the parent waits on channels, whose own timeout is the allowance's. A call that is still
//! blocked when the parent gives up ends when the worker is killed and its ends of the pipes close.
//!
//! Plain `std`, and built for tests on every platform, because what it promises — that nothing a
//! worker does or leaves undone holds the parent or fills it — is a claim about these threads and
//! not about Windows.

use std::io::{Read, Write};
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, sync_channel};

use crate::{Allowance, SandboxError};

/// The most one read of the worker's output takes.
const CHUNK: usize = 64 * 1024;

/// How many chunks wait for the parent before the thread stops reading.
///
/// The parent takes from the channel only while it reads an answer, so between two answers this is
/// everything a worker that writes without end can put in the parent's memory; then the pipe is
/// full and the worker blocks, as it does on unix. A few, so that a raster is read ahead of the
/// parent's copying of it.
const CHUNKS_HELD: usize = 4;

/// The worker's output, delivered through a channel that holds [`CHUNKS_HELD`] of its chunks: an
/// empty chunk is the end of the output, and an error ends the thread.
///
/// # Errors
///
/// [`SandboxError::Spawn`] where the thread was not started.
pub(crate) fn read_on_a_thread(
    mut output: impl Read + Send + 'static,
) -> Result<Receiver<std::io::Result<Vec<u8>>>, SandboxError> {
    let (sender, receiver) = sync_channel(CHUNKS_HELD);
    std::thread::Builder::new()
        .name("pdf-sandbox-reader".to_owned())
        .spawn(move || {
            let mut chunk = vec![0u8; CHUNK];
            loop {
                match output.read(&mut chunk) {
                    Ok(0) => {
                        let _ = sender.send(Ok(Vec::new()));
                        return;
                    }
                    Ok(count) => {
                        let Some(read) = chunk.get(..count) else {
                            return;
                        };
                        if sender.send(Ok(read.to_vec())).is_err() {
                            return;
                        }
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
                    Err(error) => {
                        let _ = sender.send(Err(error));
                        return;
                    }
                }
            }
        })
        .map_err(SandboxError::Spawn)?;
    Ok(receiver)
}

/// The worker's input, written by a thread that owns it.
#[derive(Debug)]
pub(crate) struct Writer {
    /// The bytes to write next.
    requests: SyncSender<Vec<u8>>,
    /// How each write ended.
    written: Receiver<std::io::Result<()>>,
}

impl Writer {
    /// A thread that writes what it is handed to `input`, until this is dropped or a write fails.
    ///
    /// # Errors
    ///
    /// [`SandboxError::Spawn`] where the thread was not started.
    pub(crate) fn start(mut input: impl Write + Send + 'static) -> Result<Self, SandboxError> {
        let (requests, asked) = sync_channel::<Vec<u8>>(1);
        let (ended, written) = sync_channel(1);
        std::thread::Builder::new()
            .name("pdf-sandbox-writer".to_owned())
            .spawn(move || {
                while let Ok(request) = asked.recv() {
                    let done = input.write_all(&request).and_then(|()| input.flush());
                    let failed = done.is_err();
                    if ended.send(done).is_err() || failed {
                        return;
                    }
                }
            })
            .map_err(SandboxError::Spawn)?;
        Ok(Self { requests, written })
    }

    /// Hands `request` to the thread and waits for it to be written, giving up when `allowance` is
    /// spent. The inner result is the pipe's own, for a caller that can say why it failed.
    ///
    /// After either refusal the writer is not used again: the thread may still be blocked in the
    /// write it was given.
    ///
    /// # Errors
    ///
    /// The allowance's refusal, where the worker did not read the request within it.
    pub(crate) fn write(
        &self,
        request: Vec<u8>,
        allowance: &Allowance,
    ) -> Result<std::io::Result<()>, SandboxError> {
        let ended = || Ok(Err(std::io::ErrorKind::BrokenPipe.into()));
        if self.requests.send(request).is_err() {
            return ended();
        }
        loop {
            match self.written.recv_timeout(allowance.next_wait()?) {
                Ok(done) => return Ok(done),
                // The allowance decides whether to go on.
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return ended(),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io::Write as _;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::{Duration, Instant};

    use super::{CHUNK, CHUNKS_HELD, Writer, read_on_a_thread};
    use crate::{Allowance, SandboxError};

    /// A worker that writes without end, with nobody asking it anything, is held by its pipe: what
    /// is taken from it is the channel's chunks, the one in the thread's hands and the pipe itself.
    #[test]
    fn an_unread_output_holds_the_worker_and_not_the_parent_s_memory() {
        let (output, mut worker_end) = std::io::pipe().expect("a pipe");
        let taken = Arc::new(AtomicUsize::new(0));
        let counted = Arc::clone(&taken);
        let worker = std::thread::spawn(move || {
            let piece = [7u8; 4096];
            while worker_end.write_all(&piece).is_ok() {
                counted.fetch_add(piece.len(), Ordering::SeqCst);
            }
        });
        let receiver = read_on_a_thread(output).expect("a thread starts");
        std::thread::sleep(Duration::from_millis(500));
        // A pipe holds 64 KiB on Linux and less elsewhere; a mebibyte is past its largest default.
        let most = CHUNK
            .saturating_mul(CHUNKS_HELD.saturating_add(1))
            .saturating_add(1 << 20);
        assert!(
            taken.load(Ordering::SeqCst) <= most,
            "{} bytes taken with nobody receiving",
            taken.load(Ordering::SeqCst)
        );
        let first = receiver.recv().expect("a chunk").expect("read");
        assert!(!first.is_empty() && first.iter().all(|byte| *byte == 7));
        // The thread's next send fails, it drops the pipe, and the worker's write fails with it.
        drop(receiver);
        worker.join().expect("the worker's thread ends");
    }

    /// A worker that reads nothing: the write is given up at the allowance and not waited for.
    #[test]
    fn a_request_nobody_reads_is_given_up_at_the_allowance() {
        let (worker_end, input) = std::io::pipe().expect("a pipe");
        let writer = Writer::start(input).expect("a thread starts");
        let allowance = Allowance::since(None, Duration::from_millis(100), Instant::now());
        assert!(matches!(
            writer.write(vec![0; 4 << 20], &allowance),
            Err(SandboxError::Stalled { .. })
        ));
        drop(worker_end);
    }

    /// A request that is read is written whole, and one written to a closed pipe says so.
    #[test]
    fn a_request_is_written_whole_or_its_pipe_s_failure_is_answered() {
        use std::io::Read as _;

        let (mut worker_end, input) = std::io::pipe().expect("a pipe");
        let writer = Writer::start(input).expect("a thread starts");
        let allowance = Allowance::since(None, Duration::from_mins(1), Instant::now());
        let request: Vec<u8> = (0..=u8::MAX).cycle().take(1 << 20).collect();
        let sent = request.clone();
        let worker = std::thread::spawn(move || {
            let mut read = vec![0; 1 << 20];
            worker_end.read_exact(&mut read).expect("the whole request");
            read
        });
        writer
            .write(request, &allowance)
            .expect("within the allowance")
            .expect("written");
        // The worker's end closes with its thread.
        assert_eq!(worker.join().expect("the worker's thread ends"), sent);
        for _ in 0..2 {
            assert!(
                writer
                    .write(vec![0; 1 << 20], &allowance)
                    .expect("within the allowance")
                    .is_err()
            );
        }
    }
}
