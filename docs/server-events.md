# Native event ingress

`POST /v1/events` accepts authenticated JSON on the [loopback server](server-runtime.md).
Configure one entry for each producer. The server assigns the source, logical
target and priority. It rejects direct overrides of those fields in the request
body.

```toml
[[producers]]
source = "backup"
target = "ring"
priority = 10
token_file = "/absolute/private/path/backup.token"

[producers.routes.secondary]
target = "shelf"
priority = 8
```

Create the token file in a private directory with a fresh 32-byte random token
encoded as 64 lowercase hexadecimal characters. Use mode 0600 or 0400.
For example, run `(umask 077; openssl rand -hex 32 > "$state_dir/backup.token")`
with the new temporary state directory from the server runtime guide. Give each
producer its own token, sent in the `Authorization: Bearer …` header. To rotate
or revoke a token, update its file or remove the producer entry and restart
the server. Existing configurations without producers continue to serve health.

For a local check on the server host after adding the producer configuration
and restarting:

```sh
printf 'Authorization: Bearer %s\n' "$(cat "$state_dir/backup.token")" |
  curl --fail-with-body -sS http://127.0.0.1:8080/v1/events \
    -H @- -H 'Content-Type: application/json' \
    --data '{"request_id":"backup-1-update-1","correlation":"backup-1","kind":"progress","progress":60}'
```

Every update needs a request ID and correlation ID. Use a new request ID for
each change and the same correlation ID for updates to the same activity.
Omit `route` to use the producer's default target and priority. For a named
route, add `"route":"secondary"` to the JSON. The producer can only select
names defined in its own `routes` table. An unknown name returns HTTP 403.
One event goes to one destination. Keep the destination and its priority stable
for retries, and send progress and terminal updates for an activity to the
same destination. Retry deduplication is scoped to the resolved target, so a
configuration change that remaps a route to another target starts a new scope.

Use `kind` of `progress` (requires a number from 0 through 100),
`indeterminate`, `alert`, `complete`, `recover`, or `acknowledge`.
The three active kinds accept optional `expires_at` as an absolute Unix
timestamp in seconds. Terminal kinds clear that producer's matching active
record and take neither progress nor expiry. An expired update is ineligible
for selection.

A committed update returns HTTP 201 with a JSON receipt, for example
`{"revision":1,"duplicate":false}`. A retry with the same request ID and
payload returns HTTP 200 with the original revision and `duplicate:true`,
including after restart. Conflicting reuse returns HTTP 409. Missing or
incorrect credentials return HTTP 401. The endpoint bounds JSON bodies to
4 KiB. If the writer is busy, retry HTTP 503 with backoff and the same
request ID and payload.

The development listener uses HTTP on loopback. HTTPS for remote producers and
agent enrollment and delivery are later steps. See
[Gotify-compatible submission](server-gotify.md) for one-shot messages.
