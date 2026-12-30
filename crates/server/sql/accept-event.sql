-- Returns a revision for a new update; no row for an identical retry.
-- A conflicting retry raises SQLITE_CONSTRAINT_TRIGGER.
INSERT INTO event_updates (
    source, target, request_id, correlation, kind,
    progress, priority, expires_at, accepted_at
)
VALUES (
    :source, :target, :request_id, :correlation, :kind,
    :progress, :priority, :expires_at, :accepted_at
)
RETURNING revision;
