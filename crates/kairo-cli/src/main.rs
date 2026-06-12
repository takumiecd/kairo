//! `kairo` — convert romaji to a Japanese prompt.
//!
//! Usage:
//!   kairo "kono kansuu wo naosite"      # convert the argument
//!   kairo --remote http://127.0.0.1:8765/convert "wagahaihanekodearu."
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
    --remote URL        Use a local AI backend HTTP endpoint, with dictionary fallback.
                        Can also be set with KAIRO_REMOTE_BACKEND_URL.

EXAMPLES:
    kairo \"kono kansuu wo naosite\"
    kairo --remote http://127.0.0.1:8765/convert \"wagahaihanekodearu.\"
    echo \"src/main.rs no error wo naosite\" | kairo
";

fn main() -> ExitCode {
    let mut remote_url = std::env::var("KAIRO_REMOTE_BACKEND_URL").ok();
    let mut text_args = Vec::new();
    let mut args = std::env::args().skip(1);

    while let Some(arg) = args.next() {
        match arg.as_str() {
            "-h" | "--help" => {
                print!("{HELP}");
                return ExitCode::SUCCESS;
            }
            "-V" | "--version" => {
                println!("kairo {}", env!("CARGO_PKG_VERSION"));
                return ExitCode::SUCCESS;
            }
            "--remote" => {
                let Some(url) = args.next() else {
                    eprintln!("kairo: --remote requires a URL");
                    return ExitCode::FAILURE;
                };
                remote_url = Some(url);
            }
            _ => text_args.push(arg),
        }
    }

    // Pick up ~/.config/kairo/user.tsv and ./.kairo.tsv when present.
    let converter = match remote_url {
        Some(url) => match Converter::with_standard_dictionaries_and_remote_backend(&url) {
            Ok(converter) => converter,
            Err(e) => {
                eprintln!("kairo: invalid remote backend URL: {e}");
                return ExitCode::FAILURE;
            }
        },
        None => Converter::with_standard_dictionaries(),
    };

    if text_args.is_empty() {
        run_stdin(&converter)
    } else {
        println!("{}", converter.convert(&text_args.join(" "), ""));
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
        if let Err(e) = writeln!(stdout, "{}", converter.convert(&line, "")) {
            eprintln!("kairo: write error: {e}");
            return ExitCode::FAILURE;
        }
    }
    ExitCode::SUCCESS
}
