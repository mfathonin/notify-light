# Notify-light design system

This document guides the embedded frontend, terminal interfaces, and physical notification layer. Examples describe intended behavior rather than implemented screens or commands. Architecture and release scope are specified separately.

## Product principles

- Glanceable: users should distinguish idle, active, warning, failure and completion without reading a dashboard.
- Quiet by default: no unnecessary motion, decoration, polling, or continuous hardware animation updates.
- Predictable: explicit state, reversible changes, real progress only, stable commands and output.
- Hardware-independent: visual semantics are separate from layout, color, LED count and transport.
- Accessible: never depend on color alone in web or terminal outputs; support reduced-motion settings and low-brightness presets.

## Visual direction: Quiet Infrastructure

Use [Umami](https://umami.is/) as the primary aesthetic reference: restrained typography, generous but purposeful whitespace, monochromatic surfaces, and accessible navigation. Use [Dockhand](https://dockhand.pro/) as a dashboard interaction reference for resizable device cards. Use Uptime Kuma for operational status patterns and WLED for layout/effect configuration ideas. References are inspiration, not templates to reproduce. Detailed component design, layout breakpoints, icons and animation timing remain open for the web development phase.

## Web interface

A minimal responsive embedded HTML/CSS/JavaScript interface served by the Rust server. No mandatory frontend runtime service, external CDN, font downloads or third-party analytics. Use semantic HTML, native controls where practical, and progressive enhancement.

### Layout and hierarchy

- Dashboard: device-centric, with one adaptable card per enrolled device. Surface active events, effective state, connectivity, LED preview and pending alerts directly on affected cards. Global event summaries are optional widgets, not the primary layout.
- Devices: meaningful name, backend, capabilities, connection, power mode and last successful update. Clearly distinguish desired state from confirmed hardware state.
- Layout editor: ring, linear, perimeter and single-color layouts; count, start position, direction, zone assignment, test individual LEDs, preview, save and cancel. Offer import/export of declarative configuration. Include a separate per-device color calibration workflow.
- Presets: color, brightness, direction, timing, boundary blending, repetitions, fade and fallback. Preview is simulation unless explicitly applied to hardware.
- Rules: source, condition, target, priority, duration, recovery/expiration. Show precedence and what happens when multiple notifications overlap.
- Events: filterable timeline with event ID, source, status, progress (if known), timestamps, acknowledgment and delivery state.
- Settings: enrollment, tokens, integrations, defaults and diagnostics; secrets masked and never shown in logs.

Use consistent navigation, compact cards and accessible tables. Prefer actionable headings and labels to decorative counters. Use an 8px rhythm with 4px intermediate spacing, restrained 6–8px radii and native system fonts. Body text approximately 14–16px; support browser zoom and mobile layouts. Keyboard focus must be visible; do not trap users in dialogs.

### Device cards

Support rearranging and resizing cards in both dimensions in an explicit layout-edit mode; persist layouts, provide keyboard-accessible controls, reset to defaults, and adapt to mobile widths. Keep status, name, LED preview and active operation visible at all sizes. Medium cards can reveal layout, backend, controller power mode and queued notifications. Large cards can reveal recent activity, quick effect controls and diagnostics where available. Do not invent metrics or show unsupported capabilities. Additional information should adapt to the available space rather than be a scaled copy of a fixed card. The exact grid, sizes and persistence model are deferred to frontend implementation.

### Brand and neutral palette

Cornflower Blue (`#5282D9`) is the brand color. Stone is the neutral palette, providing warm, restrained greys that contrast with the blue accent. Dark is the default on first use. Offer three persisted appearance preferences: Dark, Light and Auto (follows OS/browser preference). Auto responds to system theme changes. Brand, semantic status colors and physical LED colors are separate tokens; changing the theme never changes hardware output.

Theme tokens:

| Token | Dark (default) | Light |
|---|---|---|
| Brand | #5282D9 | #5282D9 |
| Interactive accent | #91B4F5 | #3B66B6 |
| Canvas | #0C0A09 | #FAFAF9 |
| Surface | #1C1917 | #FFFFFF |
| Elevated surface | #292524 | #F5F5F4 |
| Subtle border | #292524 | #E7E5E4 |
| Primary text | #F5F5F4 | #1C1917 |
| Secondary text | #A8A29E | #57534E |

The brand swatch is not a universal foreground/background pair; use accessible accent variants for controls and stronger borders/focus indicators where required. The CLI may use brand accents sparingly when supported, while remaining fully usable without color.

### Semantic visual palette

| State | Accent | Label / behavior |
|---|---|---|
| Idle | #64748B | Normal / static default |
| Active | #2563EB | Running / progress when known |
| Success | #22C55E | Completed / check icon |
| Warning | #F59E0B | Degraded / warning icon |
| Critical | #EF4444 | Failure / error icon |
| Unknown | #94A3B8 | Unknown or offline / explicit label |

Dark, Light and Auto themes, with WCAG AA contrast as a design target; validate contrast for rendered combinations. Status accent swatches are not necessarily suitable text colors; derive accessible foreground colors. Physical LED colors are user-configurable and must not alter web status semantics. Avoid raw color-only status badges. Honor prefers-reduced-motion; animations are optional and previews can be paused.

### Interaction behavior

Show loading, empty, stale, offline, error and success states explicitly. Long operations show actual progress or an indeterminate indicator, never a fabricated percent. Preserve unsaved calibration choices; distinguish preview, apply and save. Confirm destructive actions, provide clear recovery, and avoid optimistic claims of hardware delivery. Stream or coalesce updates when necessary rather than frequent polling.

## CLI experience

Design command grammar before implementation; use a single executable with discoverable subcommands. Command interface examples: `notify-light --version`, `notify-light --help`, `notify-light doctor`, `notify-light status`, `notify-light setup`, `notify-light up`, `notify-light test`, `notify-light reset`, `notify-light agent`, `notify-light server`. Only expose working commands in a release; document unsupported operations.

The canonical binary is `notify-light`; `nlight` is an optional installer-managed symlink to the same executable. Use `-v` / `--version`, `-h` / `--help`, and `-c` / `--config`. Provide `--json` and `--no-color` for inspection commands. Reserve `-q` / `--quiet` and `-V` / `--verbose` until they have implemented behavior. Subcommands expose their own help. Automation should use the canonical executable. Never overwrite unrelated commands when installing the shorthand.

- Human output: concise summary first; key-value lines or aligned tables; meaningful status text with optional color and symbols. Use labels such as OK, WARN, ERROR and UNKNOWN in plain text.
- Machine output: stable opt-in `--json` with documented schema and versioning; no decorative text or progress spinners on stdout in this mode. Diagnostics and errors go to stderr. Respect non-TTY mode and NO_COLOR; support explicit color controls. Do not require Unicode or color to understand results.
- Help: grouped subcommands, short descriptions, examples, defaults and configuration paths. Error messages identify cause, affected device and suggested next action; secret values redacted.
- Exit status: 0 success, nonzero failure; define stable distinct codes for usage, configuration, unavailable service and failed operation before v1.0. Do not return success for unconfirmed hardware delivery.
- Interactivity: setup wizard is optional, with equivalent noninteractive flags/configuration for IaC. Never prompt in noninteractive mode; fail with clear guidance. Support Ctrl+C cancellation and cleanup; no spinners for quiet mode. Use actual progress where known.
- Installer: state scope, platform, selected version, verification, destination and completion; root defaults to system scope, while a non-root caller without an explicit scope chooses system, user or cancel on the controlling terminal. Never silently fall back or invoke sudo. Require an explicit scope in unattended non-root sessions; explicit scope flags do not prompt. Keep plain text readable and report PATH guidance without editing shell startup files; do not silently install or start OpenRGB or alter existing hardware configuration. Run an operation-aware preflight before downloading or changing managed paths; report all missing or incompatible requirements with their purpose and distribution-specific package guidance. Offer a local read-only check action, distinguish host readiness from release availability, and never automatically install dependencies. Separate install, setup, enrollment and operation.

Example status output:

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

Use a semantic event → preset → layout → frame → device color calibration → backend pipeline. Each backend declares capabilities; spatial progress falls back to a suitable static/breathing or indeterminate effect when unavailable. Use native hardware effects where supported and reliable. Cap brightness and frame rate per device, deduplicate identical frames and allow quiet hours and disabling animations.

The initial reference preset is a 15-LED ring: raw hardware idle command #B7972D, chosen for a visually neutral white output on the reference device (not a gold brand color); blue #2563EB progress over that dimmed base (43% default); offset 1; leading-edge opacity capped at 60% until the final LED fills (then interpolated to 100%), and trailing-edge opacity 60% at half coverage, interpolated continuously between the dimmed base and full progress color; completion green #22C55E, three to five slow breathing cycles then fade back to the previous effective state. These are prototype settings, not mandatory system-wide colors or measured colorimetric values. The prototype uses the manually chosen raw color without applying a second correction. Direction remains configurable and is subject to hardware calibration. Render zero and full progress correctly; avoid visible discontinuities and validate actual physical positioning. Never treat submission latency as measured optical latency.

Priorities must preempt low-priority displays and restore the latest still-active state when resolved. Unknown progress uses an indeterminate effect; completion is driven by an actual completion event. Persistent alerts require recovery, acknowledgment or expiry. Use conservative motion; provide static alternatives for photosensitive users and avoid rapid flashing by default.

### Per-device LED color calibration

Allow users to request logical colors, including neutral white, while each device maps them to its own hardware output. Store calibration independently of presets, theme, LED layout and notification rules. Begin with an identity/default profile and optional per-channel gain or white balance, gamma and maximum brightness; exact controls and math will be validated during hardware implementation. Apply correction locally just before backend output, with bounded values and no double application. Hardware-native effects must be calibrated where supported, or clearly state limitations and use an appropriate fallback. Geometry (count, offset, direction) remains separate from color calibration.

The calibration wizard should offer test colors, a reversible preview, reset, save/cancel and import/export. Make explicit that preview is approximate, and that visual matching is user-verified rather than a measured guarantee. Different devices can have different calibration profiles even when sharing a preset. Calibration must not require continuous updates at idle. The v0.1 prototype retains manual raw RGB values; the generalized calibration model and wizard are scheduled later.

A PR preview executable embeds its preview identity in the version string and displays a concise development-build warning on stderr for human-readable CLI commands. Keep version output single-line and JSON free of decorative banners. Signed releases never show a preview warning.

## Design acceptance checklist

- [ ] Works with keyboard, screen reader labels, zoom and reduced motion.
- [ ] Understandable without color; readable Dark, Light and Auto themes.
- [ ] Device cards expose more detail with size, are accessible to rearrange/resize and retain layout preferences.
- [ ] Preview and actual hardware state clearly distinguished.
- [ ] CLI works in interactive, automation, no-color and non-TTY contexts.
- [ ] No credentials in command output, errors, or screenshots.
- [ ] Device layout, color calibration and appearance editable independently without changing notification rules or other devices.
- [ ] Native effects preferred where reliable; no unnecessary idle wakeups.
- [ ] Documents limitations and reports hardware confirmation honestly.

Formal automated tests arrive in v0.3; earlier design changes receive manual review and hardware validation where applicable.
