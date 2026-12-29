use crate::backend::openrgb::{Target, DEFAULT_ENDPOINT};
use notify_light_core::ring::{Direction, LED_COUNT};
use std::{ffi::OsString, net::SocketAddr};

pub struct TestOptions {
    pub target: Target,
    pub led: Option<usize>,
    pub brightness: u8,
    pub direction: Direction,
}

pub struct BenchmarkOptions {
    pub target: Target,
    pub frames: u32,
    pub fps: u32,
    pub direction: Direction,
}

#[derive(Default)]
pub struct HardwareArgs {
    pub apply: bool,
    endpoint: Option<SocketAddr>,
    device: Option<u32>,
    zone: Option<u32>,
    led: Option<usize>,
    brightness: Option<u8>,
    frames: Option<u32>,
    fps: Option<u32>,
}

fn value<T: std::str::FromStr>(input: &mut impl Iterator<Item = OsString>) -> Result<T, &'static str> {
    input.next().and_then(|v| v.to_str()?.parse().ok()).ok_or("missing or invalid hardware option value")
}

fn set<T>(slot: &mut Option<T>, v: T) -> Result<(), &'static str> {
    if slot.replace(v).is_some() {
        return Err("hardware option specified more than once");
    }
    Ok(())
}

impl HardwareArgs {
    pub fn parse(&mut self, arg: &str, input: &mut impl Iterator<Item = OsString>) -> Result<bool, &'static str> {
        match arg {
            "--apply" => {
                if self.apply {
                    return Err("--apply specified more than once");
                }
                self.apply = true;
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
        self.apply || self.endpoint.is_some() || self.device.is_some() || self.zone.is_some()
            || self.test_flags() || self.benchmark_flags()
    }

    fn test_flags(&self) -> bool {
        self.led.is_some() || self.brightness.is_some()
    }

    fn benchmark_flags(&self) -> bool {
        self.frames.is_some() || self.fps.is_some()
    }

    fn endpoint(&self) -> SocketAddr {
        self.endpoint.unwrap_or_else(|| DEFAULT_ENDPOINT.parse().expect("valid default SDK endpoint"))
    }

    pub fn discovery(&self) -> Result<SocketAddr, &'static str> {
        if self.apply || self.device.is_some() || self.zone.is_some() || self.test_flags() || self.benchmark_flags() {
            return Err("devices accepts only --endpoint and output options");
        }
        Ok(self.endpoint())
    }

    fn target(&self) -> Result<Target, &'static str> {
        Ok(Target {
            endpoint: self.endpoint(),
            device: self.device.ok_or("explicit --device INDEX required")?,
            zone: self.zone.ok_or("explicit --zone INDEX required")?,
        })
    }

    pub fn preview(&self) -> Result<Option<Target>, &'static str> {
        if self.test_flags() || self.benchmark_flags() {
            return Err("test and benchmark options cannot be used with preview");
        }
        if self.apply {
            Ok(Some(self.target()?))
        } else if self.used() {
            Err("hardware options require --apply for preview")
        } else {
            Ok(None)
        }
    }

    pub fn test(&self, direction: Direction) -> Result<TestOptions, &'static str> {
        if self.apply || self.benchmark_flags() {
            return Err("test does not accept --apply or benchmark options");
        }
        let brightness = self.brightness.unwrap_or(25);
        if !(1..=100).contains(&brightness) || self.led.is_some_and(|i| i >= LED_COUNT) {
            return Err("brightness must be 1–100 and LED index must be 0–14");
        }
        Ok(TestOptions { target: self.target()?, led: self.led, brightness, direction })
    }

    pub fn benchmark(&self, direction: Direction) -> Result<BenchmarkOptions, &'static str> {
        if self.apply || self.test_flags() {
            return Err("benchmark does not accept --apply or test options");
        }
        let frames = self.frames.unwrap_or(100);
        let fps = self.fps.unwrap_or(15);
        if !(2..=600).contains(&frames) || !(1..=30).contains(&fps) {
            return Err("frames must be 2–600 and fps must be 1–30");
        }
        Ok(BenchmarkOptions { target: self.target()?, frames, fps, direction })
    }
}
