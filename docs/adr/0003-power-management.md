# ADR 0003: Power-aware lifecycle

Accepted direction: prefer on-demand commands or hardware-native effects, with optional warm standby via SIGSTOP/SIGCONT after validation. Resume before SDK communication; serialize writes, avoid idle polling, and support safe termination/recovery. C-state snapshots are not watt measurements; document baselines and physical tests. Suspension is a workaround, not an OpenRGB code fix.
