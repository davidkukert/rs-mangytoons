//! Periodic work done inside the API process.

use std::time::Duration;

use tokio::{sync::watch, time::MissedTickBehavior};

use crate::state::AppState;

const PUBLISH_EVERY: Duration = Duration::from_secs(30);
const DELIVER_EVERY: Duration = Duration::from_secs(10);
const BILLING_EVERY: Duration = Duration::from_secs(30);
const COPIES_EVERY: Duration = Duration::from_secs(5);
const CLEAN_EVERY: Duration = Duration::from_secs(60 * 60);
const COLLECT_EVERY: Duration = Duration::from_secs(24 * 60 * 60);

/// Deletes old notifications and access records every [`CLEAN_EVERY`], until the sender side of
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
        if let Err(e) = state.app.forget_old_access().await {
            tracing::error!(error = %e, "could not delete old access records");
        }
    }
}

/// Deletes from the storage the images erased more than `media_gc_days` ago, every
/// [`COLLECT_EVERY`] and right away, until the sender side of `stop` is dropped.
pub async fn collect_media(state: AppState, mut stop: watch::Receiver<()>) {
    let days = state.config.media_gc_days;
    if days == 0 {
        return;
    }
    let mut tick = tokio::time::interval(COLLECT_EVERY);
    tick.set_missed_tick_behavior(MissedTickBehavior::Delay);
    loop {
        tokio::select! {
            _ = stop.changed() => return,
            _ = tick.tick() => {}
        }
        // can stop halfway: what is left goes in the next run
        let run = tokio::select! {
            _ = stop.changed() => return,
            run = state.app.collect_media_garbage(days) => run,
        };
        match run {
            Ok(0) => {}
            Ok(removed) => tracing::info!(removed, days, "media garbage collected"),
            Err(e) => tracing::error!(error = %e, "could not collect the erased media"),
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

/// Sends the push messages and daily e-mails that are due, every
/// [`DELIVER_EVERY`], until the sender side of `stop` is dropped.
pub async fn deliver_notices(state: AppState, mut stop: watch::Receiver<()>) {
    let mut tick = tokio::time::interval(DELIVER_EVERY);
    tick.set_missed_tick_behavior(MissedTickBehavior::Delay);
    loop {
        tokio::select! {
            _ = stop.changed() => return,
            _ = tick.tick() => {}
        }
        if let Err(e) = state.app.enqueue_digests(chrono::Utc::now()).await {
            tracing::error!(error = %e, "could not queue the daily e-mails");
        }
        // batch after batch while there is something, unless stopping
        while !stop.has_changed().unwrap_or(true) {
            match state.app.deliver_pending().await {
                Ok(0) => break,
                Ok(_) => {}
                Err(e) => {
                    tracing::error!(error = %e, "could not read the delivery queue");
                    break;
                }
            }
        }
    }
}

/// Checks purchases and refunds, and prepares renewals, every
/// [`BILLING_EVERY`], until the sender side of `stop` is dropped.
pub async fn keep_billing(state: AppState, mut stop: watch::Receiver<()>) {
    let mut tick = tokio::time::interval(BILLING_EVERY);
    tick.set_missed_tick_behavior(MissedTickBehavior::Delay);
    loop {
        tokio::select! {
            _ = stop.changed() => return,
            _ = tick.tick() => {}
        }
        if let Err(e) = state.app.billing_upkeep().await {
            tracing::error!(error = %e, "could not look after the purchases");
        }
    }
}

/// Makes the smaller copies of pages just uploaded, one at a time to leave the
/// processor to the requests, looking every [`COPIES_EVERY`] until the sender
/// side of `stop` is dropped.
pub async fn make_page_copies(state: AppState, mut stop: watch::Receiver<()>) {
    let mut tick = tokio::time::interval(COPIES_EVERY);
    tick.set_missed_tick_behavior(MissedTickBehavior::Delay);
    loop {
        tokio::select! {
            _ = stop.changed() => return,
            _ = tick.tick() => {}
        }
        while !stop.has_changed().unwrap_or(true) {
            match state.app.make_waiting_copies().await {
                Ok(true) => {}
                Ok(false) => break,
                Err(e) => {
                    tracing::error!(error = %e, "could not look for pages without copies");
                    break;
                }
            }
        }
    }
}
