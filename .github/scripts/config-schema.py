#!/usr/bin/env python3
"""Generate self-contained Draft 7 TOML editor schemas; no runtime dependency."""
import argparse
import json
from pathlib import Path
import re

ROOT = Path(__file__).resolve().parents[2]
SCHEMA = (ROOT / "crates/core/src/config/schema.rs").read_text()
RING = (ROOT / "crates/core/src/ring.rs").read_text()
COLOR = (ROOT / "crates/core/src/color.rs").read_text()
LOADER = (ROOT / "crates/core/src/config/load.rs").read_text()
DEST = ROOT / "schemas/v1"


def enum(source, name):
    """Read simple unit enums from our typed Rust configuration."""
    body = re.search(r"pub enum " + name + r"\s*\{([^}]+)\}", source).group(1)
    values = re.findall(r"^\s*([A-Z][a-zA-Z0-9]*),\s*$", body, re.M)
    default = re.search(r"#\[default\]\s*([A-Z][a-zA-Z0-9]*),", body).group(1)
    return {"type": "string", "enum": [v.lower() for v in values], "default": default.lower()}


def integer(source, name):
    return int(re.search(r"pub const " + name + r":\s*\w+\s*=\s*(\d+);", source).group(1))


def ring_rgb(name):
    values = re.search(r"pub const " + name + r": Rgb = Rgb\(([^)]+)\);", RING).group(1)
    return "#" + "".join(f"{int(value.strip(), 0):02X}" for value in values.split(","))


def ring_percent(name):
    return round(float(re.search(r"const " + name + r": f64 = ([0-9.]+);", RING).group(1)) * 100)


def obj(properties, required=()):
    return {"type": "object", "properties": properties, "required": list(required),
            "additionalProperties": False}


def string(description, **extra):
    return {"type": "string", "description": description, **extra}


def number(description, minimum, maximum, default=None):
    result = {"type": "integer", "description": description, "minimum": minimum, "maximum": maximum}
    if default is not None:
        result["default"] = default
    return result


def named(description, item):
    return {"type": "object", "description": description, "additionalProperties": item}


def described(value, description):
    return {**value, "description": description}


def check_fields(name, properties):
    """Fail on added/removed/renamed Rust fields rather than silently omit them."""
    body = re.search(r"pub struct " + name + r"\s*\{([^}]+)\}", SCHEMA).group(1)
    fields = set(re.findall(r"^\s*pub (\w+):", body, re.M))
    if name == "Backend":
        fields.remove("kind")
        fields.add("type")
    if fields != set(properties):
        raise ValueError(f"{name} fields changed: Rust={sorted(fields)}, schema={sorted(properties)}")


def schemas():
    count = integer(RING, "LED_COUNT")
    layout = obj({
        "led_count": number("Reference ring LED count.", count, count, count),
        "start_offset": number("First physical LED index.", 0, count - 1, integer(RING, "START_OFFSET")),
        "direction": described(enum(RING, "Direction"), "Order in which the progress ring fills."),
    }, ("led_count", "start_offset", "direction"))
    color = lambda description, default: string(description, pattern="^#[0-9A-Fa-f]{6}$", default=default)
    completion = obj({
        "color": color("Peak RGB success color, crossfaded with the dimmed idle base.", ring_rgb("COMPLETION")),
        "duration_ms": number("Total completion time including entry and return to idle (milliseconds).", integer(RING, "MIN_COMPLETION_MS"), integer(RING, "MAX_COMPLETION_MS"), integer(RING, "DEFAULT_COMPLETION_MS")),
        "repetitions": number("Number of breathing cycles; each requires at least 750 ms plus 750 ms total for transitions.", 1, integer(RING, "MAX_COMPLETION_REPETITIONS"), integer(RING, "DEFAULT_COMPLETION_REPETITIONS")),
    })
    # Account for omitted fields using the same defaults as Rust.
    transition = integer(RING, "COMPLETION_ENTER_MS") + integer(RING, "COMPLETION_EXIT_MS")
    cycle = integer(RING, "MIN_BREATH_MS")
    default_reps = integer(RING, "DEFAULT_COMPLETION_REPETITIONS")
    default_duration = integer(RING, "DEFAULT_COMPLETION_MS")
    constraints = []
    for reps in range(1, integer(RING, "MAX_COMPLETION_REPETITIONS") + 1):
        minimum = transition + cycle * reps
        condition = {"properties": {"repetitions": {"const": reps}}}
        if reps != default_reps:
            condition["required"] = ["repetitions"]
        consequence = {"properties": {"duration_ms": {"minimum": minimum}}}
        if default_duration < minimum:
            consequence["required"] = ["duration_ms"]
        constraints.append({"if": condition, "then": consequence})
    # Explicitly exclude other repetition values from the default-repetition condition.
    constraints[default_reps - 1]["if"] = {"anyOf": [
        {"not": {"required": ["repetitions"]}},
        {"properties": {"repetitions": {"const": default_reps}}, "required": ["repetitions"]},
    ]}
    completion["allOf"] = constraints
    preset = obj({
        "idle_color": color("Raw idle RGB color.", ring_rgb("IDLE")),
        "active_color": color("Raw progress RGB color.", ring_rgb("ACTIVE")),
        "base_brightness": number("Dimmed idle base brightness for progress and completion (percent).", 0, 100, ring_percent("BASE_BRIGHTNESS")),
        "boundary_opacity": number("Progress boundary opacity (percent).", 0, 100, ring_percent("BOUNDARY_OPACITY")),
        "fps": number("Target frame submission rate (FPS).", 1, 30, integer(SCHEMA, "DEFAULT_FPS")),
        "completion": described(completion, "Optional software-rendered completion effect; defaults apply to omitted fields."),
    }, ("idle_color", "active_color", "base_brightness", "boundary_opacity", "fps"))
    lifecycle = obj({
        "management": described(enum(SCHEMA, "Management"), "unmanaged: no process signals; external: opt in to control an externally started dedicated backend."),
        "idle_policy": described(enum(SCHEMA, "IdlePolicy"), "retain: leave process state unchanged; suspend: resume for writes and suspend after successful activity."),
    })
    lifecycle["if"] = {"properties": {"idle_policy": {"const": "suspend"}}, "required": ["idle_policy"]}
    lifecycle["then"] = {"properties": {"management": {"const": "external"}}, "required": ["management"]}
    backend = obj({
        "type": described(enum(SCHEMA, "BackendKind"), "Backend implementation. OpenRGB is the only supported type currently."),
        "endpoint": string("Numeric loopback socket address with a nonzero port; external management requires IPv4. Validated by notify-light.", default=re.search(r'pub const DEFAULT_ENDPOINT: &str = "([^"]+)";', SCHEMA).group(1)),
        "lifecycle": described(lifecycle, "Optional process-management policy; unmanaged and retain by default."),
    }, ("endpoint",))
    device = obj({
        "backend": string("ID of a configured backend."),
        "layout": string("ID of a configured layout."),
        "preset": string("ID of a configured preset."),
        "controller": string("Exact controller name from device discovery.", pattern=r"\S"),
        "serial": string("Optional exact nonempty controller serial.", pattern=r"\S"),
        "zone": string("Exact zone name from device discovery.", pattern=r"\S"),
        "color_correction": described(enum(COLOR, "ColorCorrection"), "Optional per-device output correction: none (default) or sixbit (clear two low bits per RGB channel)."),
    }, ("backend", "layout", "preset", "controller", "zone"))
    defaults = obj({"target": string("Optional ID of the default configured device.")})
    sections = {
        "backends": named("Named backend definitions.", backend),
        "layouts": named("Named layout definitions.", layout),
        "presets": named("Named visual preset definitions.", preset),
        "devices": named("Named logical device definitions.", device),
    }
    root = obj({
        "schema_version": number("Configuration format version.", 1, 1, 1),
        "include": {"type": "array", "description": "Relative paths to configuration fragments; no parent traversal or nested includes.", "items": {"type": "string", "minLength": 1}, "maxItems": int(re.search(r"const MAX_INCLUDES: usize = (\d+);", LOADER).group(1)), "uniqueItems": True},
        "defaults": defaults,
        **sections,
    }, ("schema_version",))
    for name, schema in (("Config", root), ("Defaults", defaults), ("Backend", backend),
                         ("Lifecycle", lifecycle), ("Layout", layout), ("Preset", preset), ("Completion", completion), ("Device", device)):
        check_fields(name, schema["properties"])
    documents = {"config": root, "fragment": obj(sections)}
    documents.update({name: obj({name: schema}) for name, schema in sections.items()})
    return {name: {"$schema": "http://json-schema.org/draft-07/schema#",
                   "title": f"notify-light v1 {name}",
                   "description": "Editor schema for TOML. Full semantic validation is performed by notify-light config validate.",
                   **schema}
            for name, schema in documents.items()}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="fail if generated files differ")
    args = parser.parse_args()
    if not args.check:
        DEST.mkdir(parents=True, exist_ok=True)
    for name, schema in schemas().items():
        path = DEST / f"{name}.json"
        content = json.dumps(schema, indent=2, ensure_ascii=False) + "\n"
        if args.check:
            if not path.is_file() or path.read_text() != content:
                raise SystemExit(f"stale editor schema: {path.relative_to(ROOT)}; regenerate with python3 .github/scripts/config-schema.py")
        else:
            path.write_text(content)


if __name__ == "__main__":
    main()
