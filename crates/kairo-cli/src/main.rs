//! `kairo` — convert romaji to a Japanese prompt.
//!
//! Usage:
//!   kairo "kono kansuu wo naosite"      # convert the argument
//!   echo "..." | kairo                  # convert each line from stdin
//!   kairo --help

use std::io::{self, BufRead, Write};
use std::process::ExitCode;

use kairo_core::Converter;

const HELP: &str = "\
kairo — romaji to Japanese for coding agents

USAGE:
    kairo [TEXT]        Convert TEXT and print the result.
    kairo               Read stdin line by line and convert each line.

OPTIONS:
    -h, --help          Show this help.
    -V, --version       Show version.

EXAMPLES:
    kairo \"kono kansuu wo naosite\"
    echo \"src/main.rs no error wo naosite\" | kairo
";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();

    if args.iter().any(|a| a == "-h" || a == "--help") {
        print!("{HELP}");
        return ExitCode::SUCCESS;
    }
    if args.iter().any(|a| a == "-V" || a == "--version") {
        println!("kairo {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }

    // Pick up ~/.config/kairo/user.tsv and ./.kairo.tsv when present.
    let converter = Converter::with_standard_dictionaries();

    if args.is_empty() {
        run_stdin(&converter)
    } else {
        println!("{}", converter.convert(&args.join(" ")));
        ExitCode::SUCCESS
    }
}

fn run_stdin(converter: &Converter) -> ExitCode {
    let stdin = io::stdin();
    let mut stdout = io::stdout().lock();
    for line in stdin.lock().lines() {
        let line = match line {
            Ok(l) => l,
            Err(e) => {
                eprintln!("kairo: read error: {e}");
                return ExitCode::FAILURE;
            }
        };
        if let Err(e) = writeln!(stdout, "{}", converter.convert(&line)) {
            eprintln!("kairo: write error: {e}");
            return ExitCode::FAILURE;
        }
    }
    ExitCode::SUCCESS
}
