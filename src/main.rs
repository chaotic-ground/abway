use std::process::ExitCode;

use abway::{Version, lower, raise};

const USAGE: &str = "usage: abway --target <version> <input.ab>\n       \
abway --from <version> --to <version> <input.ab>\n\n\
Prints the converted source on standard output. --target lowers Amber 0.6 code to an older\n\
compiler (only 0.5 so far); --from and --to raise code written for an older compiler.";

enum Mode {
    Lower(Version),
    Raise(Version, Version),
}

fn parse_args(args: &[String]) -> Result<(Mode, &str), String> {
    let version = |s: &str| s.parse::<Version>();
    match args {
        [flag, target, input] if flag == "--target" => Ok((Mode::Lower(version(target)?), input)),
        [from_flag, from, to_flag, to, input] if from_flag == "--from" && to_flag == "--to" => {
            Ok((Mode::Raise(version(from)?, version(to)?), input))
        }
        _ => Err(USAGE.into()),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (mode, input) = match parse_args(&args) {
        Ok(parsed) => parsed,
        Err(e) if e == USAGE => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
        Err(e) => {
            eprintln!("abway: {e}");
            return ExitCode::from(2);
        }
    };
    let source = match std::fs::read_to_string(input) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("abway: {input}: {e}");
            return ExitCode::FAILURE;
        }
    };
    let converted = match mode {
        Mode::Lower(target) => lower(&source, target),
        Mode::Raise(from, to) => raise(&source, from, to),
    };
    match converted {
        Ok(out) => {
            print!("{out}");
            ExitCode::SUCCESS
        }
        Err(errors) => {
            for e in errors {
                eprintln!("{input}: {e}");
            }
            ExitCode::FAILURE
        }
    }
}
