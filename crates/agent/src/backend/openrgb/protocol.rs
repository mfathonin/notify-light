//! Minimal OpenRGB SDK v3–5 wire codec. See the upstream SDK documentation.
use notify_light_core::ring::Rgb;
use std::{
    io::{self, Read, Write},
    net::TcpStream,
    time::{Duration, Instant},
};

pub const VERSION: u32 = 5;
pub const COUNT: u32 = 0;
pub const CONTROLLER: u32 = 1;
pub const REQUEST_VERSION: u32 = 40;
pub const NAME: u32 = 50;
pub const UPDATE_ZONE: u32 = 1051;
const MAX_PAYLOAD: usize = 4 * 1024 * 1024;
pub const TIMEOUT: Duration = Duration::from_secs(2);

pub type Result<T> = std::result::Result<T, String>;

pub fn send(stream: &mut TcpStream, device: u32, kind: u32, body: &[u8]) -> Result<()> {
    let mut packet = Vec::with_capacity(16 + body.len());
    packet.extend_from_slice(b"ORGB");
    packet.extend_from_slice(&device.to_le_bytes());
    packet.extend_from_slice(&kind.to_le_bytes());
    packet.extend_from_slice(&(body.len() as u32).to_le_bytes());
    packet.extend_from_slice(body);
    stream.write_all(&packet).map_err(|e| format!("SDK write: {e}"))
}

fn read_exact_until(stream: &mut TcpStream, mut dest: &mut [u8], deadline: Instant) -> Result<()> {
    while !dest.is_empty() {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err("SDK response deadline exceeded".into());
        }
        stream.set_read_timeout(Some(remaining)).map_err(|e| e.to_string())?;
        match stream.read(dest) {
            Ok(0) => return Err("SDK disconnected".into()),
            Ok(n) => dest = &mut dest[n..],
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(format!("SDK read: {e}")),
        }
    }
    Ok(())
}

pub fn receive(stream: &mut TcpStream, device: u32, kind: u32) -> Result<Vec<u8>> {
    let deadline = Instant::now() + TIMEOUT;
    let mut header = [0; 16];
    read_exact_until(stream, &mut header, deadline)?;
    if &header[..4] != b"ORGB" {
        return Err("invalid SDK packet magic".into());
    }
    let mut fields = Cursor::new(&header[4..]);
    if fields.u32()? != device || fields.u32()? != kind {
        return Err("unexpected SDK response; device list may have changed".into());
    }
    let size = fields.u32()? as usize;
    if size > MAX_PAYLOAD {
        return Err("SDK packet exceeds size limit".into());
    }
    let mut body = vec![0; size];
    read_exact_until(stream, &mut body, deadline)?;
    Ok(body)
}

pub fn scalar(body: &[u8]) -> Result<u32> {
    if body.len() != 4 {
        return Err("expected one SDK integer".into());
    }
    Cursor::new(body).u32()
}

pub fn zone_frame(zone: u32, colors: &[Rgb]) -> Vec<u8> {
    let size = 10 + colors.len() * 4;
    let mut body = Vec::with_capacity(size);
    body.extend_from_slice(&(size as u32).to_le_bytes());
    body.extend_from_slice(&zone.to_le_bytes());
    body.extend_from_slice(&(colors.len() as u16).to_le_bytes());
    for Rgb(r, g, b) in colors {
        body.extend_from_slice(&[*r, *g, *b, 0]);
    }
    body
}

/// Bounds-check every read, including skipped fields.
pub struct Cursor<'a> {
    rest: &'a [u8],
}

impl<'a> Cursor<'a> {
    pub fn new(rest: &'a [u8]) -> Self {
        Self { rest }
    }

    pub fn take(&mut self, count: usize) -> Result<&'a [u8]> {
        if count > self.rest.len() {
            return Err("truncated SDK controller data".into());
        }
        let (head, tail) = self.rest.split_at(count);
        self.rest = tail;
        Ok(head)
    }

    pub fn u16(&mut self) -> Result<usize> {
        let bytes = self.take(2)?;
        Ok(u16::from_le_bytes([bytes[0], bytes[1]]) as usize)
    }

    pub fn u32(&mut self) -> Result<u32> {
        let bytes = self.take(4)?;
        Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    pub fn string(&mut self) -> Result<String> {
        let len = self.u16()?;
        let bytes = self.take(len)?;
        let value = bytes.strip_suffix(&[0]).ok_or("unterminated SDK string")?;
        Ok(String::from_utf8_lossy(value).into_owned())
    }

    pub fn skip_colors(&mut self) -> Result<()> {
        let count = self.u16()?;
        self.take(count * 4)?;
        Ok(())
    }

    pub fn finish(self) -> Result<()> {
        if self.rest.is_empty() {
            Ok(())
        } else {
            Err("unexpected trailing SDK controller data".into())
        }
    }
}
