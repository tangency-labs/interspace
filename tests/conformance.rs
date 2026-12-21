//! Run with INTERSPACE_PYTHON=python3 cargo test --test conformance to compare both CLIs.
mod support;
use interspace::evaluate_with;
use serde_json::json;
use std::fs;
use support::*;

#[test]
fn published_examples_and_default_trust_policy() {
    for (contract, name, ext, verdict) in [
        ("mount", "brep", "json", "pass"),
        ("mount", "implicit", "json", "pass"),
        ("mount", "shifted", "json", "fail"),
        ("mount", "intrusion", "json", "fail"),
        ("mount", "uncertain", "json", "indeterminate"),
        ("wing/contract", "wing/prism", "json", "pass"),
        ("wing/contract", "wing/wing", "scxf", "pass"),
    ] {
        let c = fs::read(format!("examples/{contract}.json")).unwrap();
        let e = fs::read(format!("examples/{name}-evidence.json")).unwrap();
        let raw = fs::read(format!("examples/{name}.{ext}")).unwrap();
        run(&c, &e, &raw, true, verdict);
        let r = run(&c, &e, &raw, false, "indeterminate");
        assert!(
            r["checks"]
                .as_array()
                .unwrap()
                .iter()
                .all(|m| m["reason"] == "unverified evidence")
        );
    }
}

#[test]
fn preview_sample_and_enclosure_have_different_authority() {
    for (level, lo, hi, verdict, reason) in [
        ("preview", "-1", "-1", "indeterminate", "preview only"),
        (
            "sample",
            "0.25",
            "0.26",
            "indeterminate",
            "incomplete coverage",
        ),
        (
            "sample",
            "-1",
            "0.249999999999999",
            "fail",
            "violation witnessed",
        ),
        (
            "enclosure",
            "0.249999999999999",
            "0.25",
            "indeterminate",
            "limit inside enclosure",
        ),
        (
            "enclosure",
            "0.25",
            "0.25",
            "pass",
            "enclosure satisfies limit",
        ),
    ] {
        let mut e = evidence();
        let m = &mut e["measurements"][3];
        m["level"] = level.into();
        m["lower"] = lo.into();
        m["upper"] = hi.into();
        let r = check(&e, verdict);
        assert_eq!(r["checks"][3]["reason"], reason);
        assert_eq!(r["checks"][3]["measurement"], e["measurements"][3]);
    }
}

#[test]
fn missing_measurement_cannot_hide_a_failure_or_shift_check_order() {
    let mut e = evidence();
    let ms = e["measurements"].as_array_mut().unwrap();
    ms.remove(1);
    ms.reverse();
    let r = check(&e, "indeterminate");
    assert_eq!(
        r["checks"][1],
        json!({"id":"right", "measurement":null,
        "verdict":"indeterminate", "reason":"missing measurement"})
    );
    e["measurements"][2]["lower"] = "0.050000000000001".into();
    e["measurements"][2]["upper"] = "1".into();
    let r = check(&e, "fail");
    assert_eq!(r["checks"][0]["id"], "left");
    assert_eq!(r["checks"][0]["verdict"], "fail");
}

#[test]
fn references_bind_original_bytes_even_for_a_violation() {
    let e = include_bytes!("../examples/shifted-evidence.json");
    let candidate = include_bytes!("../examples/shifted.json");
    let modified = [CONTRACT, b" "].concat();
    let replaced = [candidate.as_slice(), &[0xff]].concat();
    let mut stale = serde_json::from_slice::<serde_json::Value>(e).unwrap();
    stale["contract"]["revision"] = "r0".into();
    let old = serde_json::to_vec(&stale).unwrap();
    for (c, e, raw) in [
        (modified.as_slice(), e.as_slice(), candidate.as_slice()),
        (CONTRACT, e.as_slice(), replaced.as_slice()),
        (CONTRACT, old.as_slice(), candidate),
    ] {
        let r = run(c, e, raw, true, "indeterminate");
        assert!(
            r["checks"]
                .as_array()
                .unwrap()
                .iter()
                .all(|m| m["reason"] == "reference mismatch")
        );
    }
}

#[test]
fn selective_verification_never_promotes_unverified_witnesses() {
    let e = include_bytes!("../examples/intrusion-evidence.json");
    let candidate = include_bytes!("../examples/intrusion.json");
    for (verify_motor, expected) in [(false, "indeterminate"), (true, "fail")] {
        let report = evaluate_with(CONTRACT, e, candidate, |m| {
            (m.id == "motor") == verify_motor
        })
        .unwrap();
        let r = serde_json::to_value(report).unwrap();
        assert_eq!(r["verdict"], expected);
    }
}

#[test]
fn exact_limits_and_non_axis_aligned_frames() {
    // All three values round to the same binary64 number.
    let lo = "999999999999999.999999999999997";
    let mid = "999999999999999.999999999999998";
    let hi = "999999999999999.999999999999999";
    let mut c = contract();
    c["frame"]["x"] = json!(["0.6", "0.8", "-0"]);
    c["frame"]["y"] = json!(["-0.8", "0.6", "0"]);
    c["profiles"][0]["tolerance"] = mid.into();
    c["excluded"][0]["clearance"] = mid.into();
    c["permitted"][0]["lo"][0] = lo.into();
    c["permitted"][0]["hi"][0] = hi.into();
    for (profile, clearance, expected) in [
        (mid, mid, "pass"),
        (lo, hi, "pass"),
        (hi, mid, "fail"),
        (mid, lo, "fail"),
    ] {
        let mut e = evidence();
        for (idx, v) in [(0, profile), (2, "-0.000"), (3, clearance)] {
            e["measurements"][idx]["lower"] = v.into();
            e["measurements"][idx]["upper"] = v.into();
        }
        changed(&c, e, expected);
    }
}

#[path = "conformance/invalid.rs"]
mod invalid;

#[test]
fn distinct_source_and_opaque_geometry_accept_max_length_identifiers() {
    let mut c = contract();
    c["unit"] = "m".into();
    c["profiles"][0]["kind"] = "circular-contact".into();
    c["profiles"][0]["continuity"] = "G1".into();
    c["profiles"][1]["continuity"] = "G0".into();
    c["excluded"] = json!([]);
    let contract = serde_json::to_vec(&c).unwrap();
    let candidate = b"\x00\xfe\xffopaque candidate";
    let mut e = evidence();
    e["measurements"].as_array_mut().unwrap().pop();
    e["contract"]["sha256"] = interspace::digest(&contract).into();
    e["candidate"]["sha256"] = interspace::digest(candidate).into();
    e["measurements"][0]["method"] = format!("M{}", "_-.".repeat(21)).into();
    run(
        &contract,
        &serde_json::to_vec(&e).unwrap(),
        candidate,
        true,
        "pass",
    );
}

#[test]
fn stale_evidence_never_reaches_verification_callback() {
    let e = include_bytes!("../examples/brep-evidence.json");
    let mut calls = 0;
    let report = evaluate_with(CONTRACT, e, b"replaced candidate", |_| {
        calls += 1;
        true
    })
    .unwrap();
    assert_eq!(calls, 0);
    let r = serde_json::to_value(report).unwrap();
    assert_eq!(r["verdict"], "indeterminate");
}
