//! Small local event/state contract used by the foreground agent.

use crate::progress::Progress;

#[derive(Clone, Copy, Debug)]
pub enum Event {
    Idle,
    Progress(Progress),
    Complete,
    Quit,
}

impl Event {
    /// Parse the v0.1 line protocol: idle, progress PERCENT, complete, quit.
    pub fn parse(line: &str) -> Result<Self, String> {
        let mut parts = line.split_whitespace();
        match parts.next() {
            Some("idle") if parts.next().is_none() => Ok(Self::Idle),
            Some("complete") if parts.next().is_none() => Ok(Self::Complete),
            Some("quit") if parts.next().is_none() => Ok(Self::Quit),
            Some("progress") => {
                let value = parts
                    .next()
                    .ok_or_else(|| "progress requires a percentage from 0 to 100".to_owned())?
                    .parse::<f64>()
                    .map_err(|_| "progress requires a percentage from 0 to 100".to_owned())?;
                if parts.next().is_some() {
                    return Err("progress accepts exactly one percentage".into());
                }
                Progress::from_percent(value)
                    .map(Self::Progress)
                    .ok_or_else(|| "progress requires a percentage from 0 to 100".into())
            }
            Some(_) | None => Err("event must be idle, progress PERCENT, complete or quit".into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Event;

    #[test]
    fn parses_the_local_event_protocol() {
        assert!(matches!(Event::parse("idle"), Ok(Event::Idle)));
        assert!(matches!(Event::parse("progress 42.5"), Ok(Event::Progress(value)) if (value.percent() - 42.5).abs() < f64::EPSILON));
        assert!(matches!(Event::parse("complete"), Ok(Event::Complete)));
        assert!(matches!(Event::parse("quit"), Ok(Event::Quit)));
    }

    #[test]
    fn rejects_malformed_or_out_of_range_events() {
        for line in ["", "progress", "progress -1", "progress 101", "progress 10 extra", "unknown"] {
            assert!(Event::parse(line).is_err(), "accepted invalid event: {line}");
        }
    }
}
