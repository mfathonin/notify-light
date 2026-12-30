-- Initial durable event schema. Apply only to a new empty database inside
-- a caller-owned immediate transaction, with foreign keys enabled beforehand.

CREATE TABLE event_updates (
    revision INTEGER PRIMARY KEY AUTOINCREMENT,
    source TEXT NOT NULL CHECK (length(source) BETWEEN 1 AND 128),
    target TEXT NOT NULL CHECK (length(target) BETWEEN 1 AND 128),
    request_id TEXT NOT NULL CHECK (length(request_id) BETWEEN 1 AND 128),
    correlation TEXT NOT NULL CHECK (length(correlation) BETWEEN 1 AND 128),
    kind TEXT NOT NULL CHECK (kind IN (
        'progress', 'indeterminate', 'alert', 'complete', 'recover', 'acknowledge'
    )),
    progress REAL,
    priority INTEGER,
    expires_at INTEGER CHECK (expires_at >= 0),
    accepted_at INTEGER NOT NULL CHECK (accepted_at >= 0),
    UNIQUE (source, target, request_id),
    CHECK (
        (kind = 'progress' AND progress IS NOT NULL AND progress BETWEEN 0 AND 100)
        OR (kind <> 'progress' AND progress IS NULL)
    ),
    CHECK (
        (kind IN ('progress', 'indeterminate', 'alert')
         AND priority IS NOT NULL AND priority BETWEEN -2147483648 AND 2147483647)
        OR (kind IN ('complete', 'recover', 'acknowledge')
            AND priority IS NULL AND expires_at IS NULL)
    )
) STRICT;

-- Current projection: one pointer to the latest active update per route.
-- Only the event insert trigger writes this table. The ledger retains history.
CREATE TABLE active_notifications (
    source TEXT NOT NULL,
    target TEXT NOT NULL,
    correlation TEXT NOT NULL,
    revision INTEGER NOT NULL REFERENCES event_updates(revision),
    PRIMARY KEY (target, source, correlation)
) STRICT;

-- A retry with the same normalized payload is a no-op (including the revision
-- allocator). Reuse of that identity for different content is an error.
-- accepted_at is server metadata and does not participate in deduplication.
CREATE TRIGGER event_updates_deduplicate
BEFORE INSERT ON event_updates
WHEN EXISTS (
    SELECT 1 FROM event_updates
    WHERE source = NEW.source AND target = NEW.target AND request_id = NEW.request_id
)
BEGIN
    SELECT CASE WHEN EXISTS (
        SELECT 1 FROM event_updates
        WHERE source = NEW.source AND target = NEW.target AND request_id = NEW.request_id
          AND correlation = NEW.correlation AND kind = NEW.kind
          AND progress IS NEW.progress AND priority IS NEW.priority
          AND expires_at IS NEW.expires_at
    ) THEN RAISE(IGNORE)
    ELSE RAISE(ABORT, 'request id reused with different event payload')
    END;
END;

-- The accepted row and corresponding projection change are atomic.
CREATE TRIGGER event_updates_project
AFTER INSERT ON event_updates
BEGIN
    INSERT INTO active_notifications(source, target, correlation, revision)
        SELECT NEW.source, NEW.target, NEW.correlation, NEW.revision
        WHERE NEW.kind IN ('progress', 'indeterminate', 'alert')
        ON CONFLICT(target, source, correlation) DO UPDATE SET revision = excluded.revision;

    DELETE FROM active_notifications
        WHERE source = NEW.source AND target = NEW.target AND correlation = NEW.correlation
          AND NEW.kind IN ('complete', 'recover', 'acknowledge');
END;

PRAGMA application_id = 0x4E4C4954;
PRAGMA user_version = 1;
