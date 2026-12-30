# OpenRGB hardware acceptance

This is an experimental v0.1 reference-ring backend, not a general hardware
compatibility guarantee. Only explicitly selected zones are written.

## Prerequisites

- Linux AMD64 preview or release containing SDK commands. Interactive testing
  requires a terminal and mounted procfs (to open independent nonblocking stdin).
- A manually started OpenRGB SDK server bound to loopback, already configured
  with a linear 15-LED zone in Direct mode. SDK v3–5 compatibility is required.
- No other RGB writer, hardware rescan or hotplug during the session.
- Record the original color and mode before testing. The tester and benchmark
  restore the prototype idle color, not the previously configured profile.

Notify-light never starts OpenRGB, resizes zones or changes device mode.
Process suspend/resume is opt-in; leave lifecycle unmanaged for this baseline
check or follow [backend lifecycle acceptance](backend-lifecycle.md). Do not
expose the SDK port to the network.

## Verification

1. Without the SDK server running, run `nlight preview --progress 50 --json`.
   It should render locally; `nlight devices` should fail with an SDK error.
2. Start or resume the existing SDK server, then run `nlight devices`.
   Confirm the intended controller, active Direct mode and zone LED count.
   Invalid device or zone indices must fail without writing a frame.
3. Substitute the observed indices below (examples use 0 and 1).
   Confirm normal color, direction, boundary blends and dimmed base:
   ```sh
   nlight preview --idle --apply --device 0 --zone 1
   nlight preview --progress 5 --apply --device 0 --zone 1
   nlight preview --progress 50 --apply --device 0 --zone 1
   nlight preview --progress 75 --apply --device 0 --zone 1
   nlight preview --progress 100 --apply --device 0 --zone 1
   nlight preview --progress 50 --direction reverse --apply --device 0 --zone 1
   nlight test --device 0 --zone 1
   ```
   The forward and reverse 50% frames should be mirrored around LED 0:
   forward begins at LED 1 and reverse at LED 14, with equal edge blending.
   In the tester, try each index 0–14, brightness 10% and 25%, and q.
   Also type a partial command, press Ctrl+D without Enter, then Ctrl+C.
   The tester must exit and attempt to restore the idle frame without requiring
   another keystroke.
4. Compare the physical 0–100% sweep at requested rates 5, 15 and 30 FPS:
   ```sh
   nlight benchmark --device 0 --zone 1 --frames 40 --fps 5
   nlight benchmark --device 0 --zone 1 --frames 120 --fps 15
   nlight benchmark --device 0 --zone 1 --frames 240 --fps 30
   ```
   Each nominal sweep lasts eight seconds. The report measures SDK frame
   submission, not actual LED refresh rate. Observe skips, stutter and lag.
   Interrupt a run with Ctrl+C and verify the reference idle color returns.
5. Explicitly restore idle if needed:
   ```sh
   nlight preview --idle --apply --device 0 --zone 1
   ```
   On connection loss, rediscover first; the last frame may remain visible.
   The SDK has no physical acknowledgement in this protocol subset.
6. Check that notify-light has exited and compare host idle residency with
   OpenRGB running versus manually stopped/suspended under the same workload.
   Record wall-power measurements separately if available. Mock or CI evidence
   cannot establish physical refresh, RGB calibration or power savings.

When possible, record CLI version, SDK protocol, controller/zone indices, LED
count, benchmark output, observed animation and idle residency. Redact serial
numbers, private hostnames and addresses before posting public results.



## Completion acceptance

With a configured 15-LED target in Direct mode and the dedicated loopback SDK:

```sh
nlight preview --complete
nlight preview --complete --json
nlight preview --progress 100 --apply
time nlight preview --complete --apply
nlight backend status
```

Confirm three smooth crossfades from dimmed idle amber to green and back,
no abrupt blackout with default colors, and the final fade to full-brightness
reference idle after about 4.5 seconds of animation (command wall
time additionally includes connection and cleanup). Repeat and interrupt
with Ctrl+C; idle should be restored when the session remains valid. Under
external/suspend policy, verify the same backend PID resumes and suspends;
a concurrent writer must be rejected. Compare with retain if appropriate.
On an alternate configuration, validate customization and confirm that
duration_ms = 7001 or insufficient duration for the repetitions is rejected
offline before any SDK access. On a host without OpenRGB, the simulation and
config validation should work without contacting hardware.
