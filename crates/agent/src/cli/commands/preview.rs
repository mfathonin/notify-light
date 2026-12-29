use crate::output;
use notify_light_core::ring::{RingState, RingStyle};
use std::process::ExitCode;

pub(in crate::cli) fn run(state: RingState, style: RingStyle, json: bool) -> ExitCode {
    output::preview::print(state, &state.render(style), style.offset, json);
    ExitCode::SUCCESS
}
