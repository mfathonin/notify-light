# Gotify-compatible message submission

The foreground server accepts application senders on `POST /message`. Use a
dedicated producer with a private token file, following the
[native server credential setup](server-events.md).

```toml
[[producers]]
source = "backup-notifications"
target = "ring"
priority = 20
token_file = "/absolute/private/path/backup-notifications.token"

[producers.gotify]
app_id = 7
ttl_seconds = 30
```

Give each Gotify producer a unique positive `app_id`. Omit `ttl_seconds` for
30 seconds, or set it to a value from 1 through 3600. A Gotify producer uses
the target and priority in its own configuration. Existing native producer
tokens are scoped to the native endpoint.

With a token at `"$state_dir/backup-notifications.token"`, send a local
development message from the server host:

```sh
printf 'X-Gotify-Key: %s\n' "$(cat "$state_dir/backup-notifications.token")" |
  curl --fail-with-body -sS http://127.0.0.1:8080/message \
    -H @- -F 'title=Backup' -F 'message=Backup failed' -F 'priority=5'
```

The endpoint accepts JSON, URL-encoded forms, and multipart text fields.
Send the token in `X-Gotify-Key` or `Authorization: Bearer …`. Query-string
credentials and management, listing, and streaming endpoints are outside this
submission subset. A non-blank `message` is required. The response is HTTP 200
with the assigned revision as `id`, the configured `appid`, the submitted
title and message, the submitted priority (default 0), and an RFC 3339 `date`.

The server records a temporary alert in SQLite. A new message refreshes the
current alert from that producer and target for the configured lifetime.
The operator's configured priority controls the LED. Request `priority`,
`appid`, and `extras` do not decide routing or LED behavior. Message text and
client extras are not stored by the server. Each accepted message gets a new
revision, including if the sender resubmits it. For explicit progress and
idempotent retries, use the native event endpoint.

This supports the documented [Gotify application message submission](https://gotify.net/docs/pushmsg)
patterns that send the key in a header. Use the loopback listener for
development verification.
