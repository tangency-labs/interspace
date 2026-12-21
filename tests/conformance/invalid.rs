//! Malformed input must be rejected by the library and indeterminate in the CLI.
use super::support::*;
use serde_json::{Value, json};

#[test]
fn reject_raw_json_ambiguity() {
    let original = include_str!("../../examples/brep-evidence.json");
    let duplicate = original.replacen(r#""lower": "0""#, r#""lower":"-1","lo\u0077er":"0""#, 1);
    assert_ne!(duplicate, original);
    for raw in [
        duplicate.into_bytes(),
        [b"\xEF\xBB\xBF".as_slice(), original.as_bytes()].concat(),
        [original.as_bytes(), b"{}"].concat(),
        [original.as_bytes(), &[0xff]].concat(),
        [b"[".repeat(150), b"]".repeat(150)].concat(),
        b"null".to_vec(),
    ] {
        run(CONTRACT, &raw, CANDIDATE, true, "invalid");
    }
    let duplicate = [br#"{"id":"spoof","#.as_slice(), &CONTRACT[1..]].concat();
    run(&duplicate, original.as_bytes(), CANDIDATE, true, "invalid");
}

#[test]
fn reject_decimal_lookalikes() {
    for bad in [
        json!(1),
        json!(true),
        json!("NaN"),
        json!("0.1\n"),
        json!("+0"),
        json!("00"),
        json!(".1"),
        json!("0."),
        json!("1e-4"),
        json!("−0"),
        json!("0.0000000000000001"),
        json!("1000000000000000"),
    ] {
        let mut e = evidence();
        // The lower bound is zero. A silently truncated upper bound could pass.
        e["measurements"][0]["upper"] = bad;
        check(&e, "invalid");
    }
}

#[test]
fn reject_invalid_or_ambiguous_evidence() {
    let original = evidence();
    let source = &original["measurements"][0]["source"];
    for (path, value) in [
        (
            "/measurements/0/source",
            json!([source["id"], source["revision"], source["sha256"]]),
        ),
        ("/measurements/0/method", json!("A".repeat(65))),
        ("/measurements/0/source/revision", json!("r1\n")),
        ("/measurements/0/source/sha256", json!("A".repeat(64))),
        ("/measurements/0/level", json!("certified")),
        ("/measurements/0/id", json!("motor")),
        ("/measurements/0/id", json!("unknown")),
        ("/measurements/0/lower", json!("-0.000000000000001")),
        ("/measurements/3/upper", json!("0.57")),
        ("/format", json!("interspace-evidence/2")),
    ] {
        let mut e = original.clone();
        *e.pointer_mut(path).unwrap() = value;
        check(&e, "invalid");
    }
    let mut e = original;
    e["measurements"][0]["source"]["trusted"] = Value::Bool(true);
    check(&e, "invalid");
}

#[test]
fn reject_invalid_geometry_requirements() {
    for (path, value) in [
        ("/frame/x", json!(["1", "0", "0.000000000000001"])),
        (
            "/frame/x",
            json!(["999999999999999.999999999999999", "0", "0"]),
        ),
        ("/frame/y", json!(["1", "0", "0"])),
        ("/profiles/1/frame/origin", json!(["0", "0"])),
        ("/profiles/1/frame/y", json!(["0", "-0", "0"])),
        ("/profiles/0/kind", json!("custom")),
        ("/profiles/0/continuity", json!("G2")),
        ("/profiles/0/radius", json!("-0.0")),
        ("/profiles/0/tolerance", json!("-0.000000000000001")),
        ("/permitted/0/id", json!("left")),
        ("/permitted/0/lo/2", json!("4")),
        ("/excluded/0/volume/hi/0", json!("-2")),
        ("/excluded/0/clearance", json!("-1")),
        ("/permitted", json!([])),
        ("/profiles", json!([])),
        ("/unit", json!("in")),
    ] {
        let mut c = contract();
        *c.pointer_mut(path).unwrap() = value;
        changed(&c, evidence(), "invalid");
    }
    let mut c = contract();
    c["profiles"][0]["hiddenConstraint"] = json!(true);
    changed(&c, evidence(), "invalid");
}

#[test]
fn reject_excessive_feature_arrays() {
    let mut c = contract();
    let boxes: Vec<_> = (0..1025)
        .map(|i| {
            let mut b = c["permitted"][0].clone();
            b["id"] = format!("box{i}").into();
            b
        })
        .collect();
    c["permitted"] = boxes.into();
    changed(&c, evidence(), "invalid");
}
