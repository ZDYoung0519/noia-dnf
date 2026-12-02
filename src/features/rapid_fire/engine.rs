pub use super::settings::Settings;
#[cfg(not(windows))]
use std::io;
#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::Worker;

pub struct WorkerStatus {
    pub higher_integrity: std::sync::atomic::AtomicBool,
    pub failed: std::sync::atomic::AtomicBool,
    changed: async_channel::Sender<()>,
}
impl WorkerStatus {
    pub fn new(changed: async_channel::Sender<()>) -> Self {
        Self {
            higher_integrity: Default::default(),
            changed,
            failed: Default::default(),
        }
    }

    pub fn report_failure(&self) {
        if !self.failed.swap(true, std::sync::atomic::Ordering::Relaxed) {
            let _ = self.changed.try_send(());
        }
    }
}

#[cfg(not(windows))]
pub struct Worker;
#[cfg(not(windows))]
impl Worker {
    pub fn start(_: Settings, _: std::sync::Arc<WorkerStatus>) -> io::Result<Self> {
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "Key repeat requires Windows",
        ))
    }
}
