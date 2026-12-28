use crate::output;
use notify_light_core::ring::RingState;
use std::process::ExitCode;

pub(in crate::cli) fn run(state: RingState, json: bool) -> ExitCode {
    output::preview::print(state, &state.render(), json);
    ExitCode::SUCCESS
}
