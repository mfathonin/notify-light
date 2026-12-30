//! Self-contained editor schemas embedded in the executable for offline export.

pub const EDITOR_SCHEMA_URL: &str =
    "https://projects.nararya.id/notify-light/schema/v1/config.json";

#[derive(Clone, Copy, Debug)]
pub enum EditorSchema {
    Root,
    Fragment,
    Backends,
    Layouts,
    Presets,
    Devices,
}

impl EditorSchema {
    pub fn parse(name: &str) -> Option<Self> {
        Some(match name {
            "root" | "config" => Self::Root,
            "fragment" => Self::Fragment,
            "backends" => Self::Backends,
            "layouts" => Self::Layouts,
            "presets" => Self::Presets,
            "devices" => Self::Devices,
            _ => return None,
        })
    }

    pub fn json(self) -> &'static str {
        match self {
            Self::Root => include_str!("../../../../schemas/v1/config.json"),
            Self::Fragment => include_str!("../../../../schemas/v1/fragment.json"),
            Self::Backends => include_str!("../../../../schemas/v1/backends.json"),
            Self::Layouts => include_str!("../../../../schemas/v1/layouts.json"),
            Self::Presets => include_str!("../../../../schemas/v1/presets.json"),
            Self::Devices => include_str!("../../../../schemas/v1/devices.json"),
        }
    }
}
