# Foreground server runtime

During v0.2 development, the server runs as a separate executable from the
agent so its HTTP and SQLite dependencies stay outside the agent build.
Axum handles HTTP routing with Tokio’s single-thread runtime and Unix
signal handling. CI verifies the executable on Linux.
For a no-Cargo server preview on a Docker host, see
[server container preview](server-container.md).
Include the root and server crate third-party notices, including
`crates/server/HTTP_THIRD_PARTY_LICENSES.txt`, when packaging the server.

On a development machine with the pinned Rust toolchain, create a private
temporary directory and a minimal TOML configuration:

```sh
state_dir="$(mktemp -d)"
printf 'listen = "127.0.0.1:8080"\ndatabase = "%s/events.sqlite"\n' \
  "$state_dir" > "$state_dir/server.toml"
cargo run --locked -p notify-light-server -- --config "$state_dir/server.toml"
```

In another terminal:

```sh
curl --fail --silent --show-error http://127.0.0.1:8080/healthz
```

Expect HTTP 200 and `{"status":"ok"}` once the server has successfully
opened and initialized the database. This endpoint reports process health
after startup. It does not run a database query per request or check any
agents or hardware. See [native event ingress](server-events.md) for
authenticated local event submission.

Use an explicit loopback IP and port. Port 0 requests a free port and the
assigned address is printed on startup. The database path must be absolute,
inside an existing directory owned by the operator with mode 0700.
If the port is occupied, choose another port. For a database identity or
version error, check the path and select a compatible database or a new
file in the private directory. Keep the original file for recovery.

Ctrl+C or SIGTERM stops the listener and allows up to five seconds for
connections to finish. Restart with the same configuration to reopen the
database. The CI smoke check uses temporary data and exercises both signals.
