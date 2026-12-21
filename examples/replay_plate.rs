//! Independent replay of the bundled plate-v1 fixtures only.
//! cargo run --example replay_plate -- examples/mount.json examples/implicit-evidence.json examples/implicit.json
//! Exit 0 for pass, 1 for fail, 2 for indeterminate (including errors).
#![forbid(unsafe_code)]

use interspace::{Measurement, Verdict, digest, evaluate_with};
use serde_json::Value;
use std::{env, fs::File, io::Read, process::ExitCode};

const MOUNT: &[u8] = include_bytes!("mount.json");
const PLATES: [(&str, &[u8]); 5] = [
    ("brep", include_bytes!("brep.json")),
    ("implicit", include_bytes!("implicit.json")),
    ("shifted", include_bytes!("shifted.json")),
    ("intrusion", include_bytes!("intrusion.json")),
    ("uncertain", include_bytes!("uncertain.json")),
];

// Exact 10^-15 mm ticks. Restrict magnitudes below 1,000 mm so even
// (radius - endpoint)^2 < (2 * 10^18)^2 fits in a signed 128-bit integer.
const MM: i128 = 1_000_000_000_000_000;
fn ticks(text: &str) -> Option<i128> {
    let unsigned = text.strip_prefix('-').unwrap_or(text);
    let (whole, frac) = unsigned.split_once('.').unwrap_or((unsigned, ""));
    if whole.len() > 3
        || frac.len() > 15
        || !unsigned.bytes().all(|b| b.is_ascii_digit() || b == b'.')
    {
        return None;
    }
    let mut n = whole.parse::<i128>().ok()? * MM;
    if !frac.is_empty() {
        n += frac.parse::<i128>().ok()? * 10_i128.pow(15 - frac.len() as u32);
    }
    Some(if text.starts_with('-') { -n } else { n })
}

struct Plate {
    left: i128,
    right: i128,
    margin: i128,
    bore: Option<i128>,
}

fn mm(v: &Value) -> Option<i128> {
    ticks(v.as_str()?)
}

// The pinned geometry defines vertical through-bores along y=0 in the
// contract frame. The two outside bores correspond to the requested rims.
fn extract(raw: &[u8]) -> Option<Plate> {
    let v: Value = serde_json::from_slice(raw).ok()?;
    let mut holes = Vec::new();
    let (xmin, ymin, xmax, ymax, bottom, top) = if let Some(nodes) = v["maximum"].as_array() {
        let b = &nodes.first()?["box"];
        for node in nodes.iter().skip(1) {
            let h = &node["negativeCylinderZ"];
            holes.push((mm(&h[0])?, mm(&h[1])?, mm(&h[2])?));
        }
        (
            mm(&b[0][0])?,
            mm(&b[0][1])?,
            mm(&b[1][0])?,
            mm(&b[1][1])?,
            mm(&b[0][2])?,
            mm(&b[1][2])?,
        )
    } else {
        let r = &v["rectangle"];
        let z = &v["zPlanes"];
        for h in v["innerLoopsOnBothPlanes"].as_array()? {
            holes.push((mm(&h["cx"])?, mm(&h["cy"])?, mm(&h["radius"])?));
        }
        (
            mm(&r[0])?,
            mm(&r[1])?,
            mm(&r[2])?,
            mm(&r[3])?,
            mm(&z[0])?,
            mm(&z[1])?,
        )
    };
    holes.sort_unstable();
    let mut prev = xmin;
    for &(x, y, r) in &holes {
        if y != 0 || r <= 0 || ymin >= -r || ymax <= r || x - r <= prev || x + r >= xmax {
            return None;
        }
        prev = x + r;
    }
    let &(lx, _, lr) = holes.first()?;
    let &(rx, _, rr) = holes.last()?;
    if bottom != 0 || top < MM || lx + lr >= -MM || rx - rr <= MM {
        return None;
    }
    let bore = match holes.as_slice() {
        [_, _] => None,
        [_, (0, 0, r), _] if r * r > 2 * MM * MM => Some(*r),
        _ => return None,
    };
    // Holes lie strictly inside the rectangle, so every outer extreme
    // is attained. Parallel circles have error |center shift| + |dr|.
    let margin = [
        xmin + 16 * MM,
        16 * MM - xmax,
        ymin + 6 * MM,
        6 * MM - ymax,
        bottom + MM,
        4 * MM - top,
    ]
    .into_iter()
    .min()?;
    (margin >= 0).then_some(Plate {
        left: (lx + 10 * MM).abs() + (lr - 2 * MM).abs(),
        right: (rx - 10 * MM).abs() + (rr - 2 * MM).abs(),
        margin,
        bore,
    })
}

impl Plate {
    fn verifies(&self, m: &Measurement) -> bool {
        let (Some(lo), Some(hi)) = (ticks(&m.lower), ticks(&m.upper)) else {
            return false;
        };
        let contains = |x| lo <= x && x <= hi;
        match (m.id.as_str(), self.bore) {
            ("left", _) => contains(self.left),
            ("right", _) => contains(self.right),
            ("envelope", _) => contains(self.margin),
            // (0,0,1) is material one mm inside the exclusion.
            ("motor", None) => m.level == "sample" && contains(-MM),
            // Closest material lies on the bore wall opposite a corner
            // of the square. Bound r - sqrt(2) by sign-aware squaring.
            ("motor", Some(r)) => {
                r >= lo
                    && (r - lo).pow(2) >= 2 * MM * MM
                    && (hi >= r || (r - hi).pow(2) <= 2 * MM * MM)
            }
            _ => false,
        }
    }
}

fn replay(contract: &[u8], evidence: &[u8], candidate: &[u8]) -> Option<Verdict> {
    if contract != MOUNT {
        return None;
    }
    // Use the candidate reference only for identity. The strict reader
    // validates all bytes, including duplicate keys, before a verdict.
    let e: Value = serde_json::from_slice(evidence).ok()?;
    let id = e["candidate"]["id"].as_str()?;
    if e["candidate"]["revision"] != "r1" || !PLATES.contains(&(id, candidate)) {
        return None;
    }
    let hash = digest(candidate);
    let plate = extract(candidate)?;
    let report = evaluate_with(contract, evidence, candidate, |m| {
        m.method == "plate-v1"
            && m.source.id == id
            && m.source.revision == "r1"
            && m.source.sha256 == hash
            && plate.verifies(m)
    })
    .ok()?;
    Some(report.verdict)
}

fn run() -> Option<Verdict> {
    let mut args = env::args_os().skip(1);
    let mut read = || {
        let mut bytes = Vec::new();
        File::open(args.next()?)
            .ok()?
            .take(1_048_577)
            .read_to_end(&mut bytes)
            .ok()?;
        (bytes.len() <= 1_048_576).then_some(bytes)
    };
    let (contract, evidence, candidate) = (read()?, read()?, read()?);
    if args.next().is_some() {
        return None;
    }
    replay(&contract, &evidence, &candidate)
}

fn main() -> ExitCode {
    let verdict = run().unwrap_or(Verdict::Indeterminate);
    let label = match verdict {
        Verdict::Pass => "pass",
        Verdict::Fail => "fail",
        Verdict::Indeterminate => "indeterminate",
    };
    println!("{label}");
    ExitCode::from(verdict.exit_code())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn independent_verdicts() {
        use Verdict::{Fail, Indeterminate, Pass};
        let expected: [(&[u8], Verdict); 5] = [
            (include_bytes!("brep-evidence.json"), Pass),
            (include_bytes!("implicit-evidence.json"), Pass),
            (include_bytes!("shifted-evidence.json"), Fail),
            (include_bytes!("intrusion-evidence.json"), Fail),
            (include_bytes!("uncertain-evidence.json"), Indeterminate),
        ];
        for ((id, bytes), (e, verdict)) in PLATES.into_iter().zip(expected) {
            assert_eq!(replay(MOUNT, e, bytes), Some(verdict), "{id}");
        }
    }

    #[test]
    fn rehashing_unrecognized_geometry_cannot_grant_trust() {
        let mut e: Value =
            serde_json::from_slice(include_bytes!("implicit-evidence.json")).unwrap();
        let raw = include_str!("implicit.json").replace("\"0\"", "\"0.1\"");
        let hash = Value::String(digest(raw.as_bytes()));
        e["candidate"]["sha256"] = hash.clone();
        for m in e["measurements"].as_array_mut().unwrap() {
            m["source"]["sha256"] = hash.clone();
        }
        assert!(replay(MOUNT, &serde_json::to_vec(&e).unwrap(), raw.as_bytes()).is_none());
    }

    #[test]
    fn reject_fabricated_clearance_wrong_source_and_witness_promotion() {
        let implicit = include_bytes!("implicit.json");
        let mut e: Value =
            serde_json::from_slice(include_bytes!("implicit-evidence.json")).unwrap();
        let motor = &mut e["measurements"][3];
        motor["lower"] = "0.585786437626904".into();
        motor["upper"] = "0.585786437626905".into();
        let check = |e: &Value, bytes: &[u8]| replay(MOUNT, &serde_json::to_vec(e).unwrap(), bytes);
        assert_eq!(check(&e, implicit), Some(Verdict::Pass));
        e["measurements"][3]["upper"] = "0.585786437626904".into();
        assert_eq!(check(&e, implicit), Some(Verdict::Indeterminate));
        e["measurements"][3]["upper"] = "0.59".into();
        e["measurements"][3]["source"]["revision"] = "r2".into();
        assert_eq!(check(&e, implicit), Some(Verdict::Indeterminate));
        let mut e: Value =
            serde_json::from_slice(include_bytes!("intrusion-evidence.json")).unwrap();
        e["measurements"][3]["level"] = "enclosure".into();
        assert_eq!(
            check(&e, include_bytes!("intrusion.json")),
            Some(Verdict::Indeterminate)
        );
    }
}
