use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicU64, Ordering},
};

/// Cooperative cancellation token shared safely across GUI and worker threads.
#[derive(Clone, Debug)]
pub struct CancellationToken {
    cancelled: Arc<AtomicBool>,
}

impl Default for CancellationToken {
    fn default() -> Self {
        Self::new()
    }
}

impl CancellationToken {
    pub fn new() -> Self {
        Self {
            cancelled: Arc::new(AtomicBool::new(false)),
        }
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Release);
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Acquire)
    }
}

/// Progress message emitted by long-running background operations.
#[derive(Debug, Clone)]
pub struct ProgressUpdate {
    pub job_id: u64,
    pub message: String,
    pub completed: u64,
    pub total: Option<u64>,
}

/// Handle returned when starting a new cancellable job generation.
#[derive(Debug, Clone)]
pub struct JobHandle {
    pub id: u64,
    pub token: CancellationToken,
}

/// Tracks the latest generation ID so stale worker results cannot overwrite newer input.
#[derive(Debug)]
pub struct JobCoordinator {
    next_id: AtomicU64,
    active_id: AtomicU64,
    active_token: std::sync::Mutex<CancellationToken>,
}

impl Default for JobCoordinator {
    fn default() -> Self {
        Self::new()
    }
}

impl JobCoordinator {
    pub fn new() -> Self {
        Self {
            next_id: AtomicU64::new(1),
            active_id: AtomicU64::new(0),
            active_token: std::sync::Mutex::new(CancellationToken::new()),
        }
    }

    /// Cancels the previous active job (if any) and allocates a fresh generation handle.
    pub fn begin(&self) -> JobHandle {
        let id = self.next_id.fetch_add(1, Ordering::AcqRel);
        let token = CancellationToken::new();
        if let Ok(mut guard) = self.active_token.lock() {
            guard.cancel();
            *guard = token.clone();
        }
        self.active_id.store(id, Ordering::Release);
        JobHandle { id, token }
    }

    pub fn is_current(&self, job_id: u64) -> bool {
        self.active_id.load(Ordering::Acquire) == job_id
    }

    pub fn cancel_active(&self) {
        if let Ok(guard) = self.active_token.lock() {
            guard.cancel();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coordinator_cancels_previous_job_and_rejects_stale_id() {
        let coord = JobCoordinator::new();
        let first = coord.begin();
        assert!(coord.is_current(first.id));
        assert!(!first.token.is_cancelled());

        let second = coord.begin();
        assert!(first.token.is_cancelled());
        assert!(!second.token.is_cancelled());
        assert!(!coord.is_current(first.id));
        assert!(coord.is_current(second.id));

        coord.cancel_active();
        assert!(second.token.is_cancelled());
    }
}
