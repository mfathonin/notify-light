# ADR 0001: Event-driven architecture

Use a Rust central server and agent, a minimal embedded web frontend, SQLite, a native event API and Gotify compatibility. Separate event/preset/layout/backend abstractions; local rendering avoids transmitting every frame. No mandatory external broker or database. Trade-off: two components and lifecycle coordination; implement the local prototype first.
