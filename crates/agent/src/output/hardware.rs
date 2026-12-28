use crate::backend::openrgb::Client;
use std::fmt::Write;

pub fn devices(client: &Client, json: bool) {
    if json {
        let mut out = format!("{{\"schema_version\":1,\"command\":\"devices\",\"protocol\":{},\"devices\":[", client.version);
        for (i, dev) in client.devices.iter().enumerate() {
            if i != 0 { out.push(','); }
            let active = dev.active_mode().map(super::json_string).unwrap_or_else(|| "null".into());
            write!(out, "{{\"index\":{i},\"name\":{},\"active_mode\":{active},\"zones\":[", super::json_string(&dev.name)).unwrap();
            for (j, zone) in dev.zones.iter().enumerate() {
                if j != 0 { out.push(','); }
                write!(out, "{{\"index\":{j},\"name\":{},\"type\":\"{}\",\"leds\":{}}}", super::json_string(&zone.name), zone.kind_name(), zone.leds).unwrap();
            }
            out.push_str("]}");
        }
        out.push_str("]}");
        println!("{out}");
        return;
    }
    println!("OpenRGB devices\n  SDK protocol: {}\n  Controllers: {}", client.version, client.devices.len());
    for (i, dev) in client.devices.iter().enumerate() {
        println!("\nDevice {i}  {:?}\n  Active mode  {:?}\n  Modes        {:?}", dev.name, dev.active_mode().unwrap_or("unknown"), dev.modes);
        for (j, zone) in dev.zones.iter().enumerate() {
            println!("  Zone {j}  {:?}  {}  {} LEDs", zone.name, zone.kind_name(), zone.leds);
        }
    }
    println!("\nRead-only SDK discovery; no LED updates sent.");
}

pub fn submitted() {
    println!("Frame submitted to OpenRGB. Physical LED output is not acknowledged.");
}

pub fn restored() {
    println!("Reference idle frame submitted.");
}

pub fn benchmark(frames: usize, elapsed: f64, mean_ms: f64, max_ms: f64) {
    println!("\nSDK benchmark\n  Frames submitted  {frames}\n  Elapsed           {elapsed:.3} s\n  Submission rate   {:.2} FPS\n  Mean send time    {mean_ms:.3} ms\n  Max send time     {max_ms:.3} ms", frames as f64 / elapsed.max(0.000001));
    println!("\nMeasures local TCP submissions, not physical LED refresh or power.");
}
