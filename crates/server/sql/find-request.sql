-- Retrieve the original accepted revision after an identical retry.
SELECT revision
FROM event_updates
WHERE source = :source AND target = :target AND request_id = :request_id;
