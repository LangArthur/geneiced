//! Runs blocking work (disk and network access) away from the interface and
//! the async executor.

use std::future::Future;

use geneiced_gedcom::ExportError;
use geneiced_storage::StorageError;
use geneiced_update::UpdateError;
use iced::futures::channel::oneshot;

/// An error a background job can end with.
pub trait JobError: Send + 'static {
    /// The job did not run to its end: its thread could not start, or it
    /// panicked.
    fn interrupted() -> Self;
}

impl JobError for StorageError {
    fn interrupted() -> Self {
        StorageError::Interrupted
    }
}

impl JobError for ExportError {
    fn interrupted() -> Self {
        ExportError::Interrupted
    }
}

impl JobError for UpdateError {
    fn interrupted() -> Self {
        UpdateError::Interrupted
    }
}

/// Runs `job` on a dedicated thread and resolves with its result.
///
/// Resolves with [`JobError::interrupted`] if the thread cannot start or the
/// job panics.
pub fn run<T, E, F>(job: F) -> impl Future<Output = Result<T, E>> + Send + 'static
where
    T: Send + 'static,
    E: JobError,
    F: FnOnce() -> Result<T, E> + Send + 'static,
{
    let (sender, receiver) = oneshot::channel();
    let spawned = std::thread::Builder::new()
        .name("geneiced-io".into())
        .spawn(move || {
            // The interface may have stopped waiting; nothing to do then.
            let _ = sender.send(job());
        });
    async move {
        if let Err(error) = spawned {
            tracing::error!(%error, "cannot start a background thread");
            return Err(E::interrupted());
        }
        receiver.await.unwrap_or_else(|_| Err(E::interrupted()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn results_and_panics_are_reported() {
        let ok = iced::futures::executor::block_on(run(|| Ok::<_, StorageError>(42)));
        assert_eq!(ok.ok(), Some(42));

        let panicked = iced::futures::executor::block_on(run(|| -> Result<(), StorageError> {
            panic!("simulated failure")
        }));
        assert!(matches!(panicked, Err(StorageError::Interrupted)));
    }
}
