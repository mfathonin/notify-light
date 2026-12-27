# Notify-light design system

Status: initial design contract; examples are intended behavior, not implemented screens or commands. This document guides the embedded frontend, terminal interfaces, and physical notification layer. Architecture and release scope are specified separately.

## Product principles

- Glanceable: users should distinguish idle, active, warning, failure and completion without reading a dashboard.
- Quiet by default: no unnecessary motion, decoration, polling, or continuous hardware animation updates.
- Predictable: explicit state, reversible changes, real progress only, stable commands and output.
- Hardware-independent: visual semantics are separate from layout, color, LED count and transport.
- Accessible: never depend on color alone in web or terminal outputs; support reduced-motion settings and low-brightness presets.

## Web interface

A minimal responsive embedded HTML/CSS/JavaScript interface served by the Rust server. No mandatory frontend runtime service, external CDN, font downloads or third-party analytics. Use semantic HTML, native controls where practical, and progressive enhancement.

### Layout and hierarchy

- Dashboard: active events, affected devices, current effective state, connectivity and pending alerts.
- Devices: meaningful name, backend, capabilities, connection, power mode and last successful update. Clearly distinguish desired state from confirmed hardware state.
- Layout editor: ring, linear, perimeter and single-color layouts; count, start position, direction, zone assignment, test individual LEDs, preview, save and cancel. Offer import/export of declarative configuration.
- Presets: color, brightness, direction, timing, boundary blending, repetitions, fade and fallback. Preview is simulation unless explicitly applied to hardware.
- Rules: source, condition, target, priority, duration, recovery/expiration. Show precedence and what happens when multiple notifications overlap.
- Events: filterable timeline with event ID, source, status, progress (if known), timestamps, acknowledgment and delivery state.
- Settings: enrollment, tokens, integrations, defaults and diagnostics; secrets masked and never shown in logs.

Use consistent navigation, compact cards and accessible tables. Prefer actionable headings and labels to decorative counters. Use an 8px rhythm with 4px intermediate spacing, restrained 6–8px radii and native system fonts. Body text approximately 14–16px; support browser zoom and mobile layouts. Keyboard focus must be visible; do not trap users in dialogs.

### Semantic visual palette (proposed)

| State | Accent | Label / behavior |
|---|---|---|
| Idle | #64748B | Normal / static default |
| Active | #2563EB | Running / progress when known |
| Success | #22C55E | Completed / check icon |
| Warning | #F59E0B | Degraded / warning icon |
| Critical | #EF4444 | Failure / error icon |
| Unknown | #94A3B8 | Unknown or offline / explicit label |

Neutral light/dark themes, with WCAG AA contrast as a design target; validate contrast for rendered combinations. Status accent swatches are not necessarily suitable text colors; derive accessible foreground colors. Physical LED colors are user-configurable and must not alter web status semantics. Avoid raw color-only status badges. Honor prefers-reduced-motion; animations are optional and previews can be paused.

### Interaction behavior

Show loading, empty, stale, offline, error and success states explicitly. Long operations show actual progress or an indeterminate indicator, never a fabricated percent. Preserve unsaved calibration choices; distinguish preview, apply and save. Confirm destructive actions, provide clear recovery, and avoid optimistic claims of hardware delivery. Stream or coalesce updates when necessary rather than frequent polling.

## CLI experience

Design command grammar before implementation; use a single executable with discoverable subcommands. Proposed commands: `notify-light --version`, `notify-light --help`, `notify-light doctor`, `notify-light status`, `notify-light setup`, `notify-light up`, `notify-light test`, `notify-light reset`, `notify-light agent`, `notify-light server`. Only expose working commands in a release; document unsupported operations.

- Human output: concise summary first; key-value lines or aligned tables; meaningful status text with optional color and symbols. Use labels such as OK, WARN, ERROR and UNKNOWN in plain text.
- Machine output: stable opt-in `--json` with documented schema and versioning; no decorative text or progress spinners on stdout in this mode. Diagnostics and errors go to stderr. Respect non-TTY mode and NO_COLOR; support explicit color controls. Do not require Unicode or color to understand results.
- Help: grouped subcommands, short descriptions, examples, defaults and configuration paths. Error messages identify cause, affected device and suggested next action; secret values redacted.
- Exit status: 0 success, nonzero failure; define stable distinct codes for usage, configuration, unavailable service and failed operation before v1.0. Do not return success for unconfirmed hardware delivery.
- Interactivity: setup wizard is optional, with equivalent noninteractive flags/configuration for IaC. Never prompt in noninteractive mode; fail with clear guidance. Support Ctrl+C cancellation and cleanup; no spinners for quiet mode. Use actual progress where known.
- Installer: state platform, selected version, verification, destination and completion; do not silently install or start OpenRGB or alter existing hardware configuration. Report prerequisites and provide next steps. Separate install, setup, enrollment and operation.

Proposed status output (illustrative):

~~~text
notify-light status
Agent        connected
Device       exhaust-fan
Backend      OpenRGB
LEDs         15
LED state    normal
Power mode   suspended
Last update  confirmed
~~~

## Physical notification UX

Use a semantic event → preset → layout → frame → backend pipeline. Each backend declares capabilities; spatial progress falls back to a suitable static/breathing or indeterminate effect when unavailable. Use native hardware effects where supported and reliable. Cap brightness and frame rate per device, deduplicate identical frames and allow quiet hours and disabling animations.

The initial reference preset is a 15-LED ring: gold #B7972D idle; blue #2563EB progress over a dimmed gold background (43% default); offset 1; fractional boundary opacity 60%; completion green #22C55E, three to five slow breathing cycles then fade back to the previous effective state. These are prototype defaults, not mandatory system-wide colors. Direction remains configurable and is subject to hardware calibration. Render zero and full progress correctly; avoid visible discontinuities and validate actual physical positioning. Never treat submission latency as measured optical latency.

Priorities must preempt low-priority displays and restore the latest still-active state when resolved. Unknown progress uses an indeterminate effect; completion is driven by an actual completion event. Persistent alerts require recovery, acknowledgment or expiry. Use conservative motion; provide static alternatives for photosensitive users and avoid rapid flashing by default.

## Design acceptance checklist

- [ ] Works with keyboard, screen reader labels, zoom and reduced motion.
- [ ] Understandable without color; readable light and dark themes.
- [ ] Preview and actual hardware state clearly distinguished.
- [ ] CLI works in interactive, automation, no-color and non-TTY contexts.
- [ ] No credentials in command output, errors, or screenshots.
- [ ] Device layout and appearance editable without changing notification rules.
- [ ] Native effects preferred where reliable; no unnecessary idle wakeups.
- [ ] Documents limitations and reports hardware confirmation honestly.

Formal automated tests arrive in v0.3; earlier design changes receive manual review and hardware validation where applicable.
