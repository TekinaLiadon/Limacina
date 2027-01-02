use serde::Serialize;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use tauri::Emitter;

use crate::utils::logger_utils::global_app_handle;

const STEP_EVENT: &str = "launch-steps";
const INTEGRITY_EVENT: &str = "integrity-steps";
const JAVA_EVENT: &str = "java-download-steps";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StepChannel {
    Launch,
    Integrity,
    Java,
}

impl StepChannel {
    fn event_name(&self) -> &'static str {
        match self {
            StepChannel::Launch => STEP_EVENT,
            StepChannel::Integrity => INTEGRITY_EVENT,
            StepChannel::Java => JAVA_EVENT,
        }
    }
}

#[derive(Serialize, Clone, PartialEq, Debug)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum StepEvent {
    Started {
        id: String,
        label: String,
    },
    Progress {
        id: String,
        current: u64,
        total: u64,
    },
    Detail {
        id: String,
        text: String,
    },
    Finished {
        id: String,
        skipped: bool,
    },
    Failed {
        id: String,
        message: String,
    },
}

fn emit_step_event(channel: StepChannel, event: &StepEvent) {
    #[cfg(test)]
    test_capture::record(channel, event);
    if let Some(app) = global_app_handle() {
        let _ = app.emit(channel.event_name(), event);
    }
}

#[cfg(test)]
pub(crate) mod test_capture;

#[derive(Clone)]
pub struct StepHandle {
    id: &'static str,
    state: Arc<StepState>,
    channel: StepChannel,
}

struct StepState {
    current: AtomicU64,
    total: AtomicU64,
    order: Mutex<()>,
}

impl StepHandle {
    pub fn start(id: &'static str, label: impl Into<String>) -> Self {
        Self::start_channel(StepChannel::Launch, id, label)
    }

    pub fn start_channel(channel: StepChannel, id: &'static str, label: impl Into<String>) -> Self {
        let handle = Self {
            id,
            state: Arc::new(StepState {
                current: AtomicU64::new(0),
                total: AtomicU64::new(0),
                order: Mutex::new(()),
            }),
            channel,
        };
        emit_step_event(
            channel,
            &StepEvent::Started {
                id: id.to_string(),
                label: label.into(),
            },
        );
        handle
    }

    pub fn detail(&self, text: &str) {
        emit_step_event(
            self.channel,
            &StepEvent::Detail {
                id: self.id.to_string(),
                text: text.to_string(),
            },
        );
    }

    fn emit_progress(&self, current: u64, total: u64) {
        emit_step_event(
            self.channel,
            &StepEvent::Progress {
                id: self.id.to_string(),
                current,
                total,
            },
        );
    }

    pub fn set_total(&self, total: u64) {
        let _order = self.state.order.lock().unwrap_or_else(|e| e.into_inner());
        self.state.current.store(0, Ordering::Relaxed);
        self.state.total.store(total, Ordering::Relaxed);
        self.emit_progress(0, total);
    }

    pub fn inc(&self) {
        let _order = self.state.order.lock().unwrap_or_else(|e| e.into_inner());
        let mut current = self.state.current.fetch_add(1, Ordering::Relaxed) + 1;
        let total = self.state.total.load(Ordering::Relaxed);
        if total > 0 {
            current = current.min(total);
        }
        self.emit_progress(current, total);
    }

    pub fn set_current(&self, current: u64) {
        let _order = self.state.order.lock().unwrap_or_else(|e| e.into_inner());
        let total = self.state.total.load(Ordering::Relaxed);
        let current = if total > 0 {
            current.min(total)
        } else {
            current
        };
        self.state.current.store(current, Ordering::Relaxed);
        self.emit_progress(current, total);
    }

    pub fn finish(self, skipped: bool) {
        emit_step_event(
            self.channel,
            &StepEvent::Finished {
                id: self.id.to_string(),
                skipped,
            },
        );
    }

    pub fn fail(self, message: impl Into<String>) {
        emit_step_event(
            self.channel,
            &StepEvent::Failed {
                id: self.id.to_string(),
                message: message.into(),
            },
        );
    }
}

#[macro_export]
macro_rules! step_try {
    ($step:expr, $expr:expr) => {
        match $expr {
            Ok(value) => value,
            Err(error) => {
                $step.fail(error.to_string());
                return Err(error.into());
            }
        }
    };
}

#[cfg(test)]
mod tests;
