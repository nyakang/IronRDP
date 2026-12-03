use core::num::NonZeroU32;
use core::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;

use tokio::sync::{OwnedSemaphorePermit, Semaphore};

/// Aggregate decoded-output accounting; no framebuffer or session contents are retained.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct OutputPixelBudgetSnapshot {
    pub limit_bytes: usize,
    pub current_bytes: usize,
    pub peak_bytes: usize,
    pub blocked_waits: u64,
}

#[derive(Debug)]
struct BudgetState {
    semaphore: Arc<Semaphore>,
    used: AtomicUsize,
    peak: AtomicUsize,
    blocked_waits: AtomicU64,
}

#[derive(Debug)]
struct Lease {
    permit: OwnedSemaphorePermit,
    budget: Arc<BudgetState>,
}

impl Drop for Lease {
    fn drop(&mut self) {
        self.budget.used.fetch_sub(self.permit.num_permits(), Ordering::Relaxed);
    }
}

/// A reservation that follows decoded pixels until their consumer releases them.
/// Cloning shares the reservation rather than charging the same allocation again.
#[derive(Clone, Debug)]
pub struct OutputPixelLease(Arc<Lease>);

impl OutputPixelLease {
    /// Number of decoded pixel bytes reserved by this lease.
    pub fn bytes(&self) -> usize {
        self.0.permit.num_permits()
    }
}

#[derive(Clone)]
pub(super) struct PixelBudget {
    state: Arc<BudgetState>,
    limit: NonZeroU32,
}

impl PixelBudget {
    pub(super) fn new(limit: NonZeroU32) -> Self {
        Self {
            state: Arc::new(BudgetState {
                semaphore: Arc::new(Semaphore::new(
                    usize::try_from(limit.get()).expect("pixel budget fits in usize"),
                )),
                used: AtomicUsize::new(0),
                peak: AtomicUsize::new(0),
                blocked_waits: AtomicU64::new(0),
            }),
            limit,
        }
    }

    pub(super) fn limit(&self) -> usize {
        usize::try_from(self.limit.get()).expect("pixel budget fits in usize")
    }

    pub(super) fn snapshot(&self) -> OutputPixelBudgetSnapshot {
        OutputPixelBudgetSnapshot {
            limit_bytes: self.limit(),
            current_bytes: self.state.used.load(Ordering::Relaxed),
            peak_bytes: self.state.peak.load(Ordering::Relaxed),
            blocked_waits: self.state.blocked_waits.load(Ordering::Relaxed),
        }
    }

    pub(super) fn owns(&self, lease: &OutputPixelLease) -> bool {
        Arc::ptr_eq(&self.state, &lease.0.budget)
    }

    fn lease(&self, permit: OwnedSemaphorePermit) -> OutputPixelLease {
        let used = self.state.used.fetch_add(permit.num_permits(), Ordering::Relaxed) + permit.num_permits();
        self.state.peak.fetch_max(used, Ordering::Relaxed);
        OutputPixelLease(Arc::new(Lease {
            permit,
            budget: Arc::clone(&self.state),
        }))
    }

    pub(super) async fn reserve(&self, bytes: usize) -> Option<OutputPixelLease> {
        let bytes = u32::try_from(bytes).ok().filter(|bytes| *bytes <= self.limit.get())?;
        let permit = match Arc::clone(&self.state.semaphore).try_acquire_many_owned(bytes) {
            Ok(permit) => permit,
            Err(_) => {
                self.state.blocked_waits.fetch_add(1, Ordering::Relaxed);
                Arc::clone(&self.state.semaphore).acquire_many_owned(bytes).await.ok()?
            }
        };
        Some(self.lease(permit))
    }

    pub(super) fn try_reserve(&self, bytes: usize) -> Option<OutputPixelLease> {
        let bytes = u32::try_from(bytes).ok().filter(|bytes| *bytes <= self.limit.get())?;
        let permit = Arc::clone(&self.state.semaphore).try_acquire_many_owned(bytes).ok()?;
        Some(self.lease(permit))
    }
}
