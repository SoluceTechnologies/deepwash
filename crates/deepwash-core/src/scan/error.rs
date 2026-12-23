#[derive(Debug, thiserror::Error)]
pub enum WalkerError {
    #[error(
        "the threads that read folders could not be started: {0}. Close some programs, then try again"
    )]
    ThreadsNotStarted(#[from] rayon::ThreadPoolBuildError),
}
