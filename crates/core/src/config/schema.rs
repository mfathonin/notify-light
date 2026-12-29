//! Declarative configuration for the reference-ring prototype.
use crate::ring::{Direction, Rgb, RingStyle, LED_COUNT};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, net::SocketAddr};

pub const DEFAULT_ENDPOINT: &str = "127.0.0.1:6742";
pub const DEFAULT_FPS: u32 = 20;
pub const DEFAULT_ID: &str = "reference";
pub type Result<T> = std::result::Result<T, String>;

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub schema_version: u32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub include: Vec<String>,
    #[serde(default)]
    pub defaults: Defaults,
    #[serde(default)]
    pub backends: BTreeMap<String, Backend>,
    #[serde(default)]
    pub layouts: BTreeMap<String, Layout>,
    #[serde(default)]
    pub presets: BTreeMap<String, Preset>,
    #[serde(default)]
    pub devices: BTreeMap<String, Device>,
}

#[derive(Debug, Serialize, Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct Defaults {
    pub target: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Backend {
    pub endpoint: SocketAddr,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Layout {
    pub led_count: usize,
    pub start_offset: usize,
    pub direction: Direction,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Preset {
    pub idle_color: String,
    pub active_color: String,
    pub base_brightness: u8,
    pub boundary_opacity: u8,
    pub fps: u32,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Device {
    pub backend: String,
    pub layout: String,
    pub preset: String,
    pub controller: String,
    pub serial: Option<String>,
    pub zone: String,
}

#[derive(Clone, Copy)]
pub struct Rendering {
    pub style: RingStyle,
    pub direction: Direction,
    pub fps: u32,
}

impl Default for Rendering {
    fn default() -> Self {
        Self {
            style: RingStyle::default(),
            direction: Direction::Forward,
            fps: DEFAULT_FPS,
        }
    }
}

fn hex(rgb: Rgb) -> String {
    format!("#{:02X}{:02X}{:02X}", rgb.0, rgb.1, rgb.2)
}

fn color(value: &str) -> Result<Rgb> {
    let digits = value.strip_prefix('#').ok_or("color requires #RRGGBB")?;
    if digits.len() != 6 || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("color requires #RRGGBB".into());
    }
    let n = u32::from_str_radix(digits, 16).map_err(|_| "invalid RGB color")?;
    Ok(Rgb((n >> 16) as u8, (n >> 8) as u8, n as u8))
}

impl Preset {
    fn validate(&self) -> Result<()> {
        color(&self.idle_color)?;
        color(&self.active_color)?;
        if self.base_brightness > 100
            || self.boundary_opacity > 100
            || !(1..=30).contains(&self.fps)
        {
            return Err("preset brightness/opacity must be 0–100 and fps 1–30".into());
        }
        Ok(())
    }
}

impl Config {
    /// A valid offline template with no hardware target selected.
    pub fn template() -> Self {
        let style = RingStyle::default();
        Self {
            schema_version: 1,
            include: Vec::new(),
            defaults: Defaults::default(),
            backends: BTreeMap::from([(
                DEFAULT_ID.into(),
                Backend {
                    endpoint: DEFAULT_ENDPOINT.parse().unwrap(),
                },
            )]),
            layouts: BTreeMap::from([(
                DEFAULT_ID.into(),
                Layout {
                    led_count: LED_COUNT,
                    start_offset: style.offset,
                    direction: Direction::Forward,
                },
            )]),
            presets: BTreeMap::from([(
                DEFAULT_ID.into(),
                Preset {
                    idle_color: hex(style.idle),
                    active_color: hex(style.active),
                    base_brightness: (style.base_brightness * 100.0).round() as u8,
                    boundary_opacity: (style.boundary_opacity * 100.0).round() as u8,
                    fps: DEFAULT_FPS,
                },
            )]),
            devices: BTreeMap::new(),
        }
    }

    pub fn validate(&self) -> Result<()> {
        if self.schema_version != 1 {
            return Err("unsupported configuration schema version; expected 1".into());
        }
        for backend in self.backends.values() {
            if !backend.endpoint.ip().is_loopback() || backend.endpoint.port() == 0 {
                return Err("backend endpoint must be a loopback IP with nonzero port".into());
            }
        }
        for layout in self.layouts.values() {
            if layout.led_count != LED_COUNT || layout.start_offset >= LED_COUNT {
                return Err("reference layout requires 15 LEDs and offset 0–14".into());
            }
        }
        for preset in self.presets.values() {
            preset.validate()?;
        }
        for dev in self.devices.values() {
            if !self.backends.contains_key(&dev.backend)
                || !self.layouts.contains_key(&dev.layout)
                || !self.presets.contains_key(&dev.preset)
            {
                return Err("device references an unknown backend, layout or preset".into());
            }
            if dev.controller.trim().is_empty()
                || dev.zone.trim().is_empty()
                || dev.serial.as_ref().is_some_and(|s| s.trim().is_empty())
            {
                return Err("device controller, zone and optional serial must be nonempty".into());
            }
        }
        if self
            .defaults
            .target
            .as_ref()
            .is_some_and(|id| !self.devices.contains_key(id))
        {
            return Err("default target references an unknown device".into());
        }
        Ok(())
    }

    pub fn device(&self, target: Option<&str>) -> Result<Option<&Device>> {
        let Some(id) = target.or(self.defaults.target.as_deref()) else {
            return Ok(None);
        };
        self.devices
            .get(id)
            .map(Some)
            .ok_or_else(|| "unknown configured target".into())
    }

    pub fn rendering(&self, device: Option<&Device>) -> Result<Rendering> {
        let (layout, preset) = match device {
            Some(dev) => (self.layouts.get(&dev.layout), self.presets.get(&dev.preset)),
            None => (self.layouts.get(DEFAULT_ID), self.presets.get(DEFAULT_ID)),
        };
        let mut render = Rendering::default();
        if let Some(layout) = layout {
            render.style.offset = layout.start_offset;
            render.direction = layout.direction;
        }
        if let Some(preset) = preset {
            render.style.idle = color(&preset.idle_color)?;
            render.style.active = color(&preset.active_color)?;
            render.style.base_brightness = f64::from(preset.base_brightness) / 100.0;
            render.style.boundary_opacity = f64::from(preset.boundary_opacity) / 100.0;
            render.fps = preset.fps;
        }
        Ok(render)
    }

    pub fn endpoint(&self, device: Option<&Device>) -> SocketAddr {
        let id = device.map(|dev| dev.backend.as_str()).unwrap_or(DEFAULT_ID);
        self.backends
            .get(id)
            .map(|b| b.endpoint)
            .unwrap_or_else(|| DEFAULT_ENDPOINT.parse().unwrap())
    }
}
