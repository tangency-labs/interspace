//! Kernel-neutral Interspace 1 decision procedure.
//!
//! Malformed input returns an error, which consumers must treat as
//! indeterminate. Matching artifact hashes alone never establish trust.
#![forbid(unsafe_code)]

mod validate;
mod wire;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::fmt;
use wire::{Contract, Evidence, Object};
pub use wire::{Measurement, Reference};

#[derive(Debug)]
pub enum Error {
    Json(serde_json::Error),
    Invalid(&'static str),
}
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Json(e) => e.fmt(f),
            Self::Invalid(message) => f.write_str(message),
        }
    }
}
impl std::error::Error for Error {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Verdict {
    Pass,
    Fail,
    Indeterminate,
}

impl Verdict {
    pub fn exit_code(self) -> u8 {
        match self {
            Self::Pass => 0,
            Self::Fail => 1,
            Self::Indeterminate => 2,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Check {
    pub id: String,
    pub verdict: Verdict,
    pub reason: &'static str,
    pub measurement: Option<Measurement>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Report {
    pub verdict: Verdict,
    pub contract: Reference,
    pub candidate: Reference,
    pub evidence: String,
    pub checks: Vec<Check>,
}

/// SHA-256 of the original bytes, without JSON reserialization.
pub fn digest(raw: &[u8]) -> String {
    format!("{:x}", Sha256::digest(raw))
}

/// Set trusted only after independent verification of the entire bundle.
pub fn evaluate(
    contract: &[u8],
    evidence: &[u8],
    candidate: &[u8],
    trusted: bool,
) -> Result<Report, Error> {
    evaluate_with(contract, evidence, candidate, |_| trusted)
}

/// Call the verifier once per present measurement after validating all
/// inputs and matching both references. Capture the artifact bytes and
/// applicable trust policy in the closure. Verify identity, revision, source,
/// method, coverage, placement and bounds independently. Return false when
/// verification is inconclusive. A verified preview still cannot decide.
pub fn evaluate_with(
    contract: &[u8],
    evidence: &[u8],
    candidate: &[u8],
    mut verify: impl FnMut(&Measurement) -> bool,
) -> Result<Report, Error> {
    let Object(c): Object<Contract> = serde_json::from_slice(contract).map_err(Error::Json)?;
    let Object(mut e): Object<Evidence> = serde_json::from_slice(evidence).map_err(Error::Json)?;
    let expected = &e.contract.0;
    let current = expected.id == c.id
        && expected.revision == c.revision
        && expected.sha256 == digest(contract)
        && e.candidate.0.sha256 == digest(candidate);
    let rules = validate::rules(c, &mut e, current)?;
    let mut verdict = Verdict::Pass;
    let mut checks = Vec::with_capacity(rules.len());
    for rule in rules {
        let (state, reason) = decide(&rule, current, &mut verify);
        verdict = match (verdict, state) {
            (Verdict::Fail, _) | (_, Verdict::Fail) => Verdict::Fail,
            (Verdict::Indeterminate, _) | (_, Verdict::Indeterminate) => Verdict::Indeterminate,
            _ => Verdict::Pass,
        };
        checks.push(Check {
            id: rule.id,
            verdict: state,
            reason,
            measurement: rule.measurement.map(|(m, _, _)| m),
        });
    }
    Ok(Report {
        verdict,
        contract: e.contract.0,
        candidate: e.candidate.0,
        evidence: digest(evidence),
        checks,
    })
}

fn decide(
    rule: &validate::Rule,
    current: bool,
    verify: &mut impl FnMut(&Measurement) -> bool,
) -> (Verdict, &'static str) {
    use Verdict::*;
    if !current {
        return (Indeterminate, "reference mismatch");
    }
    let Some((m, lo, hi)) = &rule.measurement else {
        return (Indeterminate, "missing measurement");
    };
    if !verify(m) {
        return (Indeterminate, "unverified evidence");
    }
    if m.level == "preview" {
        return (Indeterminate, "preview only");
    }
    let (violates, satisfies) = if rule.maximum {
        (*lo > rule.limit, *hi <= rule.limit)
    } else {
        (*hi < rule.limit, *lo >= rule.limit)
    };
    if violates {
        (Fail, "violation witnessed")
    } else if m.level == "sample" {
        (Indeterminate, "incomplete coverage")
    } else if satisfies {
        (Pass, "enclosure satisfies limit")
    } else {
        (Indeterminate, "limit inside enclosure")
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn sha256_known_answer() {
        assert_eq!(
            super::digest(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
}
