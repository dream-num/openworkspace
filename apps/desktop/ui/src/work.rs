//! Blocking work off the main thread: calls to the workspace, and whatever reads files. A few threads take it in
//! turn, so that a slow answer holds up neither the interface nor the pool the framework draws with.

use futures_channel::oneshot;
use std::{
    any::Any,
    sync::{Arc, LazyLock, Mutex, mpsc},
    thread,
};

type Job = Box<dyn FnOnce() + Send>;
const THREADS: usize = 8;

static JOBS: LazyLock<mpsc::Sender<Job>> = LazyLock::new(|| pool(THREADS));
static PREVIEWS: LazyLock<mpsc::Sender<Job>> = LazyLock::new(|| pool(2));

fn pool(threads: usize) -> mpsc::Sender<Job> {
    let (send, take) = mpsc::channel::<Job>();
    let take = Arc::new(Mutex::new(take));
    for _ in 0..threads {
        let take = take.clone();
        thread::Builder::new()
            .name("work".into())
            .spawn(move || {
                loop {
                    let job = take.lock().unwrap().recv();
                    match job {
                        // A job that panics is that job's failure: its answer never comes, and the thread goes on.
                        Ok(job) => {
                            drop(std::panic::catch_unwind(std::panic::AssertUnwindSafe(job)))
                        }
                        Err(_) => return,
                    }
                }
            })
            .expect("a thread starts");
    }
    send
}

/// Keep memory-intensive conversions separate from ordinary calls, including during a batch open.
pub fn preview<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
) -> oneshot::Receiver<T> {
    let (send, answer) = oneshot::channel();
    let _ = PREVIEWS.send(Box::new(move || {
        if !send.is_canceled() {
            let _ = send.send(work());
        }
    }));
    answer
}

/// What came of some work, whatever it is. The client asks for thousands of different answers. What carries them from
/// one thread to another is there once for all of them, which keeps the program small.
pub type Found = Box<dyn Any + Send>;

/// Work whose answer is of the kind that whoever asked for it knows.
pub type Finds = Box<dyn FnOnce() -> Found + Send>;

/// An answer as what it was before.
pub fn found<T: 'static>(found: Found) -> T {
    *found
        .downcast()
        .expect("an answer is of the kind that was asked for")
}

/// Does `work` on one of the threads. The answer is an error where the work panicked.
pub fn aside<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> oneshot::Receiver<T> {
    let (send, answer) = oneshot::channel();
    let _ = JOBS.send(Box::new(move || drop(send.send(work()))));
    answer
}

/// The same for what may take minutes, such as a file on its way: on a thread of its own.
pub fn apart<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> oneshot::Receiver<T> {
    let (send, answer) = oneshot::channel();
    thread::Builder::new()
        .name("apart".into())
        .spawn(move || drop(send.send(work())))
        .expect("a thread starts");
    answer
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn preview_batch_bounds_running_jobs_and_skips_closed_windows() {
        let (arrived, next) = mpsc::channel();
        let (release, go) = mpsc::channel();
        let go = Arc::new(Mutex::new(go));
        let mut jobs = Vec::new();
        for i in 0..5 {
            let arrived = arrived.clone();
            let go = go.clone();
            jobs.push(preview(move || {
                arrived.send(i).unwrap();
                go.lock().unwrap().recv().unwrap();
            }));
        }
        let receive = || next.recv_timeout(Duration::from_secs(5)).unwrap();
        let mut first = [receive(), receive()];
        first.sort();
        assert_eq!(first, [0, 1]);
        drop(jobs.remove(2));
        assert!(next.recv_timeout(Duration::from_millis(100)).is_err());
        release.send(()).unwrap();
        assert_eq!(receive(), 3);
        release.send(()).unwrap();
        assert_eq!(receive(), 4);
        release.send(()).unwrap();
        release.send(()).unwrap();
    }
}
