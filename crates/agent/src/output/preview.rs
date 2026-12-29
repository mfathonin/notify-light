use super::json_string;
use notify_light_core::ring::{Rgb, RingState, LED_COUNT};

pub fn print(state: RingState, frame: &[Rgb; LED_COUNT], offset: usize, json: bool) {
    let (name, progress, direction) = match state {
        RingState::Idle => ("idle", None, None),
        RingState::Progress(progress, direction) => {
            ("progress", Some(progress.percent()), Some(direction))
        }
    };
    let hex = |Rgb(r, g, b)| format!("#{r:02X}{g:02X}{b:02X}");

    if json {
        let colors = frame
            .iter()
            .map(|&color| json_string(&hex(color)))
            .collect::<Vec<_>>()
            .join(",");
        let percent = progress.map_or_else(|| "null".to_owned(), |value| value.to_string());
        let direction =
            direction.map_or_else(|| "null".to_owned(), |value| json_string(value.name()));
        println!(
            "{{\"schema_version\":1,\"command\":\"preview\",\"simulation\":true,\"state\":\"{name}\",\"progress_percent\":{percent},\"direction\":{direction},\"start_offset\":{offset},\"colors\":[{colors}]}}"
        );
        return;
    }

    println!("notify-light preview\nSimulation only — no hardware accessed.\n");
    println!("Layout     {LED_COUNT}-LED reference ring");
    println!("State      {name}");
    if let (Some(percent), Some(direction)) = (progress, direction) {
        println!(
            "Progress   {percent}%\nDirection  {}\nStart LED  {}",
            direction.name(),
            direction.index_at(0, offset)
        );
    }
    println!("\nLED colors (zero-based physical index)");
    for (row, colors) in frame.chunks(5).enumerate() {
        let first = row * 5;
        let last = first + colors.len() - 1;
        let values = colors
            .iter()
            .map(|&color| hex(color))
            .collect::<Vec<_>>()
            .join(" ");
        println!("  {first:02}–{last:02}  {values}");
    }
}
