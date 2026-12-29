mod args;
mod pipeline;
mod ppm_labels;
mod render;

use std::process::ExitCode;

use args::{parse_args_os, CliAction, HELP_TEXT};

fn main() -> ExitCode {
    match parse_args_os(std::env::args_os()) {
        Ok(CliAction::Help) => {
            print!("{HELP_TEXT}");
            ExitCode::SUCCESS
        }
        Ok(CliAction::Version) => {
            println!("binary-visualizer {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        Ok(CliAction::Run(config)) => match pipeline::run(&config) {
            Ok(()) => ExitCode::SUCCESS,
            Err(err) => {
                eprintln!("error: {err}");
                ExitCode::FAILURE
            }
        },
        Ok(CliAction::PpmLabels(config)) => match ppm_labels::generate_ppm_labels(&config) {
            Ok(()) => ExitCode::SUCCESS,
            Err(err) => {
                eprintln!("error: {err}");
                ExitCode::FAILURE
            }
        },
        Err(err) => {
            eprintln!("error: {err}");
            ExitCode::from(2)
        }
    }
}
