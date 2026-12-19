use std::process::ExitCode;

use retrossil::{Target, lower};

const USAGE: &str = "usage: retrossil --target <version> <input.ab>\n\n\
Prints the lowered source on standard output. Supported targets: 0.5";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (target, input) = match args.as_slice() {
        [flag, target, input] if flag == "--target" => (target, input),
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    let target: Target = match target.parse() {
        Ok(t) => t,
        Err(e) => {
            eprintln!("retrossil: {e}");
            return ExitCode::from(2);
        }
    };
    let source = match std::fs::read_to_string(input) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("retrossil: {input}: {e}");
            return ExitCode::FAILURE;
        }
    };
    match lower(&source, target) {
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
