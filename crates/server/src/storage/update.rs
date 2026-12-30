//! Normalize typed event updates at the persistence boundary.

use super::StorageError;
use crate::arbitration::ActiveState;

#[derive(Clone, Copy, Debug)]
pub enum UpdateKind {
    Active {
        state: ActiveState,
        priority: i32,
        expires_at: Option<u64>,
    },
    Complete,
    Recover,
    Acknowledge,
}

/// Authenticated source and resolved target are supplied by the eventual
/// ingress/routing layer; the store does not authenticate callers.
#[derive(Clone, Copy, Debug)]
pub struct EventUpdate<'a> {
    pub source: &'a str,
    pub target: &'a str,
    pub request_id: &'a str,
    pub correlation: &'a str,
    pub kind: UpdateKind,
}

pub(super) struct SqlUpdate {
    pub kind: &'static str,
    pub progress: Option<f64>,
    pub priority: Option<i32>,
    pub expires_at: Option<i64>,
    pub accepted_at: i64,
}

impl EventUpdate<'_> {
    pub(super) fn to_sql(self, accepted_at: u64) -> Result<SqlUpdate, StorageError> {
        validate_identity("source", self.source)?;
        validate_identity("target", self.target)?;
        validate_identity("request_id", self.request_id)?;
        validate_identity("correlation", self.correlation)?;
        let (kind, progress, priority, expiry) = match self.kind {
            UpdateKind::Active { state, priority, expires_at } => {
                let (kind, progress) = match state {
                    ActiveState::Progress(value) => ("progress", Some(value.percent())),
                    ActiveState::Indeterminate => ("indeterminate", None),
                    ActiveState::Alert => ("alert", None),
                };
                (kind, progress, Some(priority), expires_at)
            }
            UpdateKind::Complete => ("complete", None, None, None),
            UpdateKind::Recover => ("recover", None, None, None),
            UpdateKind::Acknowledge => ("acknowledge", None, None, None),
        };
        Ok(SqlUpdate {
            kind,
            progress,
            priority,
            expires_at: expiry.map(|value| sqlite_time("expires_at", value)).transpose()?,
            accepted_at: sqlite_time("accepted_at", accepted_at)?,
        })
    }
}

pub(super) fn validate_identity(field: &'static str, value: &str) -> Result<(), StorageError> {
    if value.trim().is_empty() || value.len() > 128 || value.chars().any(char::is_control) {
        return Err(StorageError::InvalidInput(field));
    }
    Ok(())
}

pub(super) fn sqlite_time(field: &'static str, value: u64) -> Result<i64, StorageError> {
    i64::try_from(value).map_err(|_| StorageError::InvalidInput(field))
}
