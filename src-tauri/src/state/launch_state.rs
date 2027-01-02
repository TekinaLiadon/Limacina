use std::future::Future;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use anyhow::Result;

use crate::utils::errors::LauncherError;

static LAUNCH_STEP_OWNER: AtomicU64 = AtomicU64::new(0);
static LAUNCH_STEP_COUNTER: AtomicU64 = AtomicU64::new(0);
#[cfg(not(test))]
static LAUNCH_CANCEL: AtomicBool = AtomicBool::new(false);
#[cfg(test)]
thread_local! {
    static LAUNCH_CANCEL: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

fn load_launch_cancel() -> bool {
    #[cfg(test)]
    {
        LAUNCH_CANCEL.with(std::cell::Cell::get)
    }
    #[cfg(not(test))]
    {
        LAUNCH_CANCEL.load(Ordering::SeqCst)
    }
}

fn store_launch_cancel(value: bool) {
    #[cfg(test)]
    {
        LAUNCH_CANCEL.with(|flag| flag.set(value));
    }
    #[cfg(not(test))]
    {
        LAUNCH_CANCEL.store(value, Ordering::SeqCst);
    }
}

#[derive(Debug)]
pub struct LaunchStepGuard {
    token: u64,
}

impl Drop for LaunchStepGuard {
    fn drop(&mut self) {
        if LAUNCH_STEP_OWNER
            .compare_exchange(self.token, 0, Ordering::SeqCst, Ordering::SeqCst)
            .is_ok()
        {
            store_launch_cancel(false);
        }
    }
}

pub fn try_acquire_launch_step() -> Result<LaunchStepGuard> {
    let token = LAUNCH_STEP_COUNTER.fetch_add(1, Ordering::SeqCst) + 1;
    LAUNCH_STEP_OWNER
        .compare_exchange(0, token, Ordering::SeqCst, Ordering::SeqCst)
        .map(|_| LaunchStepGuard { token })
        .map_err(|_| LauncherError::LaunchInProgress.into())
}

pub fn launch_in_progress() -> bool {
    LAUNCH_STEP_OWNER.load(Ordering::SeqCst) != 0
}

pub fn clear_launch_cancel() {
    store_launch_cancel(false);
}

pub fn request_launch_cancel() -> bool {
    if !launch_in_progress() {
        return false;
    }
    store_launch_cancel(true);
    true
}

pub fn is_launch_cancelled() -> bool {
    load_launch_cancel()
}

fn cancellation_requested(cancel: Option<&AtomicBool>) -> bool {
    is_launch_cancelled() || cancel.is_some_and(|flag| flag.load(Ordering::Relaxed))
}

pub async fn wait_until_cancelled(cancel: Option<&AtomicBool>) {
    loop {
        if cancellation_requested(cancel) {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
}

pub async fn cancellable<F: Future>(fut: F) -> Result<F::Output> {
    cancellable_with(fut, None).await
}

pub async fn cancellable_with<F: Future>(fut: F, cancel: Option<&AtomicBool>) -> Result<F::Output> {
    if cancellation_requested(cancel) {
        return Err(LauncherError::Cancelled.into());
    }
    tokio::select! {
        output = fut => Ok(output),
        () = wait_until_cancelled(cancel) => Err(LauncherError::Cancelled.into()),
    }
}

#[cfg(test)]
mod tests;
