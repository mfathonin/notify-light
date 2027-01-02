//! Explicit, short-lived SDK sessions; no process or hardware discovery via CLI.
mod discovery;
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
pub mod lifecycle;
mod protocol;

pub use discovery::Device;
use notify_light_core::{color::ColorCorrection, ring::{Rgb, LED_COUNT}};
pub use protocol::Result;
use protocol::{CONTROLLER, COUNT, NAME, REQUEST_VERSION, TIMEOUT, UPDATE_ZONE, VERSION};
use std::{
    io::ErrorKind,
    net::{SocketAddr, TcpStream},
};

const MAX_DEVICES: u32 = 128;

pub enum Selector {
    Index(u32),
    Name(String),
}

pub struct Target {
    pub endpoint: SocketAddr,
    pub device: Selector,
    pub serial: Option<String>,
    pub zone: Selector,
    pub color_correction: ColorCorrection,
}

fn unique_index<T>(items: &[T], predicate: impl Fn(&T) -> bool) -> Result<u32> {
    let mut matches = items.iter().enumerate().filter(|(_, item)| predicate(item));
    let (index, _) = matches
        .next()
        .ok_or("configured name not found; rediscover devices")?;
    if matches.next().is_some() {
        return Err(
            "configured name is ambiguous; use a unique controller serial or explicit indices"
                .into(),
        );
    }
    Ok(index as u32)
}

pub struct Client {
    stream: TcpStream,
    pub version: u32,
    pub devices: Vec<Device>,
}

impl Client {
    pub fn connect(endpoint: SocketAddr) -> Result<Self> {
        if !endpoint.ip().is_loopback() {
            return Err("SDK endpoint must be loopback".into());
        }
        let mut stream = TcpStream::connect_timeout(&endpoint, TIMEOUT).map_err(|e| {
            format!("cannot connect to SDK at {endpoint}: {e}; start or resume OpenRGB first")
        })?;
        stream
            .set_write_timeout(Some(TIMEOUT))
            .map_err(|e| e.to_string())?;
        stream.set_nodelay(true).map_err(|e| e.to_string())?;
        protocol::send(&mut stream, 0, REQUEST_VERSION, &VERSION.to_le_bytes())?;
        let version =
            protocol::scalar(&protocol::receive(&mut stream, 0, REQUEST_VERSION)?)?.min(VERSION);
        if version < 3 {
            return Err(format!(
                "unsupported OpenRGB SDK version {version}; need v3–5 compatibility"
            ));
        }
        protocol::send(&mut stream, 0, NAME, b"notify-light\0")?;
        protocol::send(&mut stream, 0, COUNT, &[])?;
        let count = protocol::scalar(&protocol::receive(&mut stream, 0, COUNT)?)?;
        if count > MAX_DEVICES {
            return Err("SDK controller count exceeds limit".into());
        }
        let mut devices = Vec::new();
        for device in 0..count {
            protocol::send(&mut stream, device, CONTROLLER, &version.to_le_bytes())?;
            let body = protocol::receive(&mut stream, device, CONTROLLER)?;
            devices.push(discovery::parse(&body, version)?);
        }
        Ok(Self {
            stream,
            version,
            devices,
        })
    }

    pub fn identify(&self, target: &Target) -> Result<(u32, u32)> {
        let device_index = match &target.device {
            Selector::Index(index) => *index,
            Selector::Name(name) => unique_index(&self.devices, |dev| {
                dev.name == *name
                    && target
                        .serial
                        .as_ref()
                        .is_none_or(|serial| dev.serial == *serial)
            })?,
        };
        let device = self
            .devices
            .get(device_index as usize)
            .ok_or("device index not found")?;
        let zone_index = match &target.zone {
            Selector::Index(index) => *index,
            Selector::Name(name) => unique_index(&device.zones, |zone| zone.name == *name)?,
        };
        if device.zones.get(zone_index as usize).is_none() {
            return Err("zone index not found".into());
        }
        Ok((device_index, zone_index))
    }

    pub fn resolve(&self, target: &Target) -> Result<(u32, u32)> {
        let (device_index, zone_index) = self.identify(target)?;
        let device = &self.devices[device_index as usize];
        let zone = &device.zones[zone_index as usize];
        if device
            .zones
            .iter()
            .map(|zone| u64::from(zone.leds))
            .sum::<u64>()
            != device.led_count as u64
        {
            return Err("SDK zone and controller LED counts disagree".into());
        }
        if zone.leds != LED_COUNT as u32 || zone.kind != 1 {
            return Err(format!(
                "reference ring needs a linear {LED_COUNT}-LED zone; selected {} LEDs ({})",
                zone.leds,
                zone.kind_name()
            ));
        }
        if !device
            .active_mode()
            .is_some_and(|mode| mode.eq_ignore_ascii_case("direct"))
        {
            return Err(
                "selected controller is not in Direct mode; set it explicitly in OpenRGB first"
                    .into(),
            );
        }
        Ok((device_index, zone_index))
    }

    pub fn select(self, target: &Target) -> Result<Session> {
        let (device, zone) = self.resolve(target)?;
        Ok(Session {
            client: self,
            device,
            zone,
            valid: true,
            color_correction: target.color_correction,
        })
    }
}

pub struct Session {
    client: Client,
    device: u32,
    zone: u32,
    valid: bool,
    color_correction: ColorCorrection,
}

impl Session {
    /// Legacy indexed targets become unsafe after any unsolicited SDK packet.
    /// Do not reconnect or retry writes using possibly stale indices.
    fn check_connection(&mut self) -> Result<()> {
        let stream = &self.client.stream;
        stream.set_nonblocking(true).map_err(|e| e.to_string())?;
        let pending = stream.peek(&mut [0; 1]);
        stream.set_nonblocking(false).map_err(|e| e.to_string())?;
        match pending {
            Err(e) if e.kind() == ErrorKind::WouldBlock => Ok(()),
            Ok(0) => Err("SDK disconnected".into()),
            Ok(_) => Err("unsolicited SDK data; stop and rediscover before writing".into()),
            Err(e) => Err(format!("SDK connection: {e}")),
        }
    }

    pub fn write(&mut self, frame: &[Rgb; LED_COUNT]) -> Result<()> {
        if !self.valid {
            return Err("SDK session invalidated; no further writes attempted".into());
        }
        let corrected = frame.map(|color| self.color_correction.apply(color));
        let result = self.check_connection().and_then(|()| {
            protocol::send(
                &mut self.client.stream,
                self.device,
                UPDATE_ZONE,
                &protocol::zone_frame(self.zone, &corrected),
            )
        });
        if result.is_err() {
            self.valid = false;
        }
        result
    }
}
