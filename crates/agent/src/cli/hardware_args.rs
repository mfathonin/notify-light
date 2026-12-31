use crate::backend::openrgb::{Selector, Target};
use notify_light_core::{
    config::{Config, Device, Rendering},
    ring::{Direction, RingStyle, LED_COUNT},
};
use std::{ffi::OsString, net::SocketAddr, path::PathBuf};

pub struct TestOptions {
    pub target: Target,
    pub led: Option<usize>,
    pub brightness: u8,
    pub direction: Direction,
    pub style: RingStyle,
}

pub struct BenchmarkOptions {
    pub target: Target,
    pub frames: u32,
    pub fps: u32,
    pub direction: Direction,
    pub style: RingStyle,
}

#[derive(Default)]
pub struct HardwareArgs {
    pub apply: bool,
    pub target_id: Option<String>,
    pub server: Option<SocketAddr>,
    pub token_file: Option<PathBuf>,
    endpoint: Option<SocketAddr>,
    device: Option<u32>,
    zone: Option<u32>,
    led: Option<usize>,
    brightness: Option<u8>,
    frames: Option<u32>,
    fps: Option<u32>,
}

fn value<T: std::str::FromStr>(
    input: &mut impl Iterator<Item = OsString>,
) -> Result<T, &'static str> {
    input
        .next()
        .and_then(|v| v.to_str()?.parse().ok())
        .ok_or("missing or invalid hardware option value")
}

fn set<T>(slot: &mut Option<T>, v: T) -> Result<(), &'static str> {
    if slot.replace(v).is_some() {
        return Err("hardware option specified more than once");
    }
    Ok(())
}

impl HardwareArgs {
    pub fn parse(
        &mut self,
        arg: &str,
        input: &mut impl Iterator<Item = OsString>,
    ) -> Result<bool, &'static str> {
        match arg {
            "--apply" => {
                if self.apply {
                    return Err("--apply specified more than once");
                }
                self.apply = true;
            }
            "--target" => {
                let id: String = value(input)?;
                if id.is_empty() || id.starts_with('-') {
                    return Err("missing target identifier");
                }
                set(&mut self.target_id, id)?;
            }
            "--server" => {
                let address: SocketAddr = value(input)?;
                if !address.ip().is_loopback() || address.port() == 0 {
                    return Err("--server requires a loopback IP and nonzero port");
                }
                set(&mut self.server, address)?;
            }
            "--token-file" => {
                let path = input
                    .next()
                    .map(PathBuf::from)
                    .ok_or("missing token file path")?;
                if !path.is_absolute() {
                    return Err("--token-file requires an absolute path");
                }
                set(&mut self.token_file, path)?;
            }
            "--endpoint" => {
                let addr: SocketAddr = value(input)?;
                if !addr.ip().is_loopback() || addr.port() == 0 {
                    return Err("--endpoint requires a loopback IP and nonzero port");
                }
                set(&mut self.endpoint, addr)?;
            }
            "--device" => set(&mut self.device, value(input)?)?,
            "--zone" => set(&mut self.zone, value(input)?)?,
            "--led" => set(&mut self.led, value(input)?)?,
            "--brightness" => set(&mut self.brightness, value(input)?)?,
            "--frames" => set(&mut self.frames, value(input)?)?,
            "--fps" => set(&mut self.fps, value(input)?)?,
            _ => return Ok(false),
        }
        Ok(true)
    }

    pub fn used(&self) -> bool {
        self.target_id.is_some()
            || self.server.is_some()
            || self.token_file.is_some()
            || self.apply
            || self.endpoint.is_some()
            || self.device.is_some()
            || self.zone.is_some()
            || self.test_flags()
            || self.benchmark_flags()
    }

    fn test_flags(&self) -> bool {
        self.led.is_some() || self.brightness.is_some()
    }
    fn benchmark_flags(&self) -> bool {
        self.frames.is_some() || self.fps.is_some()
    }

    pub fn validate(&self, command: super::Command, json: bool) -> Result<(), &'static str> {
        use super::Command::*;
        if command != Agent && (self.server.is_some() || self.token_file.is_some()) {
            return Err("--server and --token-file require agent");
        }
        if self.server.is_some() != self.token_file.is_some() {
            return Err("remote agent mode requires both --server and --token-file");
        }
        match command {
            Preview => {
                if self.test_flags() || self.benchmark_flags() {
                    return Err("test and benchmark options cannot be used with preview");
                }
                if self.apply && json {
                    return Err("--json is unavailable with --apply");
                }
                if !self.apply
                    && (self.endpoint.is_some() || self.device.is_some() || self.zone.is_some())
                {
                    return Err("physical hardware overrides require --apply");
                }
            }
            Devices | Doctor => {
                if self.apply
                    || self.device.is_some()
                    || self.zone.is_some()
                    || self.test_flags()
                    || self.benchmark_flags()
                {
                    return Err("discovery accepts only --endpoint and --target hardware options");
                }
            }
            Test => {
                if self.apply || self.benchmark_flags() || json {
                    return Err("test does not accept --apply, --json or benchmark options");
                }
                if self.brightness.is_some_and(|n| !(1..=100).contains(&n))
                    || self.led.is_some_and(|i| i >= LED_COUNT)
                {
                    return Err("brightness must be 1–100 and LED index must be 0–14");
                }
            }
            Benchmark => {
                if self.apply || self.test_flags() || json {
                    return Err("benchmark does not accept --apply, --json or test options");
                }
                if self.frames.is_some_and(|n| !(2..=600).contains(&n))
                    || self.fps.is_some_and(|n| !(1..=30).contains(&n))
                {
                    return Err("frames must be 2–600 and fps must be 1–30");
                }
            }
            Agent => {
                if self.test_flags() || self.benchmark_flags() {
                    return Err("agent does not accept test or benchmark options");
                }
                if !self.apply
                    && (self.endpoint.is_some() || self.device.is_some() || self.zone.is_some())
                {
                    return Err("physical hardware overrides require --apply");
                }
            }
            _ => {
                if self.used() {
                    return Err("hardware options require a hardware command");
                }
            }
        }
        Ok(())
    }

    pub fn endpoint(&self, config: &Config, device: Option<&Device>) -> SocketAddr {
        self.endpoint.unwrap_or_else(|| config.endpoint(device))
    }

    pub fn target(&self, config: &Config, device: Option<&Device>) -> Result<Target, &'static str> {
        let controller = match self.device {
            Some(index) => Selector::Index(index),
            None => Selector::Name(
                device
                    .ok_or("run nlight init or supply --device and --zone")?
                    .controller
                    .clone(),
            ),
        };
        let zone = match self.zone {
            Some(index) => Selector::Index(index),
            None => Selector::Name(
                device
                    .ok_or("run nlight init or supply --device and --zone")?
                    .zone
                    .clone(),
            ),
        };
        let serial = if self.device.is_none() {
            device.and_then(|d| d.serial.clone())
        } else {
            None
        };
        Ok(Target {
            endpoint: self.endpoint(config, device),
            device: controller,
            zone,
            serial,
        })
    }

    pub fn test(&self, target: Target, rendering: Rendering) -> TestOptions {
        TestOptions {
            target,
            led: self.led,
            brightness: self.brightness.unwrap_or(25),
            direction: rendering.direction,
            style: rendering.style,
        }
    }

    pub fn benchmark(&self, target: Target, rendering: Rendering) -> BenchmarkOptions {
        BenchmarkOptions {
            target,
            frames: self.frames.unwrap_or(100),
            fps: self.fps.unwrap_or(rendering.fps),
            direction: rendering.direction,
            style: rendering.style,
        }
    }
}
