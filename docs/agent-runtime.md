# Local agent runtime

PR #15 adds a deliberately small foreground runtime for local event playback.
It is not a daemon, service, network listener or persistent queue. The process
reads one event per line from standard input and exits at EOF or `quit`.

```sh
printf '%s\n' \
  'progress 25' \
  'progress 75' \
  'complete' \
  'idle' \
  'quit' | nlight agent
```

The accepted development event protocol is:

| Line | Effect |
|---|---|
| `progress PERCENT` | Render determinate progress from 0 to 100. |
| `complete` | Run the configured completion transition. |
| `idle` | Render the configured idle frame. |
| `quit` | End the foreground runtime. |

Malformed events are reported to stderr and do not terminate the runtime.
Hardware writes remain opt-in:

```sh
printf '%s\n' 'progress 50' 'complete' 'quit' \
  | nlight agent --apply --device 0 --zone 1
```

Without `--apply`, the runtime is hardware-free and prints the accepted event
transitions. With `--apply`, it acquires one SDK session for the whole run,
serializes writes through the existing lifecycle lease, and restores idle on
normal EOF, `quit`, interruption or a valid session cleanup path. An SDK error
stops further writes and leaves the backend available for explicit recovery.

The runtime intentionally has no network ingress yet. PR #16 will keep the
local runtime and distribution separate; server ingress and event routing are
planned for v0.2.
