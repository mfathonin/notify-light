# Agent enrollment and state delivery

The foreground agent can follow the server over a loopback connection. The
server binds a device credential to a configured logical target. Event
producers retain their own credentials and the two roles cannot share a token.
The server returns the effective desired state. The agent renders it locally.

## Enroll one device

On the server host, start from the [server configuration](server-runtime.md)
with an [event producer](server-events.md) targeting the ring. Create a fresh
device token in an operator-owned private directory using
`(umask 077; openssl rand -hex 32 > "$state_dir/ring.token")`. Append this to
the server configuration, replacing the example path:

```toml
[[devices]]
target = "ring"
token_file = "/absolute/private/path/ring.token"
```

Restart the server. Transfer only the device token to a private file in an
operator-owned directory on the LED host through an authenticated channel.
Keep mode 0600 or 0400. Rotating or removing a device requires a server
restart and, for rotation, replacing the private file and restarting the
agent.

## Run and verify

On the same machine, first run the agent without hardware writes. Replace
`/absolute/private/path/ring.token` with the file prepared above.

```sh
notify-light agent --server 127.0.0.1:8080 --token-file /absolute/private/path/ring.token
```

For a two-host development check, keep the server listening on its loopback
address and start an SSH forward from the LED host, with an already trusted
server host key:

```sh
ssh -N -o ExitOnForwardFailure=yes -L 127.0.0.1:18080:127.0.0.1:8080 user@server-host
```

Use `--server 127.0.0.1:18080` in a second terminal. The agent and server use
HTTP on their loopback interfaces. SSH encrypts the cross-host portion of
this development setup. Direct HTTPS and Docker deployment are separate
release work.

1. Confirm the agent prints `Agent · idle` when there are no active events.
   Use the native event example to send progress for its target. Expect
   `Agent · progress 60.00%`. Retry the same event and check that the agent
   remains quiet.
2. Restart the server, leave the agent running, and send fresh progress.
   The agent reconnects and receives the latest desired state. An unchanged
   snapshot does not replay a frame. Temporary disconnects retain the last
   displayed frame. The agent backs off from 1 to 30 seconds.
3. Once the dry run passes, repeat with `--apply` and the LED host's
   configured OpenRGB device. With the existing `idle_policy = "suspend"`,
   verify the progress frame is visible, OpenRGB suspends between state
   changes, and an unchanged idle wait leaves OpenRGB suspended. Send a
   `complete` event to clear that active update and confirm the next
   eligible state, or idle, appears. Keep the selected LED target dedicated
   to the agent during this check.

In this first renderer, alerts are static amber scaled by the configured
base brightness. Indeterminate progress uses static alternating colors.
A terminal update can restore another active state or idle. Completion
animations remain part of local agent mode, where there is a discrete
completion event.

Ctrl+C or SIGTERM restores the idle frame after an orderly stop when a
different frame was previously applied. A request in flight may take up
to 30 seconds to finish. If an explicit hardware write fails, stop and
inspect the device and backend before restarting. The established agent
configuration and `install.sh` remain in use.

## Protocol

Send `GET /v1/state` with `Authorization: Bearer <device-token>`. The target is
derived from enrollment. HTTP 200 returns a JSON object with `kind` of
`idle`, `progress`, `indeterminate`, or `alert`. Only `progress` includes
`percent` (0 through 100). Send the ETag from a successful response as
`If-None-Match` to wait for a change for up to 25 seconds. HTTP 304 indicates
unchanged state. Only one request per device can wait at a time. A commit
or expiry can finish the request early if it changes the effective state.
The agent reuses its HTTP connection when available and opens the backend
only when it needs to submit a different frame.

Developers can exercise both executables without LED hardware by running
`python3 .github/scripts/state-delivery-smoke.py <server-bin> <agent-bin>`.
The smoke check starts temporary loopback services and uses a temporary database.
