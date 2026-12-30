# Backend lifecycle acceptance

This experimental feature does not start, terminate, install or restart
OpenRGB. Default configuration remains unmanaged. Lifecycle coordination is
separate from rendering, and future backends need not support process control.

## Prerequisites and ownership

- Linux AMD64, Linux kernel 5.3+ with pidfd syscalls permitted, mounted procfs,
  permission to read the OpenRGB executable and file descriptors and signal it.
- A dedicated, externally started OpenRGB executable named `openrgb`, with
  one exact IPv4 loopback SDK listener (normally `127.0.0.1:6742`). A wildcard
  bind, inaccessible/ambiguous identity or unsupported process state is rejected.
- Configure Direct mode and the reference zone before testing.
- Do not run external SDK clients, rescan, hotplug, re-exec, restart or use
  alternate/unmanaged configurations during a managed session. The Linux
  advisory lock coordinates only participating notify-light processes.
  TCP activity is checked before suspension, but cannot exclude a client
  racing the final check or other non-SDK work inside OpenRGB.
- Process identity is checked via the listener inode, owning executable and
  pinned proc directory. Signals use a pidfd, never a recycled numeric PID.
  No elevated privileges are requested automatically. Status is a snapshot,
  not confirmation of SDK handshake or physical LED output.

## Test sequence

1. Save a copy of the working configuration. Use the same configuration for
   every managed command. Add the lifecycle table to the backend in use:

   ```toml
   [backends.openrgb.lifecycle]
   management = "external"
   idle_policy = "retain"
   ```

   Validate, inspect and discover:

   ```sh
   nlight config validate
   nlight backend list
   nlight backend status openrgb
   nlight backend status openrgb --json
   nlight devices
   ```

2. In a separate terminal, monitor the actual Linux state:

   ```sh
   watch -n 1 'ps -C openrgb -o pid,ppid,stat,%cpu,rss,etime,args'
   ```

3. Explicit suspend twice, inspect, and resume twice:

   ```sh
   nlight backend suspend openrgb
   nlight backend status openrgb
   nlight devices
   nlight doctor --hardware
   nlight backend resume openrgb
   nlight backend status openrgb
   nlight devices
   ```

   The PID should stay the same and state should transition T to runnable.
   Read-only discovery while suspended should fail promptly without waking
   OpenRGB; backend status should report suspension without SDK traffic.
   Manual suspend/resume is idempotent. If the process is absent or identity
   cannot be verified, no signal should be sent.

4. Change `idle_policy` to `"suspend"`. Validate again, then let a managed
   write resume the process and suspend after closing its SDK session:

   ```sh
   nlight preview --idle --apply
   nlight backend status openrgb
   nlight preview --progress 50 --apply
   nlight backend status openrgb
   nlight benchmark --frames 240 --fps 20
   nlight backend status openrgb
   ```

   One-shot previews retain the requested frame. Benchmark and tester restore
   the configured idle frame; Ctrl+C should restore idle and suspend when
   restoration and session closure succeed. In another terminal, attempt
   suspend and another benchmark during the first benchmark: both should
   reject the occupied process lock. Status should report the busy lock.
   TCP connections must drain before suspension; failure leaves OpenRGB
   running and returns an error. A frame submission is not an optical
   acknowledgement.

5. Compare PowerTOP package idle residency with OpenRGB running, suspended
   and terminated under similar workloads. Use 60–120 second windows; stop
   high-frequency process monitoring for the power comparison. Record same-PID
   transitions, visual output, submission rates and residency separately from
   wall-power measurements.

## Recovery

If SDK communication or idle restoration fails, the process is left running
for inspection. A hard kill releases the kernel lock but cannot run cleanup;
a process or LEDs may remain in the last state. Check backend status, resume
explicitly if suspended, rediscover, restore idle, then suspend explicitly if
desired. If identity changed, investigate and start/resume the intended
OpenRGB server using its original management method. Never signal an assumed
PID. Before removing the config, rolling back the executable or shutting down
the host, resume any suspended OpenRGB process while the lifecycle config is
still present. Disable management by removing the lifecycle table. Legacy
binaries do not understand the new fields.

No background polling, persistent daemon, service activation or extra CI jobs
are introduced. Formal regression tests remain in v0.3. Physical LED and power
measurements require the actual hardware.
