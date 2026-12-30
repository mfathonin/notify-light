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

/// Compact offline timeline summary; all 15 LEDs share each sampled color.
pub fn completion(render: notify_light_core::config::Rendering, json: bool) {
    use std::time::Duration;
    let effect = render.completion;
    let duration = effect.duration_ms();
    let hex = |Rgb(r, g, b)| format!("#{r:02X}{g:02X}{b:02X}");
    let color = hex(effect.color());
    let base = hex(render.style.dimmed_idle());
    let idle = hex(effect.frame(Duration::from_millis(u64::from(duration)), render.style)[0]);
    let start = hex(effect.frame(Duration::ZERO, render.style)[0]);
    if json {
        println!(
            r#"{{"schema_version":1,"command":"preview","simulation":true,"state":"complete","effect":"crossfade","duration_ms":{duration},"repetitions":{},"fps":{},"led_count":{LED_COUNT},"start_color":"{start}","base_color":"{base}","peak_color":"{color}","end_color":"{idle}"}}"#,
            effect.repetitions(), render.fps
        );
    } else {
        println!("notify-light preview\nSimulation only — no hardware accessed.\n");
        println!("Effect       Completion (crossfade)");
        println!("Duration     {:.2} s (including return to idle)", f64::from(duration) / 1000.0);
        println!("Repetitions  {}", effect.repetitions());
        println!("Target FPS   {}", render.fps);
        println!("Entry        {start} → {base}");
        println!("Crossfade    {base} ↔ {color}");
        println!("Return       {base} → {idle}");
        println!("Layout       {LED_COUNT} LEDs (uniform color)");
    }
}
