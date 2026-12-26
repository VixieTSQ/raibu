use std::{
    fmt::{self, Debug},
    sync::{
        atomic::{AtomicI64, Ordering},
        Arc,
    },
};

use serde::Serializer;
use tokio::sync::Notify;

struct Shared {
    permits_available: AtomicI64,
    reclaim_notification: Notify,
}

pub(super) struct ViewerCountOwner {
    max_viewers: u32,
    inner: Arc<Shared>,
}

#[derive(Clone)]
pub struct ViewerCount {
    inner: Arc<Shared>,
}

pub struct ViewerCountAllocation {
    inner: Option<Arc<Shared>>,
}

impl ViewerCountOwner {
    pub fn new(max_viewers: u32) -> Self {
        let inner = Arc::new(Shared {
            permits_available: AtomicI64::new(i64::from(max_viewers)),
            reclaim_notification: Notify::new(),
        });

        Self { max_viewers, inner }
    }

    pub fn set_max_viewers(&mut self, new_max_viewers: u32) {
        let difference = i64::from(new_max_viewers) - i64::from(self.max_viewers);

        // TODO: Prove a weaker ordering here
        self.inner
            .permits_available
            .fetch_add(difference, Ordering::SeqCst);
        self.max_viewers = new_max_viewers;

        if difference.is_negative() && difference != 0 {
            self.inner.reclaim_notification.notify_waiters();
        }
    }

    // TODO: Report viewer count back up to convex database
    /// For metric purposes.
    pub fn get_viewer_count(&self) -> u32 {
        let permits_available = self.inner.permits_available.load(Ordering::Relaxed);
        let Ok(viewer_count) = (i64::from(self.max_viewers) - permits_available).try_into() else {
            unreachable!("Expected permits_available to be smaller than max viewer count");
        };

        viewer_count
    }

    pub fn get_handle(&self) -> ViewerCount {
        ViewerCount {
            inner: self.inner.clone(),
        }
    }
}

impl Drop for ViewerCountOwner {
    fn drop(&mut self) {
        // TODO: Prove a weaker ordering here
        self.inner
            .permits_available
            .store(i64::MIN, Ordering::SeqCst);

        self.inner.reclaim_notification.notify_waiters();
    }
}

impl Debug for ViewerCountOwner {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("ViewerCountOwner")
            .field(&self.get_viewer_count())
            .finish()
    }
}

impl ViewerCount {
    pub fn try_get_allocation(&self) -> Option<ViewerCountAllocation> {
        // TODO: Prove a weaker ordering here
        let mut permits_available = self.inner.permits_available.load(Ordering::SeqCst);

        loop {
            if permits_available.is_negative() || permits_available == 0 {
                break None;
            }

            // TODO: Prove a weaker ordering here
            match self.inner.permits_available.compare_exchange_weak(
                permits_available,
                permits_available - 1,
                Ordering::SeqCst,
                Ordering::SeqCst,
            ) {
                Ok(_) => {
                    break Some(ViewerCountAllocation {
                        inner: Some(Arc::clone(&self.inner)),
                    })
                }
                Err(new_current) => permits_available = new_current,
            }
        }
    }
}

impl Debug for ViewerCount {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.serialize_unit_struct("ViewerCount")
    }
}

impl ViewerCountAllocation {
    /// Returns upon giving up the allocation, either due to a new limit
    /// being imposed, or the stream ending.
    ///
    /// # Cancel Safety
    ///
    /// It is guaranteed that if cancelled, this method will not have already
    /// given up the allocation.
    ///
    /// # Panics
    ///
    /// This will panic if called after having already given up the allocation.
    pub async fn on_stop(&mut self) {
        let Some(inner) = &self.inner else {
            panic!("on_stop must not be called after returning previously");
        };

        loop {
            let notified = inner.reclaim_notification.notified();

            if Self::reclaim_if_needed(inner) {
                drop(notified);

                self.inner = None;

                break;
            }

            notified.await;
        }
    }

    fn reclaim_if_needed(inner: &Arc<Shared>) -> bool {
        // TODO: Prove a weaker ordering here
        let mut permits_available = inner.permits_available.load(Ordering::SeqCst);

        loop {
            if permits_available.is_positive() || permits_available == 0 {
                break false;
            }

            // TODO: Prove a weaker ordering here
            match inner.permits_available.compare_exchange_weak(
                permits_available,
                permits_available + 1,
                Ordering::SeqCst,
                Ordering::SeqCst,
            ) {
                Ok(_) => break true,
                Err(new_current) => permits_available = new_current,
            }
        }
    }
}

impl Drop for ViewerCountAllocation {
    fn drop(&mut self) {
        if let Some(inner) = &self.inner {
            // TODO: Prove a weaker ordering here
            inner.permits_available.fetch_add(1, Ordering::SeqCst);
        }
    }
}

impl Debug for ViewerCountAllocation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.serialize_unit_struct("ViewerCountAllocation")
    }
}
