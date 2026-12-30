use super::protocol::{Cursor, Result};

pub struct Device {
    pub name: String,
    pub serial: String,
    pub modes: Vec<String>,
    pub active: Option<usize>,
    pub zones: Vec<Zone>,
    pub led_count: usize,
}

impl Device {
    pub fn active_mode(&self) -> Option<&str> {
        self.active
            .and_then(|i| self.modes.get(i))
            .map(String::as_str)
    }
}

pub struct Zone {
    pub name: String,
    pub kind: u32,
    pub leds: u32,
}

impl Zone {
    pub fn kind_name(&self) -> &'static str {
        match self.kind {
            0 => "single",
            1 => "linear",
            2 => "matrix",
            _ => "unknown",
        }
    }
}

pub fn parse(body: &[u8], version: u32) -> Result<Device> {
    let mut data = Cursor::new(body);
    if data.u32()? as usize != body.len() {
        return Err("SDK controller length mismatch".into());
    }
    data.u32()?; // Device type.
    let name = data.string()?;
    // Vendor, description and firmware version are not needed.
    for _ in 0..3 {
        data.string()?;
    }
    let serial = data.string()?;
    data.string()?; // Location.
    let mode_count = data.u16()?;
    let active = data.u32()? as usize;
    let mut modes = Vec::with_capacity(mode_count);
    for _ in 0..mode_count {
        modes.push(data.string()?);
        data.take(12 * 4)?; // Fixed v3–5 mode fields.
        data.skip_colors()?;
    }
    let zone_count = data.u16()?;
    let mut zones = Vec::with_capacity(zone_count);
    for _ in 0..zone_count {
        let name = data.string()?;
        let kind = data.u32()?;
        data.take(8)?; // Minimum and maximum size.
        let leds = data.u32()?;
        let matrix_bytes = data.u16()?;
        data.take(matrix_bytes)?;
        if version >= 4 {
            let segments = data.u16()?;
            for _ in 0..segments {
                data.string()?;
                data.take(12)?;
            }
        }
        if version >= 5 {
            data.u32()?; // Zone flags.
        }
        zones.push(Zone { name, kind, leds });
    }
    let leds = data.u16()?;
    for _ in 0..leds {
        data.string()?;
        data.u32()?;
    }
    data.skip_colors()?;
    if version >= 5 {
        let names = data.u16()?;
        for _ in 0..names {
            data.string()?;
        }
        data.u32()?; // Device flags.
    }
    data.finish()?;
    Ok(Device {
        name,
        serial,
        modes,
        active: (active < mode_count).then_some(active),
        zones,
        led_count: leds,
    })
}
