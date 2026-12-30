#!/usr/bin/env python3
"""Exercise the canonical SQLite storage statements without a runtime dependency."""
from pathlib import Path
import sqlite3
import tempfile
import unittest

SQL = Path(__file__).resolve().parents[2] / "crates/server/sql"


def statement(name):
    return (SQL / name).read_text()


def connect(path):
    db = sqlite3.connect(path)
    db.row_factory = sqlite3.Row
    db.execute("PRAGMA foreign_keys = ON")
    return db


def initialize(db):
    db.executescript("BEGIN IMMEDIATE;\n" + statement("schema-v1.sql") + "\nCOMMIT;")


def event(request_id, **overrides):
    return {
        "source": "backup-service",
        "target": "ring",
        "request_id": request_id,
        "correlation": "backup",
        "kind": "progress",
        "progress": 25,
        "priority": 0,
        "expires_at": None,
        "accepted_at": 10,
        **overrides,
    }


def accept(db, update):
    row = db.execute(statement("accept-event.sql"), update).fetchone()
    return row["revision"] if row is not None else None


def active(db, target="ring", now=10):
    return {
        (row["source"], row["correlation"]): (row["kind"], row["progress"], row["revision"])
        for row in db.execute(statement("active-snapshot.sql"), {"target": target, "now": now, "limit": 1025})
    }


class StorageContract(unittest.TestCase):
    def test_retry_conflict_and_revision_survive_restart(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "events.sqlite"
            db = connect(path)
            try:
                initialize(db)
                self.assertEqual(db.execute("PRAGMA user_version").fetchone()[0], 1)
                self.assertEqual(db.execute("PRAGMA application_id").fetchone()[0], 0x4E4C4954)
                with db:
                    first = accept(db, event("one"))
                    self.assertEqual(first, 1)
                db.close()
                db = connect(path)
                self.assertIsNone(accept(db, event("one", accepted_at=20)))
                self.assertEqual(db.execute(statement("find-request.sql"), event("one")).fetchone()[0], first)
                with self.assertRaises(sqlite3.IntegrityError):
                    accept(db, event("one", progress=50))
                self.assertEqual(active(db), {("backup-service", "backup"): ("progress", 25, first)})
                self.assertEqual(accept(db, event("two", progress=50)), first + 1)
                self.assertEqual(db.execute("SELECT count(*) FROM event_updates").fetchone()[0], 2)
            finally:
                db.close()

    def test_lifecycle_expiry_isolation_and_rollback(self):
        db = connect(":memory:")
        try:
            initialize(db)
            with db:
                accept(db, event("old"))
                latest = accept(db, event("latest", progress=75, expires_at=30))
                alert = accept(db, event("alert", source="monitor", correlation="disk",
                                         kind="alert", progress=None, priority=10, expires_at=20))
                # Request IDs are scoped to source and target, not globally.
                other = accept(db, event("latest", target="strip"))
            self.assertEqual(active(db, now=19), {
                ("backup-service", "backup"): ("progress", 75, latest),
                ("monitor", "disk"): ("alert", None, alert),
            })
            self.assertEqual(active(db, now=20), {
                ("backup-service", "backup"): ("progress", 75, latest),
            })
            self.assertEqual(active(db, now=30), {})
            self.assertEqual(active(db, "strip"), {
                ("backup-service", "backup"): ("progress", 25, other),
            })
            with db:
                for kind in ("complete", "recover", "acknowledge"):
                    accept(db, event(f"start-{kind}"))
                    terminal = event(f"end-{kind}", kind=kind, progress=None, priority=None)
                    revision = accept(db, terminal)
                    self.assertNotIn(("backup-service", "backup"), active(db))
                    self.assertEqual(db.execute(statement("find-request.sql"), terminal).fetchone()[0], revision)
                    # Retrying an earlier accepted progress cannot revive a cleared state.
                    self.assertIsNone(accept(db, event(f"start-{kind}")))
                    self.assertNotIn(("backup-service", "backup"), active(db))
            with self.assertRaises(sqlite3.IntegrityError):
                with db:
                    accept(db, event("rolled-back"))
                    accept(db, event("invalid", progress=101))
            self.assertIsNone(db.execute(statement("find-request.sql"), event("rolled-back")).fetchone())
            self.assertNotIn(("backup-service", "backup"), active(db))
            self.assertEqual(db.execute("PRAGMA foreign_key_check").fetchall(), [])
        finally:
            db.close()


if __name__ == "__main__":
    unittest.main(verbosity=2)
