//! Run the same original bytes through the library, binary, and optional Python reader.
use interspace::{digest, evaluate};
use serde_json::Value;
use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

pub const CONTRACT: &[u8] = include_bytes!("../../examples/mount.json");
pub const CANDIDATE: &[u8] = include_bytes!("../../examples/brep.json");

pub fn evidence() -> Value {
    serde_json::from_slice(include_bytes!("../../examples/brep-evidence.json")).unwrap()
}

pub fn contract() -> Value {
    serde_json::from_slice(CONTRACT).unwrap()
}

pub fn check(e: &Value, expected: &str) -> Value {
    run(
        CONTRACT,
        &serde_json::to_vec(e).unwrap(),
        CANDIDATE,
        true,
        expected,
    )
}

// Rebind the digest so a stale reference cannot mask an invalid requirement.
pub fn changed(c: &Value, mut e: Value, expected: &str) -> Value {
    let raw = serde_json::to_vec(c).unwrap();
    e["contract"]["sha256"] = digest(&raw).into();
    run(
        &raw,
        &serde_json::to_vec(&e).unwrap(),
        CANDIDATE,
        true,
        expected,
    )
}

struct Files(PathBuf);

impl Drop for Files {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub fn run(c: &[u8], e: &[u8], candidate: &[u8], trusted: bool, expected: &str) -> Value {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    let dir = env::temp_dir().join(format!("interspace-{}-{id}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let files = Files(dir);
    let paths = ["contract", "evidence", "candidate"].map(|p| files.0.join(p));
    for (path, bytes) in paths.iter().zip([c, e, candidate]) {
        fs::write(path, bytes).unwrap();
    }
    let (code, verdict) = match expected {
        "pass" => (0, "pass"),
        "fail" => (1, "fail"),
        "indeterminate" | "invalid" => (2, "indeterminate"),
        _ => panic!("unexpected test expectation {expected}"),
    };
    let invoke = |cmd: &mut Command| {
        cmd.args(&paths);
        if trusted {
            cmd.arg("--trusted");
        }
        let out = cmd.output().unwrap();
        assert_eq!(out.status.code(), Some(code), "{cmd:?} returned {out:?}");
        let report: Value = serde_json::from_slice(&out.stdout).unwrap();
        assert_eq!(report["verdict"], verdict, "{cmd:?} returned {report}");
        if expected == "invalid" {
            assert!(report["reason"].as_str().is_some_and(|s| !s.is_empty()));
            assert!(report.get("checks").is_none());
        }
        report
    };
    let report = invoke(&mut Command::new(env!("CARGO_BIN_EXE_interspace")));
    let actual = evaluate(c, e, candidate, trusted);
    if expected == "invalid" {
        assert!(actual.is_err(), "the API accepted malformed input");
    } else {
        assert_eq!(serde_json::to_value(actual.unwrap()).unwrap(), report);
        assert_eq!(report["evidence"], digest(e));
    }
    if let Some(python) = env::var_os("INTERSPACE_PYTHON") {
        let reference = invoke(Command::new(python).arg("interspace.py"));
        if expected != "invalid" {
            // Diagnostic wording is implementation-specific for malformed documents.
            assert_eq!(report, reference);
        }
    }
    report
}
