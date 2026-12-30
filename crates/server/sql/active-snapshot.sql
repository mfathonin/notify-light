-- The Rust arbitration function remains the authority for priority selection.
-- Expired latest records are excluded, never replaced by older progress.
SELECT e.source, e.target, e.correlation, e.kind,
       e.progress, e.priority, e.revision, e.expires_at
FROM active_notifications AS a
JOIN event_updates AS e ON e.revision = a.revision
WHERE a.target = :target AND (e.expires_at IS NULL OR :now < e.expires_at)
LIMIT :limit;
