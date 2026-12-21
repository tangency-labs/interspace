//! Interspace command-line decision procedure.
#![forbid(unsafe_code)]
use interspace::{Report, evaluate};
use std::{env, fs, process::ExitCode};

fn run() -> Result<Report, Box<dyn std::error::Error>> {
    let mut trusted = false;
    let mut paths = Vec::new();
    let mut options = true;
    let usage = "usage: interspace CONTRACT EVIDENCE CANDIDATE [--trusted]";
    for arg in env::args_os().skip(1) {
        if options && arg == "--" {
            options = false;
        } else if options && arg == "--trusted" {
            trusted = true;
        } else if options && arg.as_encoded_bytes().starts_with(b"-") {
            return Err(usage.into());
        } else {
            paths.push(arg);
        }
    }
    let [contract, evidence, candidate] = paths.as_slice() else {
        return Err(usage.into());
    };
    Ok(evaluate(
        &fs::read(contract)?,
        &fs::read(evidence)?,
        &fs::read(candidate)?,
        trusted,
    )?)
}

fn main() -> ExitCode {
    match run() {
        Ok(r) => {
            println!("{}", serde_json::json!(r));
            r.verdict.exit_code().into()
        }
        Err(e) => {
            println!(
                "{}",
                serde_json::json!({"verdict":"indeterminate","reason":e.to_string()})
            );
            2.into()
        }
    }
}
