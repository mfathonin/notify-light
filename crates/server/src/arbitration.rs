//! Select the effective notification for a logical device.

use notify_light_core::progress::Progress;

/// A still-active notification, not an instruction to render a particular effect.
#[derive(Clone, Copy, Debug)]
pub enum ActiveState {
    Progress(Progress),
    Indeterminate,
    Alert,
}

/// Current state of one routed notification. The persistence layer must supply
/// at most one current record per (source, correlation, target), with a unique
/// server-assigned revision for each accepted update.
#[derive(Clone, Debug)]
pub struct ActiveNotification {
    pub source: String,
    pub correlation: String,
    pub target: String,
    pub state: ActiveState,
    pub priority: i32,
    pub revision: u64,
    /// Unix seconds; None means no automatic expiry.
    pub expires_at: Option<u64>,
}

impl ActiveNotification {
    fn is_active_at(&self, now: u64) -> bool {
        self.expires_at.is_none_or(|expiry| now < expiry)
    }
}

/// Select from a snapshot of current notifications. No selection means idle.
/// Higher priority wins; at equal priority the latest accepted update wins.
/// The clock is supplied by the caller, so the decision can be replayed.
pub fn effective_notification<'a>(
    notifications: &'a [ActiveNotification],
    target: &str,
    now: u64,
) -> Option<&'a ActiveNotification> {
    notifications
        .iter()
        .filter(|event| event.target == target && event.is_active_at(now))
        .max_by_key(|event| (event.priority, event.revision))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn notification(
        correlation: &str,
        target: &str,
        state: ActiveState,
        priority: i32,
        revision: u64,
        expires_at: Option<u64>,
    ) -> ActiveNotification {
        ActiveNotification {
            source: "example".into(),
            correlation: correlation.into(),
            target: target.into(),
            state,
            priority,
            revision,
            expires_at,
        }
    }

    #[test]
    fn priority_preempts_then_restores_latest_progress() {
        let mut events = vec![
            notification("backup", "ring", ActiveState::Progress(Progress::from_percent(25.0).unwrap()), 0, 1, None),
            notification("alert", "ring", ActiveState::Alert, 10, 2, Some(100)),
        ];
        // A newer progress update is stored even while an alert is visible.
        events[0].state = ActiveState::Progress(Progress::from_percent(75.0).unwrap());
        events[0].revision = 3;
        assert_eq!(effective_notification(&events, "ring", 99).unwrap().correlation, "alert");
        let restored = effective_notification(&events, "ring", 100).unwrap();
        assert!(matches!(restored.state, ActiveState::Progress(progress) if progress.percent() == 75.0));
        // A resolved event is removed by the owner of the snapshot.
        events.clear();
        assert!(effective_notification(&events, "ring", 100).is_none());
    }

    #[test]
    fn equal_priority_uses_revision_and_never_routes_to_another_target() {
        let events = [
            notification("new", "ring", ActiveState::Indeterminate, -1, 2, None),
            notification("old", "ring", ActiveState::Alert, -1, 1, None),
            notification("elsewhere", "strip", ActiveState::Alert, 100, 3, None),
        ];
        assert_eq!(effective_notification(&events, "ring", 0).unwrap().correlation, "new");
        assert!(effective_notification(&events, "missing", 0).is_none());
    }
}
