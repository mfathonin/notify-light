//! SQLite connection owner and durable event operations.

mod update;
#[cfg(test)]
mod tests;

pub use update::{EventUpdate, UpdateKind};

use crate::arbitration::{ActiveNotification, ActiveState};
use notify_light_core::progress::Progress;
use rusqlite::{named_params, Connection, OpenFlags, OptionalExtension, TransactionBehavior};
use std::{fmt, path::Path, time::Duration};

const SCHEMA_VERSION: i64 = 1;
const APPLICATION_ID: i64 = 0x4E4C4954;
const MAX_ACTIVE: usize = 1024;
const SCHEMA: &str = include_str!("../../sql/schema-v1.sql");
const ACCEPT: &str = include_str!("../../sql/accept-event.sql");
const FIND_REQUEST: &str = include_str!("../../sql/find-request.sql");
const ACTIVE: &str = include_str!("../../sql/active-snapshot.sql");

#[derive(Debug)]
pub enum StorageError {
    InvalidInput(&'static str),
    IncompatibleDatabase { application_id: i64, version: i64 },
    ConflictingRequest,
    InvalidStoredRecord,
    SnapshotLimit,
    Database(rusqlite::Error),
}

impl fmt::Display for StorageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidInput(field) => write!(f, "invalid event storage input: {field}"),
            Self::IncompatibleDatabase { application_id, version } => {
                write!(f, "unsupported database identity/version ({application_id}, {version})")
            }
            Self::ConflictingRequest => f.write_str("request id reused with different event payload"),
            Self::InvalidStoredRecord => f.write_str("invalid persisted event record"),
            Self::SnapshotLimit => f.write_str("active notification snapshot exceeds limit"),
            Self::Database(error) => write!(f, "SQLite: {error}"),
        }
    }
}

impl std::error::Error for StorageError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Database(error) => Some(error),
            _ => None,
        }
    }
}

impl From<rusqlite::Error> for StorageError {
    fn from(error: rusqlite::Error) -> Self {
        // The canonical insert uses this extended result for conflicting retries.
        if matches!(&error, rusqlite::Error::SqliteFailure(code, Some(message))
            if code.extended_code.get() == rusqlite::ffi::SQLITE_CONSTRAINT_TRIGGER
                && message == "request id reused with different event payload")
        {
            Self::ConflictingRequest
        } else {
            Self::Database(error)
        }
    }
}

/// A committed event revision; retries return the original revision.
#[derive(Debug, PartialEq, Eq)]
pub struct Receipt {
    pub revision: u64,
    pub duplicate: bool,
}

/// Owns one connection. The server must serialize mutations through this owner.
pub struct EventStore {
    connection: Connection,
}

impl EventStore {
    /// Open an explicitly selected database inside an application-owned directory.
    /// Does not create parent directories or listen on the network.
    pub fn open(path: &Path) -> Result<Self, StorageError> {
        if path.as_os_str().is_empty() || path == Path::new(":memory:") {
            return Err(StorageError::InvalidInput("database path"));
        }
        let connection = Connection::open_with_flags(
            path,
            OpenFlags::SQLITE_OPEN_READ_WRITE
                | OpenFlags::SQLITE_OPEN_CREATE
                | OpenFlags::SQLITE_OPEN_NOFOLLOW,
        )?;
        Self::initialize(connection)
    }

    fn initialize(mut connection: Connection) -> Result<Self, StorageError> {
        connection.busy_timeout(Duration::from_secs(5))?;
        connection.pragma_update(None, "foreign_keys", true)?;
        connection.pragma_update(None, "trusted_schema", false)?;
        connection.pragma_update(None, "synchronous", "FULL")?;
        // Check identity and create the schema under the same writer lock.
        let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let application_id: i64 = transaction.pragma_query_value(None, "application_id", |row| row.get(0))?;
        let version: i64 = transaction.pragma_query_value(None, "user_version", |row| row.get(0))?;
        match (application_id, version) {
            (APPLICATION_ID, SCHEMA_VERSION) => {}
            (0, 0) => {
                let objects: i64 = transaction.query_row(
                    "SELECT count(*) FROM sqlite_schema",
                    [],
                    |row| row.get(0),
                )?;
                if objects != 0 {
                    return Err(StorageError::IncompatibleDatabase { application_id, version });
                }
                transaction.execute_batch(SCHEMA)?;
            }
            _ => return Err(StorageError::IncompatibleDatabase { application_id, version }),
        }
        transaction.commit()?;
        Ok(Self { connection })
    }

    /// Accept one normalized routed update, or return the original retry receipt.
    /// The transaction is committed before returning success.
    pub fn accept(&mut self, update: EventUpdate<'_>, accepted_at: u64) -> Result<Receipt, StorageError> {
        let sql = update.to_sql(accepted_at)?;
        let transaction = self.connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let revision: Option<i64> = transaction.query_row(
            ACCEPT,
            named_params! {
                ":source": update.source,
                ":target": update.target,
                ":request_id": update.request_id,
                ":correlation": update.correlation,
                ":kind": sql.kind,
                ":progress": sql.progress,
                ":priority": sql.priority,
                ":expires_at": sql.expires_at,
                ":accepted_at": sql.accepted_at,
            },
            |row| row.get(0),
        ).optional()?;
        let duplicate = revision.is_none();
        let revision = match revision {
            Some(revision) => revision,
            None => transaction.query_row(
                FIND_REQUEST,
                named_params! {
                    ":source": update.source,
                    ":target": update.target,
                    ":request_id": update.request_id,
                },
                |row| row.get(0),
            )?,
        };
        let revision = valid_revision(revision)?;
        if !duplicate && matches!(update.kind, UpdateKind::Active { .. }) {
            let mut statement = transaction.prepare(ACTIVE)?;
            let mut rows = statement.query(named_params! {
                ":target": update.target,
                ":now": sql.accepted_at,
                ":limit": (MAX_ACTIVE + 1) as i64,
            })?;
            let mut count = 0;
            while rows.next()?.is_some() {
                count += 1;
                if count > MAX_ACTIVE {
                    return Err(StorageError::SnapshotLimit);
                }
            }
        }
        transaction.commit()?;
        Ok(Receipt { revision, duplicate })
    }

    /// Accept a one-shot alert from an adapter with no caller-supplied request ID.
    /// Refresh the adapter's current alert instead of accumulating active alerts.
    pub fn accept_transient_alert(
        &mut self,
        source: &str,
        target: &str,
        priority: i32,
        accepted_at: u64,
        ttl_seconds: u64,
    ) -> Result<(u64, String), StorageError> {
        let sql_time = update::sqlite_time("accepted_at", accepted_at)?;
        let expires_at = accepted_at
            .checked_add(ttl_seconds)
            .ok_or(StorageError::InvalidInput("expires_at"))?;
        let (request_id, date): (String, String) = self.connection.query_row(
            "SELECT lower(hex(randomblob(16))), strftime('%Y-%m-%dT%H:%M:%SZ', ?1, 'unixepoch')",
            [sql_time],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?;
        let receipt = self.accept(
            EventUpdate {
                source,
                target,
                request_id: &request_id,
                correlation: "gotify-alert",
                kind: UpdateKind::Active {
                    state: ActiveState::Alert,
                    priority,
                    expires_at: Some(expires_at),
                },
            },
            accepted_at,
        )?;
        Ok((receipt.revision, date))
    }

    /// Read the current eligible records. Never truncate silently because doing
    /// so could hide a higher-priority alert. No writes or timers are involved.
    pub fn active_snapshot(&self, target: &str, now: u64) -> Result<Vec<ActiveNotification>, StorageError> {
        update::validate_identity("target", target)?;
        let now = update::sqlite_time("now", now)?;
        let mut statement = self.connection.prepare(ACTIVE)?;
        let mut rows = statement.query(named_params! {
            ":target": target,
            ":now": now,
            ":limit": (MAX_ACTIVE + 1) as i64,
        })?;
        let mut snapshot = Vec::new();
        while let Some(row) = rows.next()? {
            if snapshot.len() == MAX_ACTIVE {
                return Err(StorageError::SnapshotLimit);
            }
            let kind: String = row.get("kind")?;
            let progress: Option<f64> = row.get("progress")?;
            let state = match (kind.as_str(), progress) {
                ("progress", Some(value)) => ActiveState::Progress(
                    Progress::from_percent(value).ok_or(StorageError::InvalidStoredRecord)?,
                ),
                ("indeterminate", None) => ActiveState::Indeterminate,
                ("alert", None) => ActiveState::Alert,
                _ => return Err(StorageError::InvalidStoredRecord),
            };
            let expiry: Option<i64> = row.get("expires_at")?;
            snapshot.push(ActiveNotification {
                source: row.get("source")?,
                target: row.get("target")?,
                correlation: row.get("correlation")?,
                state,
                priority: row.get("priority")?,
                revision: valid_revision(row.get("revision")?)?,
                expires_at: expiry.map(u64::try_from).transpose()
                    .map_err(|_| StorageError::InvalidStoredRecord)?,
            });
        }
        Ok(snapshot)
    }
}

fn valid_revision(revision: i64) -> Result<u64, StorageError> {
    if revision <= 0 {
        return Err(StorageError::InvalidStoredRecord);
    }
    Ok(revision as u64)
}
