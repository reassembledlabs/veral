//! The unified `veral` CLI: check, render, lint, and compile structured requirements,
//! and detect changes to accepted scenario tests.
use std::io::Write;
use std::process::ExitCode;

/// Unified help text for the `veral` CLI.
const USAGE: &str = "\
usage: veral <command> [args...]

Veral — check structured requirements and detect changes to accepted scenario tests.

Requirements:
  veral check <schema> <data>... [--format text|json]
  veral show <schema> <data>...
  veral emit <schema> <data>... --out <path> [--spec <name>]
  veral lint <schema> <data>... [--all]

Verification:
  veral stubs <config> <root> <spec.json>
  veral run <config> <root> <spec.json> <record folder> [--run-id <id>] -- <test command>...
  veral red check <config> <root> <spec.json> <scenario> <red record> <green record>
  veral accept <config> <root> <spec.json> <scenario> <lock folder> <record folder> <green record> <red kind> --by <name> [--red <red record>] [--red-commit <commit> --repo <repository>] [--approval <reference>]
  veral accept-harness <config> <root> <spec.json> <lock folder> <record folder> <green record> --by <name>
  veral verify <config> <spec.json> <record folder> <lock folder> <verdict file> [--strict]
  veral fingerprint <config> <root> <record folder>
  veral read <spec|lock|run-record|events|approval|implements|config> <file>

Use absolute record folders. TDD requires --red, --red-commit and --repo.

Options:
  -h, --help      Print this help
  -V, --version   Print version";

fn main() -> ExitCode {
    let args: Result<Vec<String>, _> = std::env::args_os()
        .skip(1)
        .map(std::ffi::OsString::into_string)
        .collect();
    let Ok(args) = args else {
        eprintln!("veral: an argument is not valid text");
        return ExitCode::from(2);
    };

    let mut out = std::io::stdout().lock();
    let mut err = std::io::stderr().lock();

    let Some(first) = args.first().map(String::as_str) else {
        let _ = writeln!(err, "{USAGE}");
        return ExitCode::from(2);
    };

    let code = match first {
        "-h" | "--help" | "help" => {
            let _ = writeln!(out, "{USAGE}");
            0
        }
        "-V" | "--version" => {
            let _ = writeln!(out, "veral {}", env!("CARGO_PKG_VERSION"));
            0
        }
        "check" | "show" | "emit" | "lint" => veral_core::run(&args, &mut out, &mut err),
        "read" | "fingerprint" | "stubs" | "run" | "accept" | "accept-harness" | "verify" | "red" => {
            veral_verify::cli::run(&args, &mut out, &mut err)
        }
        other => {
            let _ = writeln!(err, "veral: unknown command `{other}`\n\n{USAGE}");
            2
        }
    };
    ExitCode::from(code)
}
