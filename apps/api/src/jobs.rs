//! Periodic work done inside the API process.

use std::time::Duration;

use tokio::{sync::watch, time::MissedTickBehavior};

use crate::state::AppState;

const PUBLISH_EVERY: Duration = Duration::from_secs(30);
const CLEAN_EVERY: Duration = Duration::from_secs(60 * 60);

/// Deletes old notifications every [`CLEAN_EVERY`], until the sender side of
/// `stop` is dropped.
pub async fn clean_notifications(state: AppState, mut stop: watch::Receiver<()>) {
    let mut tick = tokio::time::interval(CLEAN_EVERY);
    tick.set_missed_tick_behavior(MissedTickBehavior::Delay);
    loop {
        tokio::select! {
            _ = stop.changed() => return,
            _ = tick.tick() => {}
        }
        match state.app.delete_old_notifications().await {
            Ok(0) => {}
            Ok(n) => tracing::info!(deleted = n, "old notifications deleted"),
            Err(e) => tracing::error!(error = %e, "could not delete old notifications"),
        }
    }
}

/// Publishes due chapters every [`PUBLISH_EVERY`], starting right away (which
/// catches up after downtime), until the sender side of `stop` is dropped.
pub async fn publish_scheduled(state: AppState, mut stop: watch::Receiver<()>) {
    let mut tick = tokio::time::interval(PUBLISH_EVERY);
    tick.set_missed_tick_behavior(MissedTickBehavior::Delay);
    loop {
        tokio::select! {
            _ = stop.changed() => return,
            _ = tick.tick() => {}
        }
        match state.app.publish_due_chapters().await {
            Ok(run) => state
                .metrics
                .record_scheduled_run(run.published, run.failed),
            // no run recorded: the alert on the last run time covers this
            Err(e) => tracing::error!(error = %e, "could not list the scheduled chapters"),
        }
    }
}
