//! Background writer that saves every change of an open tree immediately.
//!
//! Each batch of operations is written in its own transaction, in the order
//! the changes were made, by a dedicated thread so that the interface never
//! waits for the disk. When a write fails, the batch stays queued and later
//! batches wait behind it: the file always holds a consistent prefix of the
//! changes, and the next write or flush retries.

use std::collections::VecDeque;
use std::future::Future;
use std::path::PathBuf;
use std::sync::mpsc;
use std::thread::JoinHandle;

use futures_channel::oneshot;
use geneiced_core::{Operation, TreeSettings};
use rusqlite::Connection;

use crate::error::{Result, StorageError};
use crate::tree_file;

enum Request {
    Persist {
        operations: Vec<Operation>,
        done: oneshot::Sender<Result<()>>,
    },
    Flush {
        done: oneshot::Sender<Result<()>>,
    },
    SaveSettings {
        settings: TreeSettings,
        done: oneshot::Sender<Result<()>>,
    },
}

/// Handle to the writer thread of an open tree. Dropping it writes every
/// pending change before returning.
#[derive(Debug)]
pub struct Autosaver {
    sender: Option<mpsc::Sender<Request>>,
    worker: Option<JoinHandle<()>>,
    path: PathBuf,
}

impl Autosaver {
    pub(crate) fn spawn(connection: Connection, path: PathBuf) -> Result<Self> {
        let (sender, receiver) = mpsc::channel();
        let worker_path = path.clone();
        let worker = std::thread::Builder::new()
            .name("geneiced-autosave".into())
            .spawn(move || Worker::new(connection, worker_path).run(receiver))
            .map_err(|source| StorageError::io(&path, source))?;
        Ok(Self {
            sender: Some(sender),
            worker: Some(worker),
            path,
        })
    }

    /// Path of the tree file being written.
    pub fn path(&self) -> &std::path::Path {
        &self.path
    }

    /// Queues operations to be written in one transaction. The returned future
    /// resolves once they are on disk, or with the error that prevented it
    /// (they then stay queued and are retried).
    pub fn persist(
        &self,
        operations: Vec<Operation>,
    ) -> impl Future<Output = Result<()>> + Send + 'static {
        let (done, receiver) = oneshot::channel();
        self.send(Request::Persist { operations, done });
        Self::outcome(receiver)
    }

    /// Writes every pending change and moves the write-ahead log into the
    /// database file. Resolves once done.
    pub fn flush(&self) -> impl Future<Output = Result<()>> + Send + 'static {
        let (done, receiver) = oneshot::channel();
        self.send(Request::Flush { done });
        Self::outcome(receiver)
    }

    /// Writes the view options of the tree. They are independent of the
    /// tree's data, so they are written even when earlier changes are still
    /// waiting to be saved. Requests are handled in order: the last one wins.
    pub fn save_settings(
        &self,
        settings: TreeSettings,
    ) -> impl Future<Output = Result<()>> + Send + 'static {
        let (done, receiver) = oneshot::channel();
        self.send(Request::SaveSettings { settings, done });
        Self::outcome(receiver)
    }

    fn send(&self, request: Request) {
        let sent = self
            .sender
            .as_ref()
            .is_some_and(|sender| sender.send(request).is_ok());
        if !sent {
            // The receiver side is gone, so the request's reply channel was
            // dropped with it: the caller gets `WorkerStopped`.
            tracing::error!(path = %self.path.display(), "autosave worker is not running");
        }
    }

    async fn outcome(receiver: oneshot::Receiver<Result<()>>) -> Result<()> {
        receiver.await.unwrap_or(Err(StorageError::WorkerStopped))
    }
}

impl Drop for Autosaver {
    fn drop(&mut self) {
        // Closing the channel makes the worker write what is pending and stop.
        self.sender.take();
        if let Some(worker) = self.worker.take()
            && worker.join().is_err()
        {
            tracing::error!(path = %self.path.display(), "autosave worker panicked");
        }
    }
}

struct Batch {
    operations: Vec<Operation>,
    /// Taken once the outcome of the first attempt is reported.
    done: Option<oneshot::Sender<Result<()>>>,
}

struct Worker {
    connection: Connection,
    path: PathBuf,
    pending: VecDeque<Batch>,
}

impl Worker {
    fn new(connection: Connection, path: PathBuf) -> Self {
        Self {
            connection,
            path,
            pending: VecDeque::new(),
        }
    }

    fn run(mut self, receiver: mpsc::Receiver<Request>) {
        while let Ok(request) = receiver.recv() {
            match request {
                Request::Persist { operations, done } => {
                    self.pending.push_back(Batch {
                        operations,
                        done: Some(done),
                    });
                    // Errors were reported to the batch that failed.
                    let _ = self.write_pending();
                }
                Request::Flush { done } => {
                    let result = self
                        .write_pending()
                        .and_then(|()| tree_file::checkpoint(&self.connection));
                    // The caller may have stopped waiting; nothing to do then.
                    let _ = done.send(result);
                }
                Request::SaveSettings { settings, done } => {
                    let result = tree_file::save_settings(&mut self.connection, &settings);
                    if let Err(error) = &result {
                        tracing::error!(path = %self.path.display(), %error, "saving the view options failed");
                    }
                    let _ = done.send(result);
                }
            }
        }
        if let Err(error) = self
            .write_pending()
            .and_then(|()| tree_file::checkpoint(&self.connection))
        {
            tracing::error!(path = %self.path.display(), %error, "changes lost while closing the tree");
        }
    }

    /// Writes queued batches in order, stopping at the first failure.
    fn write_pending(&mut self) -> Result<()> {
        while let Some(batch) = self.pending.front_mut() {
            match tree_file::apply(&mut self.connection, &batch.operations) {
                Ok(()) => {
                    if let Some(done) = batch.done.take() {
                        let _ = done.send(Ok(()));
                    }
                    self.pending.pop_front();
                }
                Err(error) => {
                    tracing::error!(path = %self.path.display(), %error, "saving changes failed");
                    let message = error.to_string();
                    if let Some(done) = batch.done.take() {
                        let _ = done.send(Err(error));
                    }
                    return Err(StorageError::SaveFailed(message));
                }
            }
        }
        Ok(())
    }
}
