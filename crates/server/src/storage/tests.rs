use super::*;
use crate::arbitration::effective_notification;

fn progress(request_id: &str, percent: f64) -> EventUpdate<'_> {
    EventUpdate {
        source: "backup",
        target: "ring",
        request_id,
        correlation: "job",
        kind: UpdateKind::Active {
            state: ActiveState::Progress(Progress::from_percent(percent).unwrap()),
            priority: 0,
            expires_at: None,
        },
    }
}

fn memory() -> EventStore {
    EventStore::initialize(Connection::open_in_memory().unwrap()).unwrap()
}

#[test]
fn durable_reopen_retries_and_terminal_updates() {
    let dir = std::env::temp_dir().join(format!("notify-light-store-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    struct Cleanup(std::path::PathBuf);
    impl Drop for Cleanup {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    let _cleanup = Cleanup(dir.clone());
    let path = dir.join("events.db");
    {
        let mut store = EventStore::open(&path).unwrap();
        assert_eq!(store.accept(progress("r1", 25.0), 10).unwrap(), Receipt { revision: 1, duplicate: false });
    }
    let mut store = EventStore::open(&path).unwrap();
    assert_eq!(store.accept(progress("r1", 25.0), 11).unwrap(), Receipt { revision: 1, duplicate: true });
    assert!(matches!(store.accept(progress("r1", 50.0), 11), Err(StorageError::ConflictingRequest)));
    assert_eq!(store.accept(progress("r2", 75.0), 12).unwrap().revision, 2);
    let snapshot = store.active_snapshot("ring", 12).unwrap();
    assert!(matches!(snapshot[0].state, ActiveState::Progress(value) if value.percent() == 75.0));
    let complete = EventUpdate { kind: UpdateKind::Complete, ..progress("r3", 0.0) };
    assert_eq!(store.accept(complete, 13).unwrap().revision, 3);
    assert!(store.active_snapshot("ring", 13).unwrap().is_empty());
    drop(store);
    let mut store = EventStore::open(&path).unwrap();
    assert!(store.active_snapshot("ring", 14).unwrap().is_empty());
    assert_eq!(store.accept(complete, 14).unwrap(), Receipt { revision: 3, duplicate: true });
    assert!(store.accept(progress("r2", 75.0), 15).unwrap().duplicate);
    assert!(store.active_snapshot("ring", 15).unwrap().is_empty());
}

#[test]
fn priority_expiry_and_routing() {
    let mut store = memory();
    store.accept(progress("r1", 25.0), 10).unwrap();
    let alert = EventUpdate {
        source: "monitor",
        correlation: "incident",
        kind: UpdateKind::Active { state: ActiveState::Alert, priority: 10, expires_at: Some(20) },
        ..progress("a1", 0.0)
    };
    store.accept(alert, 11).unwrap();
    store.accept(progress("r2", 75.0), 12).unwrap();
    store.accept(EventUpdate { target: "other", ..alert }, 12).unwrap();
    let early = store.active_snapshot("ring", 19).unwrap();
    assert_eq!(early.len(), 2);
    assert_eq!(effective_notification(&early, "ring", 19).unwrap().correlation, "incident");
    let late = store.active_snapshot("ring", 20).unwrap();
    assert!(matches!(effective_notification(&late, "ring", 20).unwrap().state, ActiveState::Progress(value) if value.percent() == 75.0));
    assert_eq!(store.active_snapshot("other", 19).unwrap().len(), 1);
    assert!(store.active_snapshot("missing", 19).unwrap().is_empty());
    store.accept(EventUpdate { request_id: "a2", kind: UpdateKind::Acknowledge, ..alert }, 19).unwrap();
    assert_eq!(store.active_snapshot("ring", 19).unwrap().len(), 1);
    store.accept(EventUpdate { request_id: "a2", target: "other", kind: UpdateKind::Recover, ..alert }, 19).unwrap();
    assert!(store.active_snapshot("other", 19).unwrap().is_empty());
}

#[test]
fn reject_foreign_database_and_invalid_inputs() {
    let db = Connection::open_in_memory().unwrap();
    db.execute_batch("CREATE TABLE unrelated (id INTEGER);").unwrap();
    assert!(matches!(EventStore::initialize(db), Err(StorageError::IncompatibleDatabase { .. })));
    let db = Connection::open_in_memory().unwrap();
    db.pragma_update(None, "application_id", APPLICATION_ID).unwrap();
    db.pragma_update(None, "user_version", 2).unwrap();
    assert!(matches!(EventStore::initialize(db), Err(StorageError::IncompatibleDatabase { .. })));
    let mut store = memory();
    assert!(matches!(store.accept(progress("", 25.0), 0), Err(StorageError::InvalidInput("request_id"))));
    assert!(matches!(store.accept(progress("r\n1", 25.0), 0), Err(StorageError::InvalidInput("request_id"))));
    assert!(matches!(store.accept(progress("r1", 25.0), u64::MAX), Err(StorageError::InvalidInput("accepted_at"))));
    assert_eq!(store.accept(progress("r1", 25.0), 0).unwrap().revision, 1);
}

#[test]
fn active_capacity_does_not_commit_overflow() {
    let mut store = memory();
    for number in 0..MAX_ACTIVE {
        let id = number.to_string();
        let update = EventUpdate { correlation: &id, ..progress(&id, 50.0) };
        assert_eq!(store.accept(update, 1).unwrap().revision, number as u64 + 1);
    }
    let extra = EventUpdate { correlation: "extra", ..progress("extra", 50.0) };
    assert!(matches!(store.accept(extra, 1), Err(StorageError::SnapshotLimit)));
    assert_eq!(store.active_snapshot("ring", 1).unwrap().len(), MAX_ACTIVE);
    let terminal = EventUpdate { correlation: "0", kind: UpdateKind::Recover, ..progress("remove", 0.0) };
    assert_eq!(store.accept(terminal, 1).unwrap().revision, MAX_ACTIVE as u64 + 1);
    assert_eq!(store.accept(extra, 1).unwrap().revision, MAX_ACTIVE as u64 + 2);
}
