use crate::output;
use notify_light_core::config::Rendering;
use notify_light_core::ring::{RingState, RingStyle};
use std::process::ExitCode;

pub(in crate::cli) fn run(state: RingState, style: RingStyle, json: bool) -> ExitCode {
    output::preview::print(state, &state.render(style), style.offset, json);
    ExitCode::SUCCESS
}

pub(in crate::cli) fn completion(render: Rendering, json: bool) -> ExitCode {
    output::preview::completion(render, json);
    ExitCode::SUCCESS
}
