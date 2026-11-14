//! Runs blocking work (disk access) away from the interface and the async
//! executor.

use std::future::Future;

use geneiced_storage::StorageError;
use iced::futures::channel::oneshot;

/// Runs `job` on a dedicated thread and resolves with its result.
///
/// Resolves with [`StorageError::Interrupted`] if the thread cannot start or
/// the job panics.
pub fn run<T, F>(job: F) -> impl Future<Output = Result<T, StorageError>> + Send + 'static
where
    T: Send + 'static,
    F: FnOnce() -> Result<T, StorageError> + Send + 'static,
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
            return Err(StorageError::Interrupted);
        }
        receiver.await.unwrap_or(Err(StorageError::Interrupted))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn results_and_panics_are_reported() {
        let ok = iced::futures::executor::block_on(run(|| Ok(42)));
        assert_eq!(ok.ok(), Some(42));

        let panicked = iced::futures::executor::block_on(run(|| -> Result<(), StorageError> {
            panic!("simulated failure")
        }));
        assert!(matches!(panicked, Err(StorageError::Interrupted)));
    }
}
