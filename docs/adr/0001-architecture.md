# ADR 0001: Event-driven architecture

Accepted direction: Rust central server and agent, minimal embedded web frontend, SQLite, native event API and Gotify compatibility. Separate event/preset/layout/backend abstractions; local rendering avoids transmitting every frame. No mandatory external broker or database. Trade-off: two components and lifecycle coordination; implement the local prototype first.
